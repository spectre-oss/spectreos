"""Regenerate the reviewed Fajita tables offline with Python and pylibfdt."""
import hashlib
from pathlib import Path
import re
import xml.etree.ElementTree as ET

import libfdt

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
WORK = ROOT / "dist/os/spectre-lab/fajita"
REF = ROOT / "context/linux-on-phone/op6t/reference"
CACHE = WORK / "inventory"


def table(title, header, rows):
    lines = ["## " + title, "", "| " + " | ".join(header) + " |",
             "|" + "---|" * len(header)]
    for row in rows:
        assert len(row) == len(header)
        cells = [str(x or "—").replace("|", "&#124;").replace("<<", "&lt;&lt;").replace("\n", " ") for x in row]
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines) + "\n\n"


def nodes(name):
    dt = libfdt.Fdt((WORK / name).read_bytes())
    result = {}

    def visit(off, path, parent):
        def prop(key):
            value = dt.getprop(off, key, quiet=(libfdt.NOTFOUND,))
            return "" if isinstance(value, int) else bytes(value).rstrip(b"\0").decode().replace("\0", ", ")

        state = prop("status") or "okay"
        if parent != "okay" and state == "okay":
            state = "parent off"
        compatible = prop("compatible")
        firmware = prop("firmware-name")
        if compatible or firmware:
            result[path] = compatible, state, firmware
        sub = dt.first_subnode(off, quiet=(libfdt.NOTFOUND,))
        while sub >= 0:
            visit(sub, path.rstrip("/") + "/" + dt.get_name(sub), state)
            sub = dt.next_subnode(sub, quiet=(libfdt.NOTFOUND,))

    visit(0, "/", "okay")
    return result


def config(path):
    return dict(re.findall(r"^CONFIG_(\w+)=(y|m)$", path.read_text(), re.M))


def board():
    base, lab = nodes("inventory/board.dtb"), nodes("fajita.dtb")
    assert base.keys() == lab.keys()
    rows = []
    for path, (compat, status, fw) in sorted(base.items()):
        other, active, requested = lab[path]
        assert (compat, fw) == (other, requested)
        rows.append((path, compat, status, active, fw))
    old, = (REF / "0.1.12/fajita").glob("*-kernel/kernel/build.config")
    previous, current = config(old), config(WORK / "kernel/.config")
    doc = "# Fajita board and Lab comparison\n\n[Inventory and task mapping](INVENTORY.md). Effective DT status includes disabled ancestors. A node is a declaration, not a probe. Kconfig lists built-in (y) and modular (m) selections. A dash means no selection in that build. Lumire is historical Linux, not Android.\n\n"
    doc += table("Device tree", ["Path", "Compatible", "Board", "Lab", "Firmware"],
                 sorted(rows, key=lambda row: row[2] == row[3]))
    doc += table("Kernel selections", ["CONFIG symbol", "Lumire", "Lab"],
                 ((k, previous.get(k), current.get(k)) for k in sorted(previous.keys() | current.keys())))
    return doc


def venus():
    path = WORK / "mainline/drivers/media/platform/qcom/venus/hfi_platform_v4.c"
    source = path.read_text().split("caps_lite[]")[0]
    rows = []
    for block in source.split(".codec = HFI_VIDEO_CODEC_")[1:]:
        codec = block.split(",")[0]
        direction = re.search(r"VIDC_SESSION_TYPE_(\w+)", block)[1]
        fields = []
        for key in ("caps", "pl", "fmts"):
            values = re.findall(r"\." + key + r"\[\d+\]\s*=\s*\{([^}]+)\}", block)
            assert len(values) == int(re.search(r"\.num_" + key + r" = (\d+)", block)[1])
            fields.append("<br>".join(re.sub(r"HFI_(CAPABILITY_|COLOR_FORMAT_|BUFFER_)?", "", v) for v in values))
        rows.append((direction, codec, *fields))
    assert len(rows) == 8
    return table("Venus HFI v4 static limits · FW-V · #53",
                 ["Direction", "Codec", "Parameter, min, max, step", "Profile and level", "Buffer and format"], rows)


def attrs(node):
    return " ".join(f"{k}={v}" for k, v in node.items())


def media():
    doc = "# Fajita codec declarations\n\nSee [inventory](INVENTORY.md) for sources, firmware, API restrictions and missing data. All modes below are untested. Limits are independent. Omitted values are unknown. Android policy includes logical and external routes.\n\n"
    doc += venus()
    for path in sorted(CACHE.glob("*.xml")):
        tree = ET.parse(path)
        rows = []
        for group in tree.iter():
            for child in group:
                if child.tag in {
                    "MediaCodec", "EncoderProfile", "mixPort", "devicePort",
                    "ImageEncoding", "ImageDecoding", "EncoderOutputFileFormat",
                    "ExportVideoProfile", "Domain", "Setting", "route",
                    "globalConfiguration", "Include",
                } or child.tag.endswith("Cap") or child.tag.endswith("}include"):
                    details = "<br>".join(n.tag + " " + attrs(n) for n in child.iter() if n is not child)
                    rows.append(((group.tag + " " + attrs(group)).strip(), child.tag.split("}")[-1], attrs(child), details))
        if rows:
            doc += table(path.name, ["Group", "Entry", "Mode", "Declared settings"], rows)
    files = sorted(p for p in CACHE.iterdir() if p.suffix in (".xml", ".mk", ".txt", ".prop"))
    return doc + table("Public source fingerprints", ["Local filename", "SHA-256"],
                       ((p.name, hashlib.sha256(p.read_bytes()).hexdigest()) for p in files))


if __name__ == "__main__":
    for name, content in [("BOARD.md", board()), ("CODECS.md", media())]:
        (HERE / name).write_text(content.rstrip() + "\n")
