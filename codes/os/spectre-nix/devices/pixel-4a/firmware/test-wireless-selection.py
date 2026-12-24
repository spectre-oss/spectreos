#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Compile Linux WCN3990 selection paths with synthetic IDs and no firmware."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile

drivers = Path(sys.argv[1]) / "drivers"
ath = drivers / "net/wireless/ath/ath10k"
core = (ath / "core.c").read_text()
headers = (ath / "core.h").read_text() + (ath / "hw.h").read_text()
bt = (drivers / "bluetooth/btqca.c").read_text()
qca = (drivers / "bluetooth/btqca.h").read_text()
uart = (drivers / "bluetooth/hci_qca.c").read_text()


def function(src, name):
    return re.search(r"^(?:static )?[a-z *]+\b" + name + r"\(.*?^}", src,
                     re.S | re.M).group() + "\n"


def define(src, name):
    return re.search(r"^#define " + name + r"\b.*?(?<!\\)$", src, re.M | re.S).group() + "\n"


program = r"""
#include <assert.h>
#include <errno.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#define scnprintf snprintf
#define ath10k_dbg(...) ((void)0)
#define ath10k_err(...) ((void)0)
enum ath10k_bus { ATH10K_BUS_SNOC, ATH10K_BUS_PCI, ATH10K_BUS_USB,
                  ATH10K_BUS_AHB, ATH10K_BUS_SDIO };
enum { ATH10K_BD_IE_BOARD, ATH10K_BD_IE_BOARD_EXT };
"""
for name in ["ATH10K_SMBIOS_BDF_EXT_STR_LENGTH", "ATH10K_BOARD_API2_FILE",
             "ATH10K_FW_FILE_BASE", "ATH10K_FW_API_MAX", "ATH10K_FW_API_MIN"]:
    program += define(headers, name)
program += function(headers, "ath10k_bus_str")
program += r"""
struct ath10k {
 struct { enum ath10k_bus bus; } hif;
 struct {
  bool bmi_ids_valid, qmi_ids_valid;
  unsigned bmi_chip_id,bmi_board_id,qmi_board_id,qmi_chip_id;
  unsigned vendor,device,subsystem_vendor,subsystem_device;
  char bdf_ext[ATH10K_SMBIOS_BDF_EXT_STR_LENGTH];
 } id;
 int bd_api,fw_api;
};
static int board_rc, fw_ok, requests;
#define ath10k_core_create_eboard_name(...) (-EINVAL)
#define ath10k_core_fetch_board_data_api_1(...) (-ENOENT)
static int ath10k_core_fetch_board_data_api_n(struct ath10k *ar,
 const char *a,const char *b,const char *c,const char *file) {
 assert(!strcmp(file,"board-2.bin"));
 assert(!strcmp(a,"bus=snoc,qmi-board-id=ff,qmi-chip-id=1a,variant=google_sunfish"));
 assert(!strcmp(b,"bus=snoc,qmi-board-id=ff,qmi-chip-id=1a"));
 assert(!strcmp(c,"bus=snoc,qmi-board-id=ff"));
 return board_rc;
}
#define ath10k_fetch_cal_file(ar) ((void)0)
#define ath10k_core_fetch_firmware_api_n(ar,name,target) record(name)
static int record(const char *name) {
 const char *names[]={"firmware-6.bin","firmware-5.bin","firmware-4.bin",
                      "firmware-3.bin","firmware-2.bin"};
 assert(requests<5 && !strcmp(names[requests],name));
 return ++requests==fw_ok?0:-ENOENT;
}
"""
for name in ["ath10k_core_create_board_name", "ath10k_core_fetch_board_file",
             "ath10k_core_get_fw_name", "ath10k_core_fetch_firmware_files"]:
    program += function(core, name)
program += define(qca, "QCA_WCN3991_SOC_ID") + define(qca, "get_soc_ver")
program += r"""
#define le32_to_cpu(x) (x)
#define le16_to_cpu(x) (x)
#define strscpy(out,in,n) snprintf(out,n,"%s",in)
"""
program += function(bt, "qca_filename_has_extension") + function(bt, "qca_get_alt_nvm_file")
setup = function(bt, "qca_uart_setup")
blocks = re.findall(r"case QCA_WCN3998:(.*?)break;", setup, re.S)
program += r"""
static void names(unsigned soc,unsigned rom,const char *patch,const char *nvm){
 struct { unsigned soc_id,rom_ver; } ver={soc,rom};
 struct { char fwname[64]; } config;
 const char *variant="";
 unsigned soc_ver=get_soc_ver(ver.soc_id,ver.rom_ver),rom_ver;
"""
program += setup.split("else if (soc_type == QCA_WCN3998)", 1)[1].split("else\n", 1)[1].split(";", 1)[0] + ";"
program += blocks[0] + "assert(!strcmp(config.fwname,patch));" + blocks[1]
program += r"""
 assert(!strcmp(config.fwname,nvm));
 assert(!qca_get_alt_nvm_file(config.fwname,sizeof(config.fwname)));
}
#define set_bit(flag,target) (rom=true)
static void fallback(int ret,int expected,bool want_rom){
 bool rom=false;
 if (!ret) {
"""
start = uart.index("} else if (ret == -ENOENT)", uart.index("ret = qca_uart_setup("))
program += uart[start:uart.index("\nout:", start)]
program += r"""
 assert(ret==expected && rom==want_rom);
}
int main(void){
 struct ath10k ar={.hif.bus=ATH10K_BUS_SNOC,.id={.qmi_ids_valid=true,
   .qmi_board_id=255,.qmi_chip_id=26,.bdf_ext="google_sunfish"}};
 assert(!ath10k_core_fetch_board_file(&ar,ATH10K_BD_IE_BOARD) && ar.bd_api==2);
 board_rc=-ENOENT;
 assert(ath10k_core_fetch_board_file(&ar,ATH10K_BD_IE_BOARD)==-ENOENT && ar.bd_api==1);
 assert(ath10k_core_fetch_firmware_files(&ar)==-ENOENT && requests==5);
 requests=0;fw_ok=2;
 assert(!ath10k_core_fetch_firmware_files(&ar) && requests==2 && ar.fw_api==5);
 puts("PASS SNOC variant, two fallback keys, API1 failure and firmware API 6 through 2");
 names(0,0x0201,"qca/crbtfw21.tlv","qca/crnv21.bin");
 names(0x40014320,0x0201,"qca/crbtfw21.tlv","qca/crnv21u.bin");
 names(0x40014320,0x0302,"qca/crbtfw32.tlv","qca/crnv32u.bin");
 fallback(-ENOENT,0,true);fallback(-EAGAIN,0,true);
 fallback(-EIO,-EIO,false);fallback(0,0,false);
 puts("PASS three synthetic Bluetooth IDs, NVM retry policy and four setup outcomes");
}
"""
with tempfile.TemporaryDirectory() as tmp:
    exe = Path(tmp) / "wireless"
    subprocess.run(["cc", "-Wall", "-Werror", "-x", "c", "-", "-o", exe],
                   input=program, text=True, check=True)
    subprocess.run([exe], check=True)
