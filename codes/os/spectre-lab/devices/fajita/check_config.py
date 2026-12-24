# SPDX-License-Identifier: GPL-2.0-only
"""Check resolved Kconfig, including settings which dependencies may drop."""
from pathlib import Path
import sys

required = """
ARCH_QCOM ARM64_4K_PAGES BLK_DEV_INITRD RD_GZIP BINFMT_SCRIPT DEVTMPFS PROC_FS SYSFS
PINCTRL_SDM845 INTERCONNECT_QCOM_SDM845 SDM_GCC_845 SDM_GPUCC_845 SDM_DISPCC_845
QCOM_RPMH QCOM_RPMHPD REGULATOR_QCOM_RPMH REGULATOR_QCOM_LABIBB
SPMI_MSM_PMIC_ARB MFD_SPMI_PMIC POWER_RESET_QCOM_PON INPUT_PM8941_PWRKEY
QCOM_TSENS QCOM_SPMI_TEMP_ALARM ARM_SMMU_QCOM
DRM_MSM_DPU DRM_MSM_DSI DRM_MSM_DSI_10NM_PHY DRM_PANEL_SAMSUNG_S6E3FC2X01
I2C_QCOM_GENI RMI4_CORE RMI4_I2C RMI4_F12 KEYBOARD_GPIO
PHY_QCOM_QUSB2 USB_DWC3_QCOM USB_GADGET USB_CONFIGFS_ACM CONFIGFS_FS
""".split()
exclude = """
SCSI SCSI_UFSHCD MMC PHY_QCOM_QMP_UFS USB_STORAGE USB_CONFIGFS_MASS_STORAGE
BLK_DEV_NVME U_SERIAL_CONSOLE MODULES BATTERY_BQ27XXX_DT_UPDATES_NVM PINCTRL_SM7150
INTERCONNECT_QCOM_SM7150 DRM_PANEL_SAMSUNG_AMS581VF01 SUNFISH_FPC_LAB
""".split()
cfg = dict(line[7:].split("=", 1) for line in Path(sys.argv[1]).read_text().splitlines()
           if line.startswith("CONFIG_"))
bad = [k for k in required if cfg.get(k) != "y"]
bad += [k for k in exclude if cfg.get(k) in ("m", "y")]
bad += [k for k, v in {"EXTRA_FIRMWARE": '""', "LOCALVERSION": '"-fajita-lab"'}.items()
        if cfg.get(k) != v]
if bad:
    raise SystemExit("Unexpected kernel configuration: " + ", ".join(bad))
print("PASS Fajita kernel configuration")
