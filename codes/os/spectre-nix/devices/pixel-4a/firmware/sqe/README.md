# Sunfish Adreno SQE replacement work

`boot-probe.asm` is an original MIT-licensed QRisc execution probe. It counts
three iterations, changes an accumulator, and waits. It contains no vendor
firmware bytes and makes no GPU register writes. The source matches the probe
previously exercised with Mesa's QRisc emulator in the local Sunfish research
tree; that earlier result is host evidence, not a physical Pixel result.

This file is not a replacement for `a630_sqe.fw`. The real SQE startup needs
engine initialization, packet dispatch, cache maintenance, interrupt delivery,
and integration with GMU and ZAP. Keep it outside the normal firmware search
path until a complete implementation and physical validation exist.

`ib-control-probe.asm` is a separate source-only host probe. It checks a
bounded three-word `CP_INDIRECT_BUFFER` packet and writes IB1 or IB2 base and
size control registers according to the low two bits of `IB_LEVEL`, then waits
for more packets. Low-bit values 0 and 1 select IB1 and IB2 in this lab;
values 2 and 3 are rejected. The test verifies all three words in both
banks, including absence of writes to the unselected bank. This follows
the public A6xx QRisc offset-selection example, but its physical level
encoding remains unverified. The Mesa harness passed sixteen valid
and invalid packet fixtures, including unsigned-size wraparound and
full-buffer aperture checks.
In a separate test the parent NOP is queued before the IB packet completes.
A small host model saves that parent packet, fetches a NOP from the bounded
synthetic target, queues it, and restores the parent after the nested NOP.
The probe dispatches both in order. The host model also rejects an
out-of-aperture end address and a wrong high-address word without removing
the queued parent. Mesa does not fetch the target buffer from those control
writes, so this is not hardware nested execution or Pixel GPU
evidence. The normal
mainline dispatcher still rejects `CP_INDIRECT_BUFFER`.
The host model also feeds an IB1 buffer containing an IB2 packet and an
IB1 NOP while a ring NOP is pending. With the host supplying the IB level
and fetch/return transitions, the QRisc probe dispatches IB2 NOP, the
remaining IB1 NOP, then ring NOP in order. Invalid IB2 end and high
addresses leave the IB1 tail queued. This validates lab ordering only.

`packet-probe.asm` is a separate original MIT-licensed QRisc packet dispatcher
from the local research tree. It handles a bounded `CP_NOP`, a scratch-only
`CP_MEM_WRITE`, the eight-word `CP_ME_INIT` fixture, and a completion fence
fixture. Its fixed `0x5000–0x500f` scratch aperture belongs only to the Mesa
emulator; it must never be treated as a Pixel GPU address. It rejects malformed
lengths, addresses and unsupported operations before a memory write. It is not
a usable phone SQE firmware.

All six `.fw` files are assembled directly from the adjacent original `.asm`
sources. Their SHA-256 values are:

| Image | SHA-256 |
| --- | --- |
| `boot-probe.fw` | `d8cfd62ffa7bd66c59a015f47eb3d788c7fba496388389b454c97bb8379a83c3` |
| `packet-probe.fw` | `add8cd0a7169c161ff87407c640278866288058f4d4d8f5080f0badc71bebf02` |
| `kgsl-packet-probe.fw` | `e0c443b0accefab8c671c9588916af3d09f814122429bcd497598ca607f10452` |
| `kgsl-lock-probe.fw` | `e8c5f606802298e5e18dee068148b78d91687150023843830fe4762b21815a53` |
| `kgsl-reglist-probe.fw` | `e81eb314758d68bd3a7c64ee88ba85eb50d5b9460ef9a129462a8efa17f42dcd` |
| `mainline-packet-probe.fw` | `0b56849e045a938121f6c064306d8749a99c96fa93e3edafd125a0d33e3c0816` |

Run `python verify-probes.py /path/to/mesa/build/src/freedreno/qrisc/qrisc-asm`
to rebuild and compare all images. The Mesa QRisc emulator harness in the
local research tree passed the boot probe (`ticks=3`, accumulator `0x37d9`,
parked) and packet success/rejection cases on 2026-12-05. Those are host
results. The physical Pixel has executed the arithmetic boot probe, as detailed
below; the packet probes remain host-only.

