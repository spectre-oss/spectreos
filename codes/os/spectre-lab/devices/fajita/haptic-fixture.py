"""Compile the patched functions with stand-in OF and register operations."""
from pathlib import Path
import re
import sys

w = Path(sys.argv[1])
source = (w/'haptic-objects/qcom-spmi-haptics.c').read_text()
board = (w/'inventory/fp58/fajita.dtsi').read_text().split('&pmi8998_haptics {')[1].split('};')[0]
for key, value in [('wave-shape','"sine"'), ('play-mode','"buffer"'), ('vmax-mv','<2088>'),
                   ('wave-play-rate-us','<4255>'), ('brake-pattern','<0x3 0x3 0x3 0x3>'),
                   ('lra-res-cal-period','<32>'), ('lra-auto-res-mode','"zxd-eop"')]:
    if f'qcom,{key} = {value};' not in board:
        raise ValueError(key)
for name in ['HAP_VMAX_CFG_REG','HAP_VMAX_OVD_BIT','HAP_VMAX_MASK','HAP_VMAX_MIN_MV',
             'HAP_VMAX_MAX_MV','HAP_RATE_CFG1_REG','HAP_RATE_CFG1_MASK','HAP_RATE_CFG2_MASK',
             'HAP_RATE_CFG2_SHIFT','HAP_RATE_CFG_STEP_US','HAP_BRAKE_PAT_LEN',
             'HAP_BRAKE_PAT_MASK','HAP_EN_CTL2_REG','BRAKE_EN_BIT','HAP_BRAKE_REG','SC_MAX_COUNT']:
    print(re.search(r'^#define '+name+r'\s+.*$',source,re.M)[0])
for name in ['fajita_voltage','fajita_tuning','spmi_haptics_write_vmax','spmi_haptics_write_play_rate',
             'spmi_haptics_write_brake','spmi_haptics_enable','spmi_haptics_disable',
             'spmi_haptics_work','fajita_stop','spmi_haptics_play_effect']:
    print(re.search(r'^static \w+ '+name+r'\(.*?^}',source,re.M|re.S)[0])
