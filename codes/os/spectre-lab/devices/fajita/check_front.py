"""Check the restricted camera identity profiles, including negative controls."""
from pathlib import Path
import struct
import sys
import libfdt
from platform_inventory import walk

cci = "/soc@0/cci@ac4a000"
dual = "--dual-id" in sys.argv
profile = "main" if "--main-id" in sys.argv else "aux" if "--aux-id" in sys.argv else "front"
camss = "/soc@0/camss@acb3000"
cci_clients = {cci + f"/i2c-bus@{i}/camera@10" for i in (0, 1)}
allowed = cci_clients | {camss} if dual else {cci + "/i2c-bus@" + ("1" if profile == "aux" else "0") + "/camera@" + ("1a" if profile == "main" else "10")}


def cells(*values):
    return struct.pack(">" + "I"*len(values), *values)


def wiring(profile):
    aux = profile == "aux"
    main = profile == "main"
    bus, phy, mclk, reset_gpio, mclk_pin, ana, dig, freq = (
        (0, 0, 0, 28, 13, 27, 8, 500399375) if main else
        (1, 1, 2, 23, 15, 78, 79, 500000000) if aux else
        (0, 2, 1, 9, 14, 104, 117, 654000000))
    address = 26 if main else 16
    model = "imx519" if main else "imx376k" if aux else "imx371"
    sensor = cci + f"/i2c-bus@{bus}/camera@{address:x}"
    camss = "/soc@0/camss@acb3000"
    out = sensor + "/port/endpoint"
    sink = camss + f"/ports/port@{phy}/endpoint"
    tlmm = "/soc@0/pinctrl@3400000"
    clock = "/soc@0/clock-controller@ad00000"
    regs = "/soc@0/rsc@179c0000/regulators-"
    analog = f"/{profile}-analog-regulator"
    digital = f"/{profile}-digital-regulator"
    io = regs + "0/lvs1"
    return main, model, sensor, out, sink, analog, digital, io, address, mclk, reset_gpio, mclk_pin, ana, dig, freq, tlmm, clock, regs


def verify(tree):
    rows = list(walk(tree))
    nodes = {p: props for p, _, props in rows}
    active = {p for p, enabled, _ in rows if enabled}
    for name in (("front", "aux") if dual else (profile,)):
        verify_sensor(nodes, active, name)


