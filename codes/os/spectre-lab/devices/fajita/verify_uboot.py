#!/usr/bin/env python3
"""Check private Fastboot and ACM evidence for the Fajita handoff."""
from pathlib import Path
import re
import sys


def check(folder):
    events = (folder / "events").read_text().splitlines()
    report = (folder / "report").read_text().splitlines()
    digest = (folder / "digest").read_text().strip()
    early = digest in {
        "e5a29efc0cf80b4b31e28c07909391a6d48f00352761fc4117749932b5a7c67a",
        "8d1e35c6e49be999a3d01b3dd4400049a5e8cd574d7c95aaf8c02dfa7454b18a",
        "d085cda81660bdd8ee52c805f303101a54b2a9a32489866e61218c9b71289efc",
        "e5c621ce27a0b9909f941a906a2366995f7b5654f9ec85bb59584fd19db2615f",
        "84e62eadd991b9e381689c4cdde9013a802dd60ba49c1c1f250dea9242ea764c",
        "2dfe2ff1604a7aac44ddc4b7538c88acf12e88a2129d1bc7ba59905dbcc898bd",
        "efe43b04364081f7dc1ffd871c45078d4984fdc6da84a23d2809f8a2437f38c3",
        "7c5b073efeecac69d8a155bfe657dba07512678f0c71405bbf337ffca6279469",
        "57073059b526f712f99e958914abe5918f014bb3404779102d7539560688dbc9",
        "c21a0623e9deaac1e04191f6e836097072ca67808063b278cd3ac2595474271f",
        "8b7366b472d8583237379b5febe9f7bfa05e0cf152b1e21a7fea0676565aff8e",
        "ea27e35fee8eefc1100d64b1dd9a3c87532a63847327dbed0861b9cdba411ef5",
        "f1a5f01e7cb2565c530db0e0c1541b13421af122026954cdfd93a90525fc7e59",
        "a15baa795d5c270b30830af9af655150d550225ad87ca21b27b2c02cb4caf1a1",
        "2f5b573531ccf523584c5fe00df90b0690ea9f415ef96463afe4b1853244a2e3",
        "ff59bc668f63b9b87ca7b49a02692d6cddd97d69fa3352bbe5bddaaeca039392",
        "5ea9540524b2f08438e8d9e72b7953c3f13cdd0b7cbd6e95255f01a99086f29b",
        "04f1180b0c7a264f5e9f141979cb059aa2789116341e465502b5804056ff9077",
        "8302f1cca06ccbc072b53165f8b347f221167c590ad381f85cbbdd91844e4113",
        "6367d5907bde14b4439b4f0016d8ed0b3de5ff71f88ea82da7e5434777a9dc8c",
        "fdf1573858fc0c0d9556ae6e2b8fcfa96994ebbfa1735af0b8d67e64b43f071f",
        "a692fdd8ffd05fe75697c01b4df804c61ac06aacf968b5b6e9ceacab899cb079",
        "0754a092d0422ff9d636eb73c477a1fe6a1b2ad5cabae74adc0455b211757e09",
        "5a90aa912bde6ee7d6cdfbe02bfcc7a2b60ca05c8ca3518da6087d2e078a334a",
        "99f72e85e927db6395e02a3f987f7a4d74bcf2e2a965151285304b68548f657c",
        "81af5f4e72a368bed499ee68853e7190ab55512723f55d0fd1d7abb7c24dc942",
        "77534271c398aaebabb0292d5c534154379c9ec502bd21d6252957b17fd0b44b",
        "5d7a6b215525be3f2095643a40968db12226b404dd159ebb47c6be398f9b6ae6",
        "e9e54bd606b74d3eb37263d49a765cc3c5864dc440c37276f280d2dd10f343ab",
        "b96c87171f0529aba087d4a993879e8c9082a23fe59c0c4c2a67f8228645981d",
        "8bc12846c6cc3585cac46a59ebb10a19229dc26475830108e8ebba6c28acd37f",
        "d549dcd1739edc80d0fd6563183d7dbfd286d9b6d78cd65f1e5e1489e0c13b97",
        "346c2706dc02f87c0ce7ef779af6f2e16a7b57c1e8b4f32d2c93e5df3e48893b",
        "43636ae3cde4d864d9fd867d9db9a5697c734f41e42e7680943cc574a1a11858",
        "a459f85f46701ee50608e816fe6c9b05bbe3545eb18398e7f55696f5e6bcf161",
        "56f3b152a3d1ac5e109700ccd7a0fc8751faa911aaef49b10f06488e557c752a",
        "c063b54e9479bab3caa554b1a0b607ea19745819b6e42f286371d41b2feacebb",
        "5a691bb6297a1c95518da7a6bef39c5d462ea0f66d75ea75b8be9db9081cfd1e",
        "402d66044efcc5fb353f8bd7eebb25bf2b1d9f9844917737df578da365da762a",
        "c9f7b25c052098d2031f7df16b99eb8b9474182116e74fb7b0ae4dc66c62e545",
        "d1c3fb2655374a895dba824e18a09c651f35913f15c996361bb67bb853894f14",
    }
    stage = "lab_stage=uboot-early-f8c04469" if early else "lab_stage=uboot-f8c04469"
    need = {"FAJITA_LAB_BEGIN", "FAJITA_LAB_END", stage,
            "model=OnePlus 6T", "kernel=7.4.0-rc4-fajita-lab", "storage=disabled"}
    if need - set(report):
        raise ValueError(f"missing report fields {need - set(report)}")
    if [line for line in report if line.startswith("lab_stage=")] != [stage]:
        raise ValueError("ambiguous stage markers")
    mapping = stage
    if not early:
        mapping, = [line for line in report if line.startswith("lab_map=")]
        base, rd, dt = (int(s, 16) for s in mapping[8:].split(","))
        if not base or base % (2 << 20) or (rd - base, dt - base) != (32 << 20, 48 << 20):
            raise ValueError("unexpected RAM placement")
        if digest == "1aafc9afe94b6dc38703c45f0e12ccfb588511405440d4db74c99a6286703314":
            if not 0xc0000000 <= base <= 0xcc000000:
                raise ValueError("outside the reviewed low-memory window")
    states = [line.split()[1] for line in events if re.match(r"^\d+\.\d+ ", line)]
    if not states or states[0] != "18d1:d00d" or states[-1] != "18d1:d00d" or "1d6b:0104" not in states:
        raise ValueError("incomplete USB cycle")
    if not (folder / "recovery").exists():
        raise ValueError("serial and slot recovery not verified")
    print(mapping, "verified Lab handoff and recovery")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
