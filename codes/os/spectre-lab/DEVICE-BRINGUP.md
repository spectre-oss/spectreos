# Bringing a phone into SpectreOS Lab

Use these four stages for every phone. SpectreOS Lab is the test environment
for U-Boot, the test kernel, drivers and modules. Boot the full SpectreOS
system only after the complete kernel and module set has passed in Lab.

For an existing project, run `~/tasktree PROJECT details` and review the
device handoff first. Reconcile existing results against the inventory
before adding tasks. Keep valid evidence and fill gaps instead of restarting
the project. The device handoff defines the permitted operations. For
[Fajita](devices/fajita/HANDOFF.md), use a RAM-only U-Boot handoff and focus on Linux kernel drivers.
Preserve existing firmware and partitions. No reverse engineering.

## 1. Collect and save the complete device inventory

Save findings as you go, including source links, revisions, dates, evidence
paths and unresolved questions. Keep the durable record with the device
profile so the next session can resume without reconstructing it from chat.
Keep raw logs and identifiers private.

Copy the [inventory template](DEVICE-INVENTORY.md) into
`devices/<codename>/INVENTORY.md`. Record the model, regional SKU, board
revision, SoC, memory and storage variants. Keep unknown values explicit.
A shared SoC name alone cannot identify a handset or panel revision.

1. Collect manufacturer specifications, public board documents, OEM and
   upstream kernel sources, device trees, bindings, kernel configurations,
   driver firmware requests and published firmware manifests. Pin revisions.
2. Follow the board includes and overrides through the compiled DTB. Compare
   production and Lab configurations. A component disabled for a RAM test
   may still be fitted. Record alternative parts and conflicting evidence.
3. Cross-check with existing captures and authorized read-only diagnostics.
   Record the evidence for each claim separately. A catalog lists possible
   features, a driver requests a name, and a successful hardware test proves
   a particular mode works. Preserve all three distinctions.
4. For every firmware dependency, identify its consumer, loader, requested
   filename, original source or location if known, and authentication path.
   Track evidence for availability on this device, visibility in Lab, load
   result and runtime compatibility separately. Record unknowns and the next
   check. Inventory work does not authorize mounting, extracting, replacing,
   signing or redistributing firmware.

Cover at least the following groups. Expand each into parts and functions
specific to the device. Record the evidence for any exclusion.

| Group | Functions and components to investigate |
|---|---|
| Platform | CPU clusters, memory, interconnects, clocks, regulators, reset, interrupts, IOMMU, boot and recovery |
| Storage and wired I/O | UFS/eMMC, PHYs, removable media, USB roles, Type-C, charging negotiation, debug transport |
| Graphics and display | GPU, display controller, panel variant, bridges, backlight, modes and refresh rates |
| Input and sensors | Touch controller, keys, sliders, Hall, fingerprint, haptics, sensor hub and each physical sensor |
| Imaging | Each camera, lenses, autofocus, stabilization, flash, CSI, ISP and image processing |
| Multimedia | Video and image engines, audio codecs, DSPs, microphones, speakers, amplifiers and routing |
| Connectivity | Modem, SIM, cellular data and voice, Wi-Fi, Bluetooth, GNSS and NFC |
| Power | PMICs, charger, fuel gauge, thermal sensors, cooling, idle states, suspend and wake sources |

For **each encoder and decoder**, record the engine, direction, codec,
profiles, levels, bit depth, pixel formats, resolutions, frame rates,
driver API and firmware dependencies. Keep encode and decode separate.
Check accelerated and software paths separately. Include audio, still-image
and video codecs. A playback test says nothing about encoding.

**Before planning**, account for each group, list unresolved identities
and firmware gaps, and link sources. Turn unknowns into discovery tasks.
Keep the inventory current as physical evidence arrives.

## 2. Turn the inventory into a task tree

Create one top-level task under the device root for each major subsystem.
Map every inventory row to its task ID. Reuse an existing task when it
already covers the work. Split recursively by controller, function, mode
and failure case until each leaf describes one action with one observable
result. Add a separate integration test where components interact.

