# SpectreOS Lab Documentation

SpectreOS Lab ([codes/os/spectre-lab/](../)) is the supervised, RAM-only bring-up and driver validation environment for libre/mainline Linux kernels on target phones before full SpectreOS (`codes/os/spectre-nix/`) integration.

Top-level [docs/spectre-lab](../../../../docs/spectre-lab) symlinks directly here.

## Documentation Index

- **[How We Get and Build the Poco F1 (`beryllium`) Kernel](poco-f1-kernel.md)** — End-to-end walkthrough of where the mainline Linux `v7.4-rc4` kernel comes from (`torvalds/linux` → `spectre-oss/spectre-kernel` at `codes/kernel`), how `devices/beryllium/` pins, configures, compiles, verifies, and RAM-boots it safely without touching phone partitions.
- **[AI Guide: Optimizing SpectreOS Linux Kernels](ai-kernel-optimization-guide.md)** — Safety gates, A/B/A benchmarking protocol, domain-by-domain optimization playbook grounded in Beryllium Lab data, promotion pipeline (`spectre-lab` → `spectre-nix` → `codes/kernel`), and AI agent anti-patterns.
- **[Folder Structure](folder-structure.md)** — Standard layout for `codes/os/spectre-lab/docs/` and `devices/<codename>/` (`kernel/`, `uboot/`, `init/`, `tests/`, `runs/`).
- **[Test Run Reports Index](runs/README.md)** — Master index linking to each device's `runs/` directory (`beryllium`, `fajita`, `sunfish`).
- **[Bring-Up Workflow](../DEVICE-BRINGUP.md)** and **[Inventory Template](../DEVICE-INVENTORY.md)**.

## Device Profiles

| Device | Codename | Profile | Test Runs |
| --- | --- | --- | --- |
| Xiaomi Pocophone F1 | `beryllium` | [devices/beryllium/README.md](../devices/beryllium/README.md) | [runs/beryllium/](runs/beryllium/README.md) |
| OnePlus 6T | `fajita` | [devices/fajita/README.md](../devices/fajita/README.md) | [runs/fajita/](runs/fajita/README.md) |
| Google Pixel 4a | `sunfish` | [devices/sunfish/README.md](../devices/sunfish/README.md) | [runs/sunfish/](runs/sunfish/README.md) |
