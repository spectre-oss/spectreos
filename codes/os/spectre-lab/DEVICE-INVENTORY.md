# Device inventory template

Copy to `devices/<codename>/INVENTORY.md`. Follow the four stages in
`codes/os/spectre-lab/DEVICE-BRINGUP.md`. Replace the placeholders and add
rows for every component, capability and dependency. Use stable IDs to
connect tables. Record unknowns, conflicting sources and the next check.

## Device identity and scope

| Field | Value | Evidence |
|---|---|---|
| Model, codename, SKU and board revision | Unknown | |
| SoC, RAM and storage variants | Unknown | |
| OEM source, upstream commit and Lab revision | Unknown | |
| Lab config, DTB and image hashes | Unknown | |
| Permitted access, recovery procedure and known-good baseline | Unknown | |
| Tasktree project, root task and last review date | Unknown | |

## Components

| ID | Subsystem and function | Part and revision | Bus or DT node | Driver and Kconfig | Dependencies | Board vs Lab status | Evidence | Task ID |
|---|---|---|---|---|---|---|---|---|
| HW-01 | | | | | | Unknown | | |

## Firmware dependencies

| ID | Consumer ID | Loader and requested file | Original location and version | Authentication evidence | Device availability | Lab visibility | Load and runtime result | Source and task |
|---|---|---|---|---|---|---|---|---|
| FW-01 | HW-01 | | Unknown | Unknown | Unknown | Unknown | Untested | |

## Codec capabilities

Use one row per direction and mode. Mark each claim as documented,
advertised by the driver, hardware-tested, failed, blocked or unknown.

| Engine ID | Direction | Codec, profile and level | Bit depth and pixel format | Dimensions and FPS | API | Firmware ID | Status and evidence | Task ID |
|---|---|---|---|---|---|---|---|---|
| HW-01 | | | | | | FW-01 | Unknown | |

## Coverage review

Check each group in the shared guide. Give every missing detail a discovery
task and every absent or excluded feature a reason with evidence.

| Group or gap | Evidence | Remaining question | Task ID and next action |
|---|---|---|---|
| | | | |

## Ordered milestones

| Milestone | Task and prerequisites | Tested build and evidence | Status |
|---|---|---|---|
| U-Boot → test kernel → Lab initramfs → recovery | | | Unverified |
| Visible display and restoration | | | Unverified |
| USB log and payload export to host | | | Unverified |
| Remaining hardware functions | | | Unverified |
| Combined Lab kernel and all required modules | | | Unverified |
| Full SpectreOS boot and regression tests | | | Waiting for Lab |

## Kernel and module manifest

Use a row for each built-in driver or loadable module. Record versions and
hashes for the combined build. Link its test report before full integration.

| Inventory ID | Driver or module | Built-in or loadable | Kernel build and config | Dependencies | Binding and functional evidence | Task and status |
|---|---|---|---|---|---|---|
| HW-01 | | | | | | Untested |

## Lab report template

- Device variant, inventory IDs, Tasktree leaf and objective IDs
- Source revision, kernel config, DTB, image hash, baseline and one change
- Prerequisites, firmware visibility and blocked dependencies
- Test environment, input fixture, steps, timeout and recovery plan
- Expected observation, threshold and negative control for each objective
- Actual result, hardware execution evidence and private capture location
- Recovery result, regressions, limitations and next action
