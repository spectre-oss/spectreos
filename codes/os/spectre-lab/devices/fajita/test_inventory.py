"""Offline cross-checks against the cached inputs listed in INVENTORY.md."""
import re
import unittest
import xml.etree.ElementTree as ET

import inventory as inv


class InventoryTest(unittest.TestCase):
    def test_tables_are_current(self):
        for name, build in (("BOARD.md", inv.board), ("CODECS.md", inv.media)):
            self.assertEqual((inv.HERE / name).read_text(), build().rstrip() + "\n")

    def test_lab_overrides(self):
        board = inv.nodes("inventory/board.dtb")
        lab = inv.nodes("fajita.dtb")
        self.assertEqual(len(board), 283)
        changed = [p for p in board if board[p][1] != lab[p][1]]
        self.assertEqual(len(changed), 32)
        for p in changed:
            self.assertEqual(board[p][1], "okay")
            self.assertIn(lab[p][1], ("disabled", "parent off"))
        self.assertEqual(lab["/soc@0/ufshc@1d84000"][1], "disabled")
        self.assertEqual(lab["/soc@0/video-codec@aa00000"][1], "disabled")

    def test_mode_counts(self):
        doc = inv.media()
        for tag, count in (("MediaCodec", 61), ("EncoderProfile", 153)):
            total = sum(len(ET.parse(p).findall(".//" + tag))
                        for p in inv.CACHE.glob("*.xml"))
            self.assertEqual(total, count)
            self.assertEqual(doc.count(" | " + tag + " | "), total)
        self.assertEqual(doc.count("| DEC |"), 5)
        self.assertEqual(doc.count("| ENC |"), 3)

    def test_dependencies_and_links(self):
        doc = (inv.HERE / "INVENTORY.md").read_text()
        for _, _, names in inv.nodes("fajita.dtb").values():
            for name in names.split(", "):
                if name:
                    self.assertIn(name.rsplit("/", 1)[-1], doc)
        for link in re.findall(r"\]\(([^)]+)\)", doc):
            if not link.startswith("https://"):
                self.assertTrue((inv.HERE / link).is_file(), link)


if __name__ == "__main__":
    unittest.main()