def verify_sensor(nodes, active, profile):
    main, model, sensor, out, sink, analog, digital, io, address, mclk, reset_gpio, mclk_pin, ana, dig, freq, tlmm, clock, regs = wiring(profile)

    def ref(p):
        return nodes[p]["phandle"]

    def expect(p, **props):
        for key, value in props.items():
            if nodes[p].get(key.replace("_", "-")) != value:
                raise ValueError(f"{p} {key}")

    if not {sensor, out, analog, digital, io, tlmm, clock} <= active or (camss in active) != dual:
        raise ValueError("unexpected enabled devices")
    if dual:
        if "spectre,identity-only" in nodes[sensor] or "lens-focus" in nodes[sensor]:
            raise ValueError(sensor)
        expect(camss, compatible=b"qcom,sdm845-camss\0")
        expect(camss, vdda_phy_supply=ref(regs+"0/ldo1"), vdda_pll_supply=ref(regs+"0/ldo26"))
        for rail, uv in (("ldo1", 880000), ("ldo26", 1200000)):
            expect(regs+"0/"+rail, regulator_min_microvolt=cells(uv), regulator_max_microvolt=cells(uv))
        endpoints = {p for p in active if p.startswith(camss+"/ports/") and "/endpoint" in p}
        if endpoints != {camss+f"/ports/port@{i}/endpoint" for i in (1, 2)}:
            raise ValueError("unexpected CSI endpoint")
    else:
        expect(sensor, **{"spectre,identity-only": b""})
    expect(sensor, compatible=f"sony,{model}\0".encode(), reg=cells(address),
           reset_gpios=ref(tlmm)+cells(reset_gpio, 1), clocks=ref(clock)+cells(66 + 2*mclk),
           clock_frequency=cells(24000000), clock_names=b"xclk\0",
           power_domains=ref(clock)+cells(5), vana_supply=ref(analog),
           vcore_supply=ref(digital), vio_supply=ref(io))
    reset = tlmm + f"/{profile}-reset-state"
    expect(reset, pins=f"gpio{reset_gpio}\0".encode(), function=b"gpio\0")
    for i, state in enumerate(("default", "sleep")):
        pin = tlmm + f"/cam-mclk{mclk}-" + state + "-state"
        expect(pin, pins=f"gpio{mclk_pin}\0".encode(), function=b"cam_mclk\0")
        expect(sensor, **{f"pinctrl-{i}": ref(pin)+ref(reset)})
    for p, voltage in [(analog, 2800000), (digital, 1050000), (io, 1800000)]:
        expect(p, regulator_min_microvolt=cells(voltage), regulator_max_microvolt=cells(voltage))
    for p, gpio, supply in [(analog, ana, regs+"1/bob"), (digital, dig, regs+"0/smps3")]:
        expect(p, compatible=b"regulator-fixed\0", gpio=ref(tlmm)+cells(gpio, 0),
               enable_active_high=b"", vin_supply=ref(supply))
        if {"regulator-boot-on", "regulator-always-on"} & nodes[p].keys():
            raise ValueError(p)
    expect(regs+"0", **{"vin-lvs-1-2-supply": ref("/pm8998-smps4")})
    if main:
        expect(sensor, assigned_clocks=ref(clock)+cells(66), assigned_clock_rates=cells(24000000))
        expect(out, bus_type=cells(1))
    expect(out, remote_endpoint=ref(sink), data_lanes=cells(1,2,3) if main else cells(1,2,3,4),
           link_frequencies=cells(0,freq))
    expect(sink, remote_endpoint=ref(out), data_lanes=cells(0,1,2) if main else cells(0,1,2,3), bus_type=cells(1 if main else 4))
    pins = (reset_gpio, mclk_pin, ana, dig, 77)
    reserved = {v["phandle"] for v in nodes.values() if "phandle" in v and
                any(f"gpio{n}".encode() in v.get("pins", b"").split(b"\0") for n in pins)}
    for p in active - {sensor, analog, digital}:
        if p not in allowed and p.startswith(cci+"/i2c-bus@") and "/" in p[len(cci)+1:] and "reg" in nodes[p]:
            raise ValueError(p)
        for k, v in nodes[p].items():
            if k.endswith(("gpio", "gpios")) and any(ref(tlmm)+cells(n) in v for n in pins):
                raise ValueError(p)
            if k.startswith("pinctrl-") and any(h in v for h in reserved):
                raise ValueError(p)


def run():
    data = Path(sys.argv[1]).read_bytes()
    verify(libfdt.Fdt(data))
    for name in (("front", "aux") if dual else (profile,)):
        controls(data, name)


def controls(data, profile):
    main, model, sensor, out, sink, analog, digital, io, *_ = wiring(profile)
    tests = [(p, "regulator-min-microvolt") for p in (analog, digital, io)]
    tests += [(sensor, k) for k in ("reg", "clocks", "clock-frequency", "reset-gpios",
                                    "pinctrl-0", "power-domains", "vcore-supply")]
    tests += [(sensor, "spectre,identity-only"), (analog, "gpio"), (digital, "gpio"), (sink, "remote-endpoint"), (out, "data-lanes"), (out, "link-frequencies"),
              (camss, "status"), (cci+"/i2c-bus@0/extra@12", "reg")]
    if main:
        tests += [(sensor, "assigned-clock-rates"), (out, "bus-type"), (sink, "bus-type")]
    if dual:
        tests += [(camss, "vdda-phy-supply"), (camss, "vdda-pll-supply")]
    for p, key in tests:
        dt = libfdt.Fdt(data)
        dt.resize(dt.totalsize()+1024)
        if "extra@" in p:
            dt.add_subnode(dt.path_offset(cci+"/i2c-bus@0"), "extra@12")
        dt.setprop(dt.path_offset(p), key, (b"disabled\0" if dual else b"okay\0") if key == "status" else cells(18))
        try:
            verify(dt)
        except ValueError:
            continue
        raise SystemExit(f"Accepted invalid {p} {key}")
    print(f"PASS {model} wiring and {len(tests)} negative controls")


if __name__ == "__main__":
    run()
