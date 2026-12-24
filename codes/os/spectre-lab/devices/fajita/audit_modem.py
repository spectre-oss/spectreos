"""Offline cross-check of #118 boot bytes, local references and kernel routing."""
import gzip
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import zlib

from audit_firmware import root, work, pkg, require
from platform_inventory import libfdt, walk
from verify_snoc import image, verify
from verify_bt import capture

build = work / 'uboot61/build.FY5L9zFK'
kernel = work / 'wcn-rom'
ref = root / 'context/linux-on-phone/op6t'
mss = '/soc@0/remoteproc@4080000'
ipa = '/soc@0/ipa@1e40000'
fw = 'qcom/sdm845/OnePlus/enchilada/'
board = 'ath10k/WCN3990/hw1.0/board-2.bin'


def check_tree(blob):
    nodes = {path: (on, props) for path, on, props in walk(libfdt.Fdt(blob))}
    for path, files in [(mss, ['mba.mbn', 'modem.mbn']), (ipa, ['ipa_fws.mbn'])]:
        enabled, props = nodes[path]
        require(not enabled, path)
        require(props['firmware-name'] == b''.join((fw + f).encode() + b'\0' for f in files), 'lookup')
    require(nodes[ipa][1]['qcom,gsi-loader'] == b'self\0', 'IPA loader')
    on, glink = nodes[mss + '/glink-edge']
    require(not on and int.from_bytes(glink['qcom,remote-pid'], 'big') == 1, 'MSS GLINK')
    require(nodes['/soc@0/wifi@18800000'][0], 'Wi-Fi disabled')
    require(nodes['/reserved-memory/rmtfs-region@f5b00000'][1]['compatible'] ==
            b'qcom,rmtfs-mem\0', 'RMTFS region')


def check_image():
    raw = (build / 'boot.img').read_bytes()
    require(hashlib.sha256(raw).hexdigest() == image, 'unexpected #118 image')
    size, _, length, _, _, _, _, page = struct.unpack_from('<8I', raw, 8)
    reader = zlib.decompressobj(31)
    stage = reader.decompress(raw[page:page+size])
    require((kernel / 'arch/arm64/boot/Image').read_bytes() in stage, 'wrong kernel')
    check_tree(reader.unused_data)
    check_tree((build / 'handoff.dtb').read_bytes())
    offset = page + (size + page - 1) // page * page
    names = subprocess.check_output(['cpio', '-it', '--quiet'],
                                    input=gzip.decompress(raw[offset:offset+length])).decode().splitlines()
    require({n for n in names if n.startswith('lib/firmware/')} ==
            {'lib/firmware/regulatory.db', 'lib/firmware/regulatory.db.p7s'}, 'firmware payload')
    require(not any(Path(n).name in {'rmtfs', 'tqftpserv', 'rmt_storage', 'tftp_server'}
                    for n in names), 'unexpected service')
    config = (kernel / '.config').read_text().splitlines()
    for name in 'QCOM_Q6V5_MSS QCOM_PD_MAPPER QCOM_RMTFS_MEM QRTR QRTR_SMD RPMSG_QCOM_GLINK_SMEM ATH10K_SNOC'.split():
        require(f'CONFIG_{name}=y' in config, name)
    for name in ['QCOM_IPA', 'WWAN', 'GNSS']:
        require(f'# CONFIG_{name} is not set' in config, name)


def check_context():
    names = 'mba.mbn modem.mbn ipa_fws.mbn wlanmdsp.mbn modemr.jsn modemuw.jsn'.split()
    manifest = (pkg / 'firmware.files').read_bytes()
    require(hashlib.sha512(manifest).hexdigest() + '  firmware.files' in
            (pkg / 'APKBUILD').read_text().splitlines(), 'manifest integrity')
    files = set(manifest.decode().splitlines())
    base = 'op6t/spectreos/apps/firmware-oneplus-sdm845/lib/firmware/'
    expected = {'qcom/sdm845/oneplus6/' + n for n in names}
    require(all('./lib/firmware/' + f in files for f in expected), 'package paths')
    require(not any(board in f or '/OnePlus/enchilada/' in f for f in files), 'review aliases')
    expected.add('postmarketos/' + board)
    with gzip.open(ref / 'op6t.index.jsonl.gz') as listing:
        for line in listing:
            if b'firmware-oneplus-sdm845/lib/firmware/' in line:
                path, size, _, _ = json.loads(line)
                if path.startswith(base) and size > 0:
                    expected.discard(path[len(base):])
    require(not expected, expected)
    mapper = (work / 'mainline/drivers/soc/qcom/qcom_pd_mapper.c').read_text()
    table = mapper.split('*sdm845_domains[] = {', 1)[1].split('};', 1)[0]
    require('&mpss_wlan_pd,' in table and '&mpss_root_pd,' in table and
            '&mpss_root_pd_gps,' not in table, 'SDM845 domains')
    require(re.search(r'mpss_wlan_pd = \{[^}]*"msm/modem/wlan_pd"[^}]*"wlan/fw"', mapper),
            'WLAN domain')


if __name__ == '__main__':
    check_image()
    check_context()
    log = capture(work / 'private/uboot.GDAGnx3W', image)
    verify(log)
    for i in [1, 2]:
        require(f';bindings {i} class/remoteproc present=yes count=0\n' in log, 'remoteproc')
    print('PASS offline MSS, IPA, GLINK, WLAN map, package references and Lab isolation')