`kgsl-packet-probe.asm` is a separate bounded dispatcher for the Android KGSL
driver's observed 11-word `CP_ME_INIT` shape, one- or two-word `CP_NOP`, and
the two-word `CP_WHERE_AM_I` packet. It rejects malformed or duplicate init
packets and unsupported lengths. For `CP_WHERE_AM_I` it reads the A6xx
`RB_RPTR` control register at `0x001`, then writes that value once to the
packet's 64-bit shadow IOVA through the documented `NRT_ADDR` and `NRT_DATA`
pipe registers. The host test `test-kgsl-packet-probe.py` passed valid
init plus NOP, bad init, duplicate init, unsupported NOP length, valid
`CP_WHERE_AM_I`, and one- and three-word rejection in the Mesa QRisc emulator
on 2026-12-06. It also checked a six-word read of the KGSL register-list
header and first pair from a synthetic GPU buffer, and rejection when the
lock's first flag is set. It now checks the header's 16-bit list length
and offset against KGSL's one-page allocation: length must be nonzero,
even, and at most 1020 dwords; offset must be even and at most length.
Eight valid and malformed header fixtures passed in Mesa's emulator on
2026-12-06. These checks do not acquire the spinlock or apply the list.
The host test also verifies that each rejected header reached the header
read and that no register pair was consumed after rejection.
The test checked the exact 64-bit shadow write
address, written value, single-write count, and absence of writes on rejected
cases. GPU registers were unchanged. This does not show that the Pixel can
boot graphics with this dispatcher; it has not been loaded on the phone.

`mainline-packet-probe.asm` is a separate original dispatcher for the
eight-word `CP_ME_INIT` emitted by the current public DRM/MSM
`a6xx_cp_init()` driver. It checks every fixed init word, accepts bounded
one- and two-word NOP packets, and performs the same two-word
`CP_WHERE_AM_I` shadow write as the KGSL lab image. The shared emulator
harness passed valid init, every mutated init word, duplicate init, and a
shadow write to a synthetic 64-bit GPU address on 2026-12-06. This image
now also handles the 3-word and 5-word `CP_MEM_WRITE` forms emitted by
the public DRM/MSM preemption and performance-counter paths. Mesa's
emulator verified one or three consecutive dword writes at a synthetic
64-bit address and rejected a four-word packet and a pre-init write
without any GPU memory write. This only tests bounded packet decoding
and memory writes in the host emulator; destination ownership and
hardware behavior have not been validated on the Pixel. The driver also
emits many other packets, including secure-mode and event commands.
It now additionally handles the exact three-word `CP_REG_TO_MEM` form
currently emitted by `get_stats_counter()` for `RBBM_PERFCTR_CP(0)` and
`CP_ALWAYS_ON_CONTEXT`. The host emulator checked both register sources,
two consecutive destination dwords, and rejection of an unsupported
control word, other register, or pre-init packet. The public PM4 format
sets `CNT=2` and a `64B` flag; this lab treats the driver's expected
result as two 32-bit values. The physical flag semantics and counter
atomicity remain unverified, so this is not a production implementation.
The A618 submission path uses a one-word type-4 write to
`CP_SCRATCH(2)` for its fence sequence number. The lab dispatcher now
accepts only that exact packet after init. Mesa's emulator verified the
scratch write and rejection of another register, a two-word write, and
pre-init use; rejected cases made no GPU register write. The later
`CP_EVENT_WRITE` cache-flush fence and interrupt remain unimplemented.
The mainline lab dispatcher also accepts the exact six-word
`CP_WAIT_REG_MEM` form used by the A6xx performance-counter SRAM init
path: equality test on bit 0 of register `0x50f`, reference `1`, zero
delay. It validates every word before polling and stops after 64 reads.
It now accepts the preceding one-word type-4 write to SRAM-init command
register `0x50e` only with value `1`; malformed register, length, value,
and pre-init cases make no GPU register write. A combined emulator test
issues that command, starts the wait with status clear, then sets status
after two unsuccessful polls and observes completion.
The host harness now accepts source-built images up to 2,048 dwords and
checks for a trailing byte to reject larger inputs; the current mainline
lab image is 1,004 bytes. This changes only the host test capacity.
The runner now caps the emulator transcript at 1 MiB and reports the
last 8 KiB on failure. This prevents a broken probe from filling the
host disk through the emulator's interactive empty-FIFO prompt.
Mesa's QRisc emulator passed ready, delayed-ready, timeout, pre-init,
and six malformed-word cases. Timeout and malformed cases reject without
a GPU memory or register write. This covers the bounded packet behavior
in a synthetic register model; the physical SRAM status signal and
hardware timing remain unverified.
The host harness now checks both the one-word cache-invalidation event and
the four-word cache-flush/fence event. Mesa's QRisc emulator confirms that
the dispatcher rejects both after valid initialization, leaving GPU memory
and registers untouched. This prevents a false completion signal; it does
not implement cache maintenance, a fence write, or an interrupt.
The source-backed [A618 packet map](MAINLINE-A618-PACKET-MAP.txt) lists the
startup, context-change and submission packets this driver can emit, the
bounded host coverage, and the behavior still requiring physical validation.
This image
does not implement the broader command stream, GMU or ZAP firmware, or
production graphics. It has not been loaded on the phone.
The current A630 kernel version gate would reject these independent lab
images before execution; see [LOADER-GATES.txt](LOADER-GATES.txt). Passing
that gate requires an explicit independent-image path and a security review,
not a claimed vendor version number.

