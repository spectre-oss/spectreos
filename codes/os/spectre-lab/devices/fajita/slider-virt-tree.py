# SPDX-License-Identifier: GPL-2.0-only
"""Copy the two Lab input nodes into a disposable QEMU virt DT."""
from pathlib import Path
import re
import subprocess
import sys

w = Path(sys.argv[1])
k = Path(sys.argv[2]) if len(sys.argv)>2 else w / 'slider-virt'
dtc = w / 'kernel/scripts/dtc/dtc'


def decode(path):
    return subprocess.check_output([dtc, '-q', '-I', 'dtb', '-O', 'dts', path], text=True)


board = decode(w / 'fajita.dtb')
virt = decode(k / 'base.dtb')
nodes = '''
    switch-simulator {
        compatible = "gpio-simulator";
        switches: bank {
            gpio-controller;
            #gpio-cells = <2>;
            ngpios = <127>;
        };
    };
'''
for name, pins in [('alert-slider', [126, 52, 24]), ('gpio-hall-sensor', [124])]:
    node, = re.findall(r'^\t' + name + r' \{.*?^\t\};', board, re.M | re.S)
    node = re.sub(r'^\s*pinctrl-.*?;','',node,flags=re.M)
    node = re.sub(r'gpios = <0x[\da-f]+ ', 'gpios = <&switches ', node)
    if [int(n, 16) for n in re.findall(r'gpios = <&switches (0x[\da-f]+) 0x01>;', node)] != pins:
        raise ValueError(name)
    nodes += node + '\n'
subprocess.run([dtc, '-q', '-I', 'dts', '-O', 'dtb', '-o', k / 'switch.dtb'],
               input=virt.rstrip().removesuffix('};') + nodes + '};\n', text=True, check=True)
