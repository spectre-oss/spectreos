# Fajita power trials

Both temporary images use the storage-disabled Lab kernel and 12 Mbps ACM.
Use `make power-image` for display only. Use `make sleep-image` only with
supervised recovery. The 35-second recovery timer pauses in suspend.
The sleep variant arms a four-second CLOCK_BOOTTIME_ALARM before requesting
freeze. A failed wake may require Power or manual recovery. The elapsed
suspend estimate subtracts CLOCK_MONOTONIC from CLOCK_BOOTTIME before and
after freeze. This tests suspend-to-idle only.

## Display and thermal sample

Private power.ZXlbDFUM used image
`c3ca1ccffc28eda4b3c59883b1e2ec8d0775a17681e1bdad81d03b62ae08cd8e`.
The operator confirmed A, darkness and B. KMS reported disabled and restored
FB86. CPU0, GPU top, GPU bottom and memory ranged from 32100 to 33800 m°C.
Two intermediate diagnostic messages were missing. Later builds combine
sensor readings per phase and have a different hash. One USB connection,
32 snapshots through record 510, same Fastboot slot B at 44.72 seconds.

## Suspend-to-idle

Private sleep.0GdTN21s used image
`774ae58c98d806cd68f5d3b5da4932d8b86a42bdbe55d9ef0f45d7d4a8b1a41c`.
The kernel logged s2idle entry and exit. Freeze returned 6, elapsed suspend
4415 ms, alarm fired, frame B read back and FB86 restored. CPU0 and both
GPU sensors read 32800 before and 32100 m°C after. Memory read 32300 both
times. Fastboot returned on the same device and slot B at 48.89 seconds.

USB detached at 12.79 seconds and configured again at 17.65 seconds.
DWC3 reported port-1 HS-PHY not in L2. Ordinary continuity verification
failed as designed. Run `python3 -B verify_link.py --suspend RUN_DIRECTORY`
for the two-link test. It passed all 32 snapshots through record 517
and rejected the earlier unrelated two-link input failure. USB power
state and uninterrupted operation remain open under task 12.

The Lab source drivers/usb/dwc3/dwc3-qcom-legacy.c reads the port power
event register during suspend. It logs the L2 error when the entry bit is
absent, then proceeds to disable clocks and interconnect. The message alone
does not identify the cause of the disconnect. The USB2 gadget LPM quirk
does not establish the PHY entered L2.
