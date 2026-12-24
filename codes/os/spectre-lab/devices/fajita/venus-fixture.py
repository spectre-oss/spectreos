"""Generate a private ARM64 driver fixture from the pinned GPL kernel."""
import re
from pathlib import Path
import sys

src = Path(sys.argv[1])/'mainline/drivers/media/platform/qcom/venus'
def read(file):
    return (src/file).read_text()

def emit(file, pattern):
    print(re.search(pattern, read(file), re.M | re.S)[0])

for line in (read('hfi_helper.h')+read('hfi.h')).splitlines():
    if re.match(r'#define (HFI_VIDEO_CODEC_|HFI_BUFFER_(INPUT|OUTPUT)|VIDC_SESSION_TYPE_|VIDC_BITDEPTH_10|HFI_COLOR_FORMAT_(NV12|NV21|P010|YUV420_TP10_UBWC)\b|HFI_COLOR_FORMAT_NV12_UBWC\b)',line):
        print(line)
emit('core.h', r'enum venus_fmt \{.*?^};')
emit('core.h', r'struct venus_format \{.*?^};')
# Retain the actual AR50 format lists and counts, omitting unrelated limits.
print('static struct hfi_plat_caps ar50_caps[] = {')
for entry in read('hfi_platform_v4.c').split('caps[] = {')[1].split('caps_lite[]')[0].split('.codec = ')[1:]:
    print('{ .codec = '+entry.splitlines()[0])
    for line in entry.splitlines()[1:]:
        if line.strip().startswith(('.domain =', '.fmts[', '.num_fmts =')):
            print(line)
    print('},')
print('};')
emit('core.h', r'static inline struct hfi_plat_caps \*\nvenus_caps_by_codec\(.*?^}')
emit('hfi_platform_v4.c',r'static void get_codecs\(.*?^}')
for name in ['venus_helper_check_codec','to_hfi_raw_fmt','find_fmt_from_caps','venus_helper_check_format']:
    emit('helpers.c',r'^(?:static )?(?:bool|u32) '+name+r'\(.*?^}')
for prefix in ['vdec','venc']:
    file = prefix+'.c'
    emit(file,r'static const struct venus_format '+prefix+r'_formats\[\] = \{.*?^};')
    print('#define find_format_by_index '+prefix+'_by_index')
    emit(file,r'static const struct venus_format \*\nfind_format_by_index\(.*?^}')
    print('#undef find_format_by_index')