Use child tasks for independently testable work. Use Tasktree objectives
for the conditions that together establish a leaf's result. Each objective
needs a stimulus, expected observation, pass criterion and evidence path.
Declare shared prerequisites once and link them with `blockers`. Keep
external dependencies explicitly blocked and say what would unblock them.

### Maintain the project briefing

Use `~/tasktree PROJECT details` at session start and `~/tasktree PROJECT resume`
for a shorter check-in. Keep each kind of information in one place.

* **Project description** — summarize the goal, verified baseline, current
  blocker and next action. Refresh with `description --stdin` when these change.
* **Named guides** — keep repeatable procedures and stable boundaries here.
  Use `guide add "Name" --file PATH` for a new guide. Imported text is a
  snapshot. Refresh it with `guide "Name" update --stdin` when procedures change.
* **Project notes** — use `note --stdin` for dated decisions, reasons and
  cross-subsystem findings. Preserve earlier notes as history.
* **Task descriptions and objectives** — define the deliverable and its
  acceptance checks. Use task notes for individual runs, failed checks,
  evidence paths and the next action. Keep the next task selected.

Plan snapshots can include guide text, notes and paths. Keep private captures,
identifiers and archive contents outside the plan. Link a local index instead.

### Required order for the task tree

Plan all major branches from the saved inventory before driver bring-up.
Give each milestone below its own acceptance objectives. Make the next
milestone depend on the verified result of the preceding one. Track the
minimal prerequisites for boot, display and USB under their first consumer.
Link shared prerequisites instead of duplicating them.

| Order | Branch | Required evidence before moving on |
|---|---|---|
| 1 | U-Boot and boot | Identify the board and recovery path. Demonstrate U-Boot starting the intended test kernel with its DTB and Lab initramfs. Record the kernel build ID, Lab startup and repeatable recovery. |
| 2 | Display | Use that kernel to show distinguishable test frames. Confirm visible panel output, mode and restoration. |
| 3 | USB data export | Export kernel logs and a known test payload from Lab to the host. Check the payload size and digest, verify log continuity and test recovery after reconnect. Record any gaps. |
| 4 | Remaining subsystems | Work through the inventory one leaf at a time in dependency order. Verify each driver, every selected kernel module and their interactions on the device. |
| 5 | Full SpectreOS integration | Depend on all required Lab branches and the combined kernel and module test. Follow stage 4 below. |

U-Boot is a boot stage before Linux. Test its handoff as part of the same
Lab boot chain. A direct Fastboot-to-Linux result cannot close the U-Boot
objective. If that path is unavailable, record the blocker. Preserve the
installed bootloader and the known recovery path. Before USB works, use
available early evidence such as a console or an observed recovery cycle.
Leave any unobserved objective open and capture the logs once USB works.

### Example tree for a video engine

This illustrates a plan. The codec and mode below are candidates to check
against the inventory. No support or test result is implied.

```text
Multimedia
  Video engine
    Identify driver, clocks, power domains and original firmware
    Verify driver binding and enumerate hardware formats
    Encode
      H.264
        Verify the advertised profile and input format
        Encode a known 1280×720 sequence
        Repeat after suspend and resume
      Other codecs discovered during enumeration
    Decode
      H.264
        Decode a known reference stream and compare frames
    Verify recovery after an unsupported format request
```

For the encoding leaf, specify a 30-frame numbered fixture and an advertised
pixel format. Require evidence that the hardware encoder processed the job
with software encoding disabled. Drain the output, independently decode it,
and verify 30 ordered frame markers, dimensions and codec. Record errors,
timeouts and kernel faults. Use a predeclared tolerance for lossy comparisons.
A missing firmware dependency blocks the job. A software encoder result
cannot satisfy the hardware objective.

### Tasktree command pattern

Substitute the device project and IDs returned by Tasktree. These are
examples for a new branch. Check the existing tree for duplicates first.

