"""Print Lab resource references in DT order as TSV (requires pylibfdt)."""
from pathlib import Path
import struct
import sys

import libfdt


def walk(dt, node=0, prefix="", enabled=True):
    path = prefix + "/" + dt.get_name(node)
    props = {}
    quiet = (libfdt.NOTFOUND,)
    p = dt.first_property_offset(node, quiet)
    while p >= 0:
        prop = dt.get_property_by_offset(p)
        props[prop.name] = bytes(prop)
        p = dt.next_property_offset(p, quiet)
    enabled = enabled and props.get("status", b"okay").rstrip(b"\0") in (b"ok", b"okay")
    yield path, enabled, props
    child = dt.first_subnode(node, quiet)
    while child >= 0:
        yield from walk(dt, child, path.rstrip("/"), enabled)
        child = dt.next_subnode(child, quiet)


def resources(dt):
    nodes = list(walk(dt))
    providers = {int.from_bytes(p["phandle"], "big"): (path, active, p)
                 for path, active, p in nodes if "phandle" in p}
    specs = {"clocks": "#clock-cells", "power-domains": "#power-domain-cells",
             "iommus": "#iommu-cells", "interconnects": "#interconnect-cells",
             "qcom,freq-domain": "#freq-domain-cells", "cpu-idle-states": None}
    for path, active, props in nodes:
        for key, raw in props.items():
            if key not in specs and not key.endswith("-supply"):
                continue
            cells = struct.unpack(f">{len(raw)//4}I", raw)
            i = index = 0
            while i < len(cells):
                handle = cells[i]
                i += 1
                if handle:
                    target, available, provider = providers[handle]
                    field = specs.get(key)
                    n = int.from_bytes(provider[field], "big") if field else 0
                    if i + n > len(cells):
                        raise ValueError((path, key, index))
                    args = " ".join(map(hex, cells[i:i+n]))
                    yield path, int(active), key, index, target, int(available), args
                    i += n
                index += 1


if __name__ == "__main__":
    tree = libfdt.Fdt(Path(sys.argv[1]).read_bytes())
    print("consumer", "enabled", "property", "index", "provider", "provider_enabled", "args", sep="\t")
    for row in resources(tree):
        print(*row, sep="\t")
