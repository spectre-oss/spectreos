"""Isolate wireless controllers only in a private Lab tree."""
from pathlib import Path
import sys
from platform_inventory import libfdt, walk

paths = ['/soc@0/geniqup@8c0000/serial@898000/bluetooth', '/soc@0/wifi@18800000']
bt = '--bt' in sys.argv
if bt:
    sys.argv.remove('--bt')
rom = '--rom' in sys.argv
if rom:
    sys.argv.remove('--rom')
    if not bt:
        raise ValueError('ROM test needs Bluetooth')
pmu = '/wcn3990-pmu'
pin = '/soc@0/spmi@c440000/pmic@0/gpio@c000/sw-ctrl-default-state'
snoc = '--snoc' in sys.argv
if snoc:
    sys.argv.remove('--snoc')
    if not rom:
        raise ValueError('SNOC requires WCN ROM profile')
disabled = [] if snoc else paths[1:] if bt else paths
tree = libfdt.Fdt(Path(sys.argv[1]).read_bytes())
if len(sys.argv) == 3:
    before = {path: props for path, _, props in walk(tree)}
    tree.resize(tree.totalsize() + 256)
    for path in disabled:
        before[path]['status'] = b'disabled\0'
        tree.setprop_str(tree.path_offset(path), 'status', 'disabled')
    if rom:
        if (before[pin]['pins'] != b'gpio3\0' or
                before[pmu]['pinctrl-0'] != before[pin]['phandle'] or
                before[pmu]['pinctrl-names'] != b'default\0'):
            raise ValueError('unexpected WCN PMU pin state')
        for prop in ['pinctrl-0', 'pinctrl-names']:
            del before[pmu][prop]
            tree.delprop(tree.path_offset(pmu), prop)
    tree.pack()
    if before != {path: props for path, _, props in walk(tree)}:
        raise ValueError('unexpected DT change')
for path in disabled + ['/soc@0/remoteproc@4080000', '/remoteproc-adsp']:
    if bytes(tree.getprop(tree.path_offset(path), 'status')) != b'disabled\0':
        raise ValueError(path)
if len(sys.argv) == 3:
    Path(sys.argv[2]).write_bytes(tree.as_bytearray())
if bt and not any(p == paths[0] and on and props['compatible'] == b'qcom,wcn3990-bt\0'
                  for p, on, props in walk(tree)):
    raise ValueError('BT UART path unavailable')
if snoc and not any(p == paths[1] and on and props['compatible'] == b'qcom,wcn3990-wifi\0'
                    for p, on, props in walk(tree)):
    raise ValueError('SNOC disabled')
print('PASS disabled MSS and ADSP, SNOC and Bluetooth enabled' if snoc else
      'PASS disabled Wi-Fi, MSS and ADSP, Bluetooth enabled' if bt else
      'PASS disabled BT, Wi-Fi, MSS and ADSP')

if rom:
    nodes = {p: props for p, on, props in walk(tree) if on}
    if 'swctrl-gpios' not in nodes[pmu] or any(k.startswith('pinctrl-') for k in nodes[pmu]):
        raise ValueError('WCN PMU state')
    print('PASS WCN PMU retains SW_CTRL reference without GPIO3 pin reconfiguration')