```sh
~/tasktree PROJECT details
~/tasktree PROJECT ROOT_ID list
~/tasktree PROJECT ROOT_ID new-task -title "Validate multimedia drivers"
~/tasktree PROJECT MEDIA_ID new-task -title "Validate the video engine"
~/tasktree PROJECT ENGINE_ID new-task -title "Verify hardware encoding"
~/tasktree PROJECT ENCODE_ID new-task -title "Encode the H.264 reference sequence"
~/tasktree PROJECT LEAF_ID blockers BIND_ID FORMAT_ID
~/tasktree PROJECT LEAF_ID objective add "Trace the hardware encoder job with software encoding disabled"
~/tasktree PROJECT LEAF_ID objective add "Decode output independently and verify all 30 ordered frame markers"
~/tasktree PROJECT LEAF_ID objective list
```

The `blockers` command replaces the dependency list. Include all existing
prerequisites. Objective IDs are local to the task. Changing an objective
does not change its parent task state.

## 3. Validate the boot chain, kernel and modules in SpectreOS Lab

Use the ordered branches above. Build changes into the device's Lab test
kernel or matching loadable modules and test them in Lab. Host tests and
emulation can catch defects before a boot. Each hardware objective still
needs physical evidence. Keep the full SpectreOS system out of this stage.

### Per-leaf test cycle

1. Run `~/tasktree PROJECT next`, check scope and dependencies, select
   the leaf with `switch`, and mark it and the objective in progress.
2. Write the test plan before changing code. Identify the last working
   image, the single change, expected result, failure conditions, timeout,
   controls and recovery method. Keep a reproducible source patch.
3. Build offline. Check kernel configuration, DTB, image contents and
   hashes. Exercise the verifier with a failing input. Keep host results
   and emulation distinct from physical results.
4. Use the device's documented supervised RAM boot and recovery procedure.
   Verify the target and image. Capture logs, apply the stimulus, compare
   against the criteria and confirm recovery on the same device. Keep
   identifiers and raw logs private. If recovery fails, stop further boots
   until the device is recovered.
5. Update the inventory, objectives and Tasktree notes immediately. Attach
   the report and link sources. On failure, record the first unexpected
   result, open a focused child if needed and rerun the same test after the
   fix. Move to another ready leaf when an external dependency blocks work.
6. Close a leaf only after its objectives pass. Close a parent only after
   all required children and integration tests pass. Reopen regressions.
   At handoff, select the next ready task and record the first next action.

```sh
~/tasktree PROJECT switch LEAF_ID
~/tasktree PROJECT LEAF_ID state in_progress
~/tasktree PROJECT LEAF_ID objective OBJECTIVE_ID in_progress
# Run the planned test and save evidence before recording a pass.
~/tasktree PROJECT LEAF_ID attach REPORT_PATH
~/tasktree PROJECT LEAF_ID related SOURCE_PATH
~/tasktree PROJECT LEAF_ID note --stdin < HANDOFF_NOTE_PATH
~/tasktree PROJECT LEAF_ID objective OBJECTIVE_ID done
# Only after checking all objectives and recovery
~/tasktree PROJECT LEAF_ID state done
```

### Combined kernel and module test

Reconcile every inventory row with its task and evidence. List the complete
device kernel configuration, built-in drivers and loadable modules with
versions, dependencies and test results. For built-ins, verify binding and
function. For modules, check the exact kernel build match, dependency order,
load, binding and function. Exercise unload and reload only where supported.
Document a reason for each non-applicable item. Keep failures and untested
required items open.

Boot the combined set in Lab. Repeat the boot, visible display, USB export,
subsystem and recovery checks on the same build. Save the known-good image,
kernel, DTB, config, module manifest, hashes and test report. Individual
passes from different images cannot establish combined readiness.

## 4. Bring up the full SpectreOS system last

Start only after the kernel and all required modules have passed together
in Lab. Use the verified build and matching modules for the first full
SpectreOS boot. Check userspace startup, driver binding, display, USB data
export, the inventory's functional tests and recovery. Compare the results
with the Lab baseline. Return kernel or module regressions to Lab, retest
there and repeat integration. Record the final build and evidence in Tasktree.
This stage does not grant permission to flash or alter partitions.
