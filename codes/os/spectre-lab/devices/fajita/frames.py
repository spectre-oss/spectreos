# SPDX-License-Identifier: GPL-3.0-only
"""Keep only complete frames. Each new USB connection gets a fresh decoder."""
import re

FRAME = re.compile(rb"(?m)^(FAJITA_LAB|KMSG)_BEGIN\n(?:(?!^(?:KMSG|FAJITA_LAB)_BEGIN\n)[\s\S])*?^\1_END\n")


def decode(buf):
    data = bytes(buf).replace(b"\r", b"")
    if len(data) > 10 * 1024 * 1024:
        raise ValueError("oversized serial input")
    frames = []
    end = 0
    for m in FRAME.finditer(data):
        frames.append((m[1], m[0]))
        end = m.end()
    return frames, bytearray(data[end:])


def coverage(data):
    numbers = [int(x) for x in re.findall(rb"(?m)^\d+,(\d+),\d+,", data)]
    if not numbers:
        raise ValueError("no kernel records")
    gaps = sum(b != a + 1 for a, b in zip(numbers, numbers[1:]))
    return numbers[0], numbers[-1], gaps
