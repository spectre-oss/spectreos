"""Read-only evidence check for the #115 Lab image and archived package lists."""
import gzip
import hashlib
from pathlib import Path
import re
import struct
import subprocess
import zlib

from platform_inventory import libfdt, walk

root = Path(__file__).resolve().parents[5]
work = root / 'dist/os/spectre-lab/fajita'
build = work / 'uboot61/build.DsMa4IUt'
pkg = root / 'context/linux-on-phone/op6t/reference/op6t/phone-info/firmware-oneplus-sdm845'


def require(ok, message):
    if not ok:
        raise ValueError(message)


def main():
    recipe = (pkg / 'APKBUILD').read_text()
    for name in ('firmware.files', 'sensor.files', '30-oneplus-sdm845-firmware-ci.files'):
        digest = hashlib.sha512((pkg / name).read_bytes()).hexdigest()
        require(f'{digest}  {name}' in recipe.splitlines(), name)
    files = set((pkg / 'firmware.files').read_text().splitlines())
    image = (build / 'boot.img').read_bytes()
    require(hashlib.sha256(image).hexdigest() ==
            '7c5b073efeecac69d8a155bfe657dba07512678f0c71405bbf337ffca6279469', 'unexpected image')
    size, _, length, _, _, _, _, page = struct.unpack_from('<8I', image, 8)
    start = page + (size + page - 1) // page * page
    payload = image[start:start + length]
    require(payload == (build / 'lab.gz').read_bytes(), 'ramdisk differs')
    listing = subprocess.run(['cpio', '-it', '--quiet'], input=gzip.decompress(payload),
                             stdout=subprocess.PIPE, check=True).stdout.decode().splitlines()
    require(not any('firmware' in entry or 'adsp' in entry for entry in listing), 'inspect ramdisk')
    stream = zlib.decompressobj(31)
    stage = stream.decompress(image[page:page + size])
    require((work / 'audio-ngd/arch/arm64/boot/Image').read_bytes() in stage, 'kernel differs')
    for blob in (stream.unused_data, (build / 'handoff.dtb').read_bytes()):
        nodes = list(walk(libfdt.Fdt(blob)))
        require(b'qcom,sdm845' in nodes[0][2]['compatible'].split(b'\0'), 'board')
        [(enabled, props)] = [(on, p) for path, on, p in nodes if path == '/remoteproc-adsp']
        request = props['firmware-name'].rstrip(b'\0').decode()
        require(not enabled and request == 'qcom/sdm845/OnePlus/enchilada/adsp.mbn', 'ADSP DT')
    require('./lib/firmware/' + request not in files, 'review new package')
    for name in ('adsp.mbn', 'adspr.jsn', 'adspua.jsn'):
        require('./lib/firmware/qcom/sdm845/oneplus6/' + name in files, name)
    config = (work / 'audio-ngd/.config').read_text().splitlines()
    for option in ('QCOM_PD_MAPPER=y', 'QCOM_PDR_HELPERS=y', 'QRTR=y', 'EXTRA_FIRMWARE=""'):
        require('CONFIG_' + option in config, option)
    mapper = (work / 'mainline/drivers/soc/qcom/qcom_pd_mapper.c').read_text()
    for pattern in (r'"qcom,sdm845",\s+\.data = sdm845_domains',
                    r'sdm845_domains\[\] = \{[^}]*&adsp_audio_pd,',
                    r'adsp_audio_pd = \{[^}]*"msm/adsp/audio_pd"[^}]*"avs/audio"'):
        require(re.search(pattern, mapper), pattern)
    print('PASS #115 ADSP disabled, no ramdisk firmware, differing package path, static audio map')
    by_path = {path: (on, p) for path, on, p in nodes}
    wifi_on, wifi = by_path['/soc@0/wifi@18800000']
    bt_on, bt = by_path['/soc@0/geniqup@8c0000/serial@898000/bluetooth']
    require(wifi_on and wifi['compatible'].split(b'\0')[0] == b'qcom,wcn3990-wifi', 'Wi-Fi')
    require(bt_on and bt['compatible'].split(b'\0')[0] == b'qcom,wcn3990-bt', 'Bluetooth')
    require(not by_path['/soc@0/remoteproc@4080000'][0], 'MSS enabled')
    require(wifi['qcom,calibration-variant'] == b'oneplus_sdm845\0' and
            'qcom,snoc-host-cap-8bit-quirk' in wifi, 'board properties')
    require(bt['firmware-name'] == b'OnePlus/enchilada/crnv21.bin\0', 'NVM')
    for key in ('BT', 'WIRELESS', 'WLAN'):
        require(f'# CONFIG_{key} is not set' in config, key)
    for name in ('postmarketos/qca/crbtfw21.tlv', 'qca/oneplus6/crnv21.bin',
                 'qcom/sdm845/oneplus6/wlanmdsp.mbn'):
        require('./lib/firmware/' + name in files, name)
    print('PASS #115 WCN3990 DT enabled, MSS disabled, wireless stacks absent')


if __name__ == '__main__':
    main()
