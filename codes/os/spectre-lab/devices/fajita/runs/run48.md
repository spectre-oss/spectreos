# Fajita USB data export after early U-Boot · #48

13 December 2026. Before the trials, the host rechecked the original
Fastboot serial and confirmed unlocked SDM845, successful bootable B.
This closes the delayed recovery check for [#47](run47.md). The disconnects
during that earlier display test remain part of the record.

## Offline build and checks

Run these commands in the device directory with the [#78](run61.md)
prerequisites. These checks run offline.

```sh
bash uboot-image.sh --usb
bash uboot-image.sh --usb-reconnect
python3 -B test_frames.py
python3 -B test_usb.py
python3 -B test_export.py
```

| Mode | Build | boot.img SHA-256 |
|---|---|---|
| Sustained | build.dzg2wGV5 | 5a691bb6297a1c95518da7a6bef39c5d462ea0f66d75ea75b8be9db9081cfd1e |
| First reconnect, failed | build.4lV5YQuD | 402d66044efcc5fb353f8bd7eebb25bf2b1d9f9844917737df578da365da762a |
| Revised reconnect | build.hXZtNDU0 | c063b54e9479bab3caa554b1a0b607ea19745819b6e42f286371d41b2feacebb |

All three passed the initramfs round trip, storage guards and EL1 QEMU tests at
both supported load offsets. All use the same storage-disabled Linux Image and Lab DT. The first two share an initramfs (SHA-256 c9d022e1eaa2913cbafc8abe52edc2f8ba0e9232460ea6d974630f2d7c7a7ea6).
The revised reconnect initramfs SHA-256 is 124203d2ccaee29ffe39da75fe7da712c83467d386fd700a56e0f1471e8c05dc.
Only the reconnect profiles request lab_reconnect=1. Each exercises [#16](run16.md)
once after five configured samples with a two-second deliberate disconnect.

The [device exporter](usb-export.sh) sends a fixed 4,097-byte ASCII fixture
and a cumulative kernel snapshot over full-speed ACM on each iteration.
The fixture is 2,048 SHAKE-256 output bytes for the ASCII seed
`Fajita Lab USB v1`, lowercase hex plus LF. Its SHA-256 is
27cc9f75fa559564701e83c60e3ee6ac766f3e64ff87592f30b663c291ef3164.
The phone measures file lengths and hashes the two RAM files before sending.
The host retains complete frame pairs per connection and discards partial
frames on disconnect. The [verifier](verify_export.py) independently generates
the fixture, compares every size and digest, and checks cumulative kernel
sequence, startup marker, USB speed, link count and Fastboot recovery.
Use `python3 -B verify_export.py RUN_DIRECTORY` with `--reconnect` only
for the controlled trial. Captures remain private under the Lab build tree.

## Physical evidence

| Private run | Start UTC | ACM links | Complete pairs | Final kernel record | Fastboot B, seconds |
|---|---|---|---|---|---|
| uboot.1CxtOLhU | 16:10:20 | 1 | 39 | 492 | 57.31 |
| uboot.eaPVWEVa | 16:11:28 | 1 | 39 | 492 | 56.99 |
| uboot.56nE1XMj | 16:12:42 | 2 | 35 plus one invalid snapshot | 493 | 57.01 |
| uboot.kXAWInX4 | 16:14:34 | 2 | 34 | 490 | 57.18 |

All trials returned automatically to the original Fastboot serial on
successful bootable B. The two sustained runs each exceeded the 32-pair
target over one 12 Mbps connection. The first reconnect failed. Snapshot
5 lacked a paired manifest and diverged from the cumulative log at byte
offset 4073. Keep that capture as a negative control.

The revised reconnect fixture pauses the exporter before soft disconnect,
waits one second for an outstanding write, and resumes after the new
connection is configured and the host has had time to reopen ACM. Port
monitoring recorded detach at 23.787 s and configuration at 26.123 s,
a 2.336 s interval including the two-second deliberate pause. Four complete
pairs arrived before and 30 after. All 34 verified under the same checks.
Each cumulative snapshot started at record zero and extended the previous
log without gaps. The last log contained 43,613 bytes with SHA-256
b3cc944e4643e1f490e7d5fdc69dd7a459414d8266a5860c8cd4d98d86ffd21d.

This verifies full-speed export and recovery across a planned rebind.
Unexpected cable loss, 480 Mbps stability and suspend continuity remain
separate questions in [#12](run12.md) and [#15](run15.md).
