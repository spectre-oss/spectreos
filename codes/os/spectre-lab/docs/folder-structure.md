# SpectreOS Lab Folder Structure

To keep device directories clean and prevent flat lists of `run*.md` reports from cluttering build scripts, SpectreOS Lab uses the following layout:

```text
codes/os/spectre-lab/
├── README.md                  # Lab entry point
├── DEVICE-BRINGUP.md          # Four-stage phone bring-up workflow
├── DEVICE-INVENTORY.md        # Hardware & firmware inventory template
├── common/                    # Reusable PID 1, DRM inventory, serial helpers
├── docs/                      # Central Lab docs (symlinked at docs/spectre-lab)
│   ├── README.md              # Documentation index
│   ├── folder-structure.md    # This document
│   ├── poco-f1-kernel.md      # How we get, build, and RAM-boot the Poco F1 kernel
│   └── runs/                  # Symlinks to each device's runs/ directory
│       ├── README.md
│       ├── beryllium -> ../../devices/beryllium/runs
│       ├── fajita    -> ../../devices/fajita/runs
│       └── sunfish   -> ../../devices/sunfish/runs
└── devices/
    └── <codename>/            # e.g. beryllium, fajita, sunfish
        ├── README.md          # Build & recovery commands
        ├── HANDOFF.md         # Current session status and boundaries
        ├── INVENTORY.md       # Hardware, firmware, codec, and milestone tables
        ├── Makefile           # Offline build & check targets
        ├── kernel/            # lab.dts, lab_defconfig, kernel.sh, config/DTB checks
        ├── uboot/             # uboot.sh, FIT packer (pack-uboot.py)
        ├── init/              # lab-init.c, initramfs.sh, image.sh
        ├── tests/             # Supervised RAM launchers, host verifiers, unit tests
        └── runs/              # All run<task-id>.md test reports + runs/README.md index
```

## Rules

1. **Never put `run*.md` reports in the device root** — always save them under `devices/<codename>/runs/run<id>.md` and add a row to `devices/<codename>/runs/README.md`.
2. **Generated build artifacts and private captures stay out of `codes/`** — they live under `dist/os/spectre-lab/<codename>/` (and `private/` for serial numbers and raw logs).
3. **Top-level `docs/spectre-lab`** is a symlink to `codes/os/spectre-lab/docs`, matching `docs/spectre-nix`, `docs/libbhoo`, and `docs/wisp`.