The accepted init ordinals were checked against `_set_ordinals()` and
`a6xx_send_cp_init()` in the local GPL KGSL source. The host test also flips
each fixed ordinal individually and verifies rejection. The register-list GPU
address occupies ordinals 7 and 8 and intentionally remains dynamic. This
dispatcher reads the 16-byte `cpu_gpu_lock` header and the first register
pair from that address, and validates the bounded list length and offset,
but does not acquire the spinlock or apply any register from it. Completing
that path is a major
remaining requirement for real graphics.
The public KGSL `a6xx_patch_pwrup_reglist()` initializes the 16-byte
`cpu_gpu_lock` header, writes static register pairs, and may append A615
or performance-counter pairs. `a6xx_perfcounter_update()` can later edit
pairs and increase `list_length` while using the header's two flags and
`turn` field as a Peterson lock. The current SQE probe reads a single
snapshot when all three lock words are zero; it cannot safely process a
changing list. A production dispatcher must acquire that lock, re-read
and bound the header while holding it, process the register pairs, and
release it. This conclusion comes from the GPL KGSL source, not a live
Pixel trace.

`reglist-lock-model.c` is a host-only C11 reference for that two-party
protocol. It uses KMD `turn=0`, SQE `turn=1`, sequentially consistent
atomic flags, a 4096-byte list page, and a bounded acquisition failure
that clears the caller's flag. Compiled with `cc -std=c11 -O2 -Wall
-Wextra -Werror -pthread` and run on 2026-12-06, it completed 10,000
writer rounds with consistent concurrent snapshots (5,579 in one run),
rejected malformed length/offset cases, and cleared the SQE flag after
a forced timeout. Snapshot count varies with scheduling. This is a
concurrency model, not executable QRisc firmware or proof that the Pixel's
GPU memory path has the needed coherence and ordering.

`kgsl-lock-probe.asm` is a separate host-only QRisc lab image that now
implements the complementary SQE side of the lock. After the fixed
11-word KGSL init it sets `flag_ucode=1`, sets `turn=1`, rereads the
header while KMD contends, and waits for `flag_kmd` to clear or `turn`
to change. It stops after 64 unsuccessful reads, clears its flag on
timeout and malformed headers, validates the one-page length/offset
bound under the lock, reads the first register pair, and releases its
flag. It does not write GPU registers or process the full list. The probe
now shares bounded `CP_NOP` and `CP_WHERE_AM_I` handlers with the KGSL
packet probe. Its init-complete state permits WHERE_AM_I only after
successful locked initialization and rejects a duplicate init. Mesa's
emulator passed seven cases on 2026-12-06: free lock, invalid header,
persistent contention with timeout, invalid init, and peer release with
a changed header that the SQE rereads, plus locked init followed by NOP
and WHERE_AM_I, and pre-init WHERE_AM_I rejection. The image is
independent MIT code. Emulator memory ordering is not proof
of CPU/GPU coherence on the Pixel, and this lab image has not run on the
phone.

`kgsl-reglist-probe.asm` is a further host-only variant. Under the same
bounded lock it streams `list_length / 2` register pairs from the KGSL
page and writes each offset/value through QRisc `REG_WRITE_ADDR` and
`REG_WRITE`. The list cannot exceed 510 pairs in the one-page allocation.
Mesa's emulator passed two-pair fixtures with ordinary and high-bit
KGSL-style offsets, rejected an invalid header without a GPU register
write, and applied 510 distinct pairs at the page boundary on
2026-12-06. It releases the lock after the loop. This demonstrates the
bounded loop in the emulator; it does not establish that applying the
entire list at `CP_ME_INIT` matches the Pixel's required IFPC/preemption
semantics, that hardware accepts these writes, or that CPU/GPU memory
ordering is correct. Keep this image out of a phone boot until those
semantics and the remaining packet stream have been validated.
`sunfish-sqe-packet-program.h` holds the assembled instruction words for a
future bounded kernel diagnostic; `verify-probes.py` checks it byte for byte
against the QRisc source.

The normal KGSL `a6xx_send_cp_init()` helper also queues `CP_WHERE_AM_I` to
update the ring read pointer. The independent dispatcher now performs the
shadow write in the emulator. The emulator models `RB_RPTR` as a supplied
value; it does not establish that the physical Pixel exposes a live read
pointer at this moment, or that its units match the kernel's expectation.
The packet supplies the destination address, so an on-device test must first
use a disposable GPU buffer allocated by the driver, capture the register and
shadow value, and explicitly reset CP/ring state before stock startup. That
procedure is not implemented or validated. Normal graphics also require the
full register list in `CP_ME_INIT`, further packets, interrupts, cache handling,
and the other GPU firmware components. Loading the current dispatcher in the
normal path would leave startup incomplete.

The GPL KGSL loader copies SQE firmware after a four-byte container header
into GPU-readable memory, sets `A6XX_CP_SQE_INSTR_BASE`, then clears the SQE
halt bit. Public crash decoding maps indexed `CP_SQE_STAT` entries to PC and
the internal registers. Do not boot `packet-probe.fw` on the phone: its scratch
aperture is emulator-only.

## Independent SQE execution on the physical Pixel, 2026-12-05

The opt-in GPL KGSL [diagnostic patch](android-sqe-register-probe.patch)
temporarily replaces 44 bytes in the already mapped SQE instruction buffer
with the original `boot-probe.asm` program, starts the SQE, reads indexed
registers, halts it, and restores the saved bytes before normal startup. A
60-second kernel reboot timer bounds the temporary boot, and the test image
is delivered with `fastboot boot` only. The verifier checks that the program
words embedded in the patch match the reproducibly assembled `.fw` file.

The first enabled test allocated a new GPU buffer and observed a CP page fault
at address zero and zero SQE register values. That test did **not** establish
execution. Reusing the stock SQE buffer removed the fault. The final RAM image
has SHA-256
`0f8e0fc9df1120a672d394cf68cb4d1d9a58f3e21c713cbbbc09778b39e730cb`;
AVB verification passed before Fastboot accepted it. The filtered
[device log](physical-boot-probe.log) reports GPU IOVA `0xfc557000`, result
`1`, PC `0x9`, `$04=0x37d9`, `$05=3`, and `$06=0`. Those are the emulator's
expected arithmetic results. Android subsequently reached
`sys.boot_completed=1` with the boot animation stopped on the temporary boot.
The watchdog then rebooted to installed Android on slot B, where boot again
completed and the stock ADB shell had no `su` command. No SIM or subscriber
data was collected.

This verifies execution of original QRisc instructions on the Pixel's SQE and
the tested restore path in this one boot. Normal graphics still used the
original SQE firmware after restoration. The probe does not implement GPU
packet dispatch, cache maintenance, interrupts, ZAP, or a full SQE replacement.
