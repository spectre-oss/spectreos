"""Cross-check Fajita V4L2 directions and generate software-only test inputs."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import subprocess
import sys
from platform_inventory import libfdt, walk

here = Path(__file__).resolve().parent
work = here.parents[4] / 'dist/os/spectre-lab/fajita'
kernel = work / 'venus-check'
src = work / 'mainline/drivers/media/platform/qcom/venus'
out = work / 'venus-vectors'
width, height, frames = 320, 240, 6
size = width * height * 3 // 2
formats = {
    'H264': ('libx264', 'h264', 'h264', ['-preset','ultrafast','-profile:v','baseline']),
    'HEVC': ('libx265', 'hevc', 'hevc', ['-preset','ultrafast','-x265-params',
                                         'pools=none:frame-threads=1:log-level=error']),
    'VP8': ('libvpx', 'ivf', 'vp8', ['-deadline','realtime']),
    'VP9': ('libvpx-vp9', 'ivf', 'vp9', ['-deadline','realtime','-cpu-used','8']),
    'MPEG2': ('mpeg2video', 'mpeg2video', 'mpeg2video', ['-q:v','3']),
}
directions = [('DEC', c) for c in formats] + [('ENC', c) for c in ('H264','HEVC','VP8')]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify_kernel():
    subprocess.run(['sha256sum','--quiet','-c','SHA256SUMS'], cwd=kernel, check=True)
    subprocess.run([sys.executable,'-B',here/'check_config.py',kernel/'.config'], check=True)
    config = (kernel/'.config').read_text().splitlines()
    for key in ['VIDEO_QCOM_VENUS','V4L2_MEM2MEM_DEV','VIDEOBUF2_DMA_CONTIG']:
        require(f'CONFIG_{key}=y' in config, key)
    require('# CONFIG_MEDIA_CAMERA_SUPPORT is not set' in config, 'camera configuration')
    symbols = {line.split()[-1] for line in (kernel/'System.map').read_text().splitlines()}
    require({'venus_probe','vdec_probe','venc_probe','venus_helper_check_codec'} <= symbols, 'symbols')
    dt = libfdt.Fdt((work/'fajita.dtb').read_bytes())
    (enabled, node), = [(on,p) for path,on,p in walk(dt) if path == '/soc@0/video-codec@aa00000']
    require(not enabled and node['compatible'].split(b'\0')[0] == b'qcom,sdm845-venus-v2', 'DT')
    require(node['firmware-name'] == b'qcom/sdm845/OnePlus/enchilada/venus.mbn\0', 'firmware path')
    core = (src/'core.c').read_text()
    resource = core.split('sdm845_res_v2 = {')[1].split('};')[0]
    require('HFI_VERSION_4XX' in resource and re.search(r'VPU_VERSION_AR50,', resource), 'AR50')
    require(re.search(r'"qcom,sdm845-venus-v2",\s+\.data = &sdm845_res_v2',core), 'resource')
    caps = (src/'hfi_platform_v4.c').read_text().split('caps[] = {')[1].split('caps_lite[]')[0]
    sections = re.split(r'(?=\.codec = HFI_VIDEO_CODEC_)', caps)[1:]
    require(len(sections) == len(directions), 'unexpected HFI count')
    helpers = (src/'helpers.c').read_text().split('bool venus_helper_check_codec(')[1].split('EXPORT_SYMBOL')[0]
    documented = re.findall(r'^\| (DEC|ENC) \| (\w+) \|', (here/'CODECS.md').read_text(), re.M)
    require(documented == directions, 'inventory drift')
    for section, (direction, codec) in zip(sections, directions):
        require(section.startswith(f'.codec = HFI_VIDEO_CODEC_{codec},') and
                f'.domain = VIDC_SESSION_TYPE_{direction},' in section, (direction,codec))
        buffer = 'OUTPUT2' if direction == 'DEC' else 'INPUT'
        require(f'HFI_BUFFER_{buffer}, HFI_COLOR_FORMAT_NV12}}' in section, 'NV12')
        for field, value in [('FRAME_WIDTH',width),('FRAME_HEIGHT',height),('FRAMERATE',30),
                             ('MBS_PER_FRAME',300),('MBS_PER_SECOND',9000)]:
            match = re.search(r'HFI_CAPABILITY_'+field+r', (\d+), (\d+), (\d+)', section)
            require(match, field)
            low,high,step = map(int, match.groups())
            require(low <= value <= high and (value-low)%step == 0, (codec,field))
        driver = (src/('v'+direction.lower()+'.c')).read_text()
        require('venus_helper_check_codec(inst,' in driver, 'filter')
        require(re.search(r'case V4L2_PIX_FMT_'+codec+r':\s+codec = HFI_VIDEO_CODEC_'+codec+';', helpers), codec)
        for pix,queue in [(codec,'OUTPUT'),('NV12','CAPTURE')]:
            if direction == 'ENC':
                queue = 'CAPTURE' if queue == 'OUTPUT' else 'OUTPUT'
            require(re.search(r'\.pixfmt = V4L2_PIX_FMT_'+pix+r',\s+\.num_planes = 1,\s+\.type = V4L2_BUF_TYPE_VIDEO_'+queue+'_MPLANE,', driver), (pix,queue))
    print('PASS disabled Venus v2 node, AR50 HFI v4, eight queue directions and linked driver symbols')


def ffmpeg(args, data):
    return subprocess.check_output(['ffmpeg','-nostdin','-v','error','-xerror','-threads','1',
                                    '-filter_threads','1',*args,'pipe:1'],input=data)


def digest(data):
    return sha256(data).hexdigest()


def vector(codec, raw):
    encoder, mux, decoder, opts = formats[codec]
    stream = ffmpeg(['-f','rawvideo','-pix_fmt','nv12','-s','320x240','-r','30','-i','pipe:0',
                     '-pix_fmt','yuv420p','-c:v',encoder,'-threads','1','-g','1','-bf','0',
                     '-b:v','2M',*opts,'-f',mux],raw)
    decoded = ffmpeg(['-hwaccel','none','-c:v',decoder,'-f', 'mpegvideo' if mux=='mpeg2video' else mux,
                      '-i','pipe:0','-pix_fmt','nv12','-f','rawvideo'],stream)
    require(len(decoded)==len(raw)==frames*size, codec+' frame count')
    hashes = [digest(decoded[i:i+size]) for i in range(0,len(decoded),size)]
    require(len(set(hashes)) == frames, codec+' duplicate frame')
    mae = sum(abs(a-b) for a,b in zip(decoded,raw))/len(raw)
    require(mae < 10, codec+' image error')
    name = codec.lower()+'.'+mux
    (out/name).write_bytes(stream)
    (out/(codec.lower()+'.nv12')).write_bytes(decoded)
    offsets = []
    if mux == 'ivf':
        require(stream[:4]==b'DKIF' and stream[8:12]==decoder.upper().encode()+b'0', 'IVF')
        pos = 32
        while pos < len(stream):
            n, = struct.unpack_from('<I',stream,pos)
            pos += 12
            require(n and pos+n<=len(stream),'truncated IVF')
            offsets.append([pos,n])
            pos += n
        require(len(offsets)==frames,'IVF frames')
    packets = json.loads(subprocess.check_output([
        'ffprobe','-v','error','-select_streams','v:0','-show_entries',
        'packet=pos,size,flags','-of','json',out/name]))['packets']
    require(len(packets)==frames and all('K' in p['flags'] for p in packets), 'keyframes')
    positions = [[int(p['pos']) + (12 if mux=='ivf' else 0), int(p['size'])] for p in packets]
    if mux == 'ivf':
        require(positions == offsets, 'IVF offsets')
    else:
        require(b''.join(stream[a:a+n] for a,n in positions) == stream, 'access unit gaps')
    for index,(pos,length) in enumerate(positions):
        payload = stream[pos:pos+length]
        require(len(payload)==length and length>0, 'short packet')
        (out/f'{codec.lower()}-{index}.au').write_bytes(payload)
    return dict(codec=codec, file=name, sha256=digest(stream), frame_sha256=hashes,
                access_units=positions, mean_absolute_error=round(mae,4))


if __name__ == '__main__':
    verify_kernel()
    out.mkdir(exist_ok=True)
    raw = ffmpeg(['-f','lavfi','-i','testsrc2=size=320x240:rate=30','-frames:v',str(frames),
                  '-pix_fmt','nv12','-f','rawvideo'],b'')
    (out/'source.nv12').write_bytes(raw)
    with ThreadPoolExecutor(max_workers=5) as pool:
        results = list(pool.map(lambda c: vector(c,raw), formats))
    manifest = dict(evidence='host software only', ffmpeg=subprocess.check_output(
        ['ffmpeg','-version'],text=True).splitlines()[0], width=width,height=height,fps=30,
        frames=frames, source_sha256=digest(raw), vectors=results,
        tasks={i:row for i,row in enumerate(directions,64)})
    data = json.dumps(manifest,indent=2,sort_keys=True).encode()+b'\n'
    (out/'manifest.json').write_bytes(data)
    print('PASS software round trips', [(v['codec'],v['mean_absolute_error']) for v in results])
    print('Manifest SHA256',digest(data))
