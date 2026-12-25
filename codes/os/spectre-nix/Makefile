SHELL := /usr/bin/env bash
.DEFAULT_GOAL := help

REPO_ROOT := $(abspath ../../..)
DIST_ROOT ?= $(REPO_ROOT)/dist
OS_DIST_DIR ?= $(DIST_ROOT)/os
BUILD_DIR ?= $(OS_DIST_DIR)/build
RESULTS_DIR ?= $(OS_DIST_DIR)/results
RELEASES_DIR ?= $(OS_DIST_DIR)/releases

DEVICE ?= poco-f1
PANEL ?= tianma
BUILD_MODE ?= normal
SERIAL ?=
JOBS ?= 3
MAX_JOBS ?= 2
PREBUILT_KERNEL ?=
PIXEL_4A_ROOT ?= $(abspath ../../../context/pixel-4a)
PIXEL_4A_FIRMWARE ?= $(BUILD_DIR)/pixel-4a/firmware
SSH_PUBLIC_KEY_FILE ?= $(HOME)/.ssh/id_ed25519.pub

# Optional SpectreOS R2 binary cache binary (`tools/nix-cache/dist/spectre-nix-cache`).
SPECTRE_NIX_CACHE_BIN ?= $(shell bash scripts/nix-cache.sh bin)
SPECTRE_NIX_CACHE_PUSH ?= 1
SPECTRE_NIX_CACHE_CHANNEL ?=
SPECTRE_NIX_CACHE_KEEP_LAST ?= 3

ifneq ($(SPECTRE_NIX_CACHE_BIN),)
CACHE_URL := $(shell SPECTRE_NIX_CACHE_BIN="$(SPECTRE_NIX_CACHE_BIN)" bash scripts/nix-cache.sh url)
CACHE_PUBKEY := $(shell SPECTRE_NIX_CACHE_BIN="$(SPECTRE_NIX_CACHE_BIN)" bash scripts/nix-cache.sh pubkey)
CACHE_NIX_FLAGS := --option extra-substituters "$(CACHE_URL)" --option extra-trusted-public-keys "$(CACHE_PUBKEY)"
CACHE_ARGS := --argstr cacheUrl "$(CACHE_URL)" --argstr cachePublicKey "$(CACHE_PUBKEY)"
else
CACHE_URL :=
CACHE_PUBKEY :=
CACHE_NIX_FLAGS :=
CACHE_ARGS :=
endif

# Use the normal daemon store when available; otherwise prefer the shared local store.
DEFAULT_LOCAL_STORE := $(abspath ../nix-store)
NIX_STORE_ROOT ?= $(if $(wildcard /nix/store),,$(DEFAULT_LOCAL_STORE))
ifneq ($(NIX_STORE_ROOT),)
NIX_FLAGS ?= --store "$(NIX_STORE_ROOT)" --option build-users-group "" $(CACHE_NIX_FLAGS)
else
NIX_FLAGS ?= $(CACHE_NIX_FLAGS)
endif

NIX_BUILD := nix-build --keep-going $(NIX_FLAGS) --cores $(JOBS) --max-jobs $(MAX_JOBS)
PROJECT_VERSION := $(shell python3 scripts/version.py)
PROJECT_REVISION := $(shell git rev-parse HEAD)
CACHE_VERSION ?= $(PROJECT_VERSION)-$(shell git rev-parse --short HEAD 2>/dev/null || echo dev)

ifeq ($(DEVICE),poco-f1)
DEVICE_ARGS := --argstr device poco-f1 --argstr panel "$(PANEL)"
DIST_FLAGS := --panel "$(PANEL)" --version "$(PROJECT_VERSION)" --revision "$(PROJECT_REVISION)" --dist "$(RELEASES_DIR)" --results "$(RESULTS_DIR)"
BOOT_TARGET = $(if $(wildcard $(RESULTS_DIR)/result-$(PANEL)/boot.img),$(RESULTS_DIR)/result-$(PANEL),$(RESULTS_DIR)/result-boot-$(PANEL))
else ifeq ($(DEVICE),pixel-4a)
SSH_PUBKEY := $(if $(wildcard $(SSH_PUBLIC_KEY_FILE)),$(shell cat "$(SSH_PUBLIC_KEY_FILE)"),)
DEVICE_ARGS := --argstr device pixel-4a --argstr firmwarePath "$(PIXEL_4A_FIRMWARE)" \
	$(if $(PREBUILT_KERNEL),--argstr prebuiltKernelPath "$(PREBUILT_KERNEL)",) \
	$(if $(SSH_PUBKEY),--argstr sshPublicKey "$(SSH_PUBKEY)",)
else
$(error Unsupported DEVICE='$(DEVICE)'. Expected 'poco-f1' or 'pixel-4a')
endif

ARGS := $(DEVICE_ARGS) --argstr buildMode "$(BUILD_MODE)" $(CACHE_ARGS)

.PHONY: help check fetch fetch-all verify verify-kernel test eval eval-all kernel kernel-host kernel-upstream-tags boot-image build cache-push cache-diff inspect devices boot install version optimise-store gc-store

help:
	@echo 'SpectreOS Unified Mobile NixOS (Poco F1 + Pixel 4a, shared mainline codes/kernel submodule)'
	@echo 'Select device with DEVICE=poco-f1 (default) or DEVICE=pixel-4a'
	@echo 'Targets:'
	@echo '  fetch / fetch-all   - Prepare mobile-nixos, codes/kernel submodule, and proprietary firmware'
	@echo '  verify              - Verify codes/kernel submodule, configs, and device firmware'
	@echo '  test                - Run host unit tests (Poco F1 + unified multi-device + Pixel 4a checks)'
	@echo '  eval / eval-all     - Evaluate Nix derivations for DEVICE or both phones'
	@echo '  kernel              - Build unified kernel via Nix for DEVICE'
	@echo '  kernel-host         - Fast incremental out-of-tree host cross-compile of codes/kernel'
	@echo '  kernel-upstream-tags- List latest upstream Torvalds Linux v7.* tags for rebasing'
	@echo '  build               - Build full OS image for DEVICE'
	@echo '  boot-image          - Build Android boot image (DEVICE=poco-f1)'
	@echo '  boot / install      - Flash or RAM-boot (install supports DEVICE=poco-f1 and DEVICE=pixel-4a)'

check:
	@command -v nix-build >/dev/null || { echo 'Install Nix first'; exit 1; }

fetch:
	bash scripts/fetch.sh "$(DEVICE)"

fetch-all:
	bash scripts/fetch.sh all

verify-kernel:
	python3 scripts/verify-kernel.py

verify: verify-kernel
ifeq ($(DEVICE),poco-f1)
	@cd devices/poco-f1/firmware && sha256sum -c SHA256SUMS
	@python3 scripts/verify-firmware.py
else ifeq ($(DEVICE),pixel-4a)
	@PIXEL_4A_ROOT="$(PIXEL_4A_ROOT)" bash scripts/stage-pixel4a-firmware.sh "$(PIXEL_4A_FIRMWARE)"
endif

eval: check verify
ifeq ($(DEVICE),poco-f1)
	nix-instantiate $(NIX_FLAGS) . $(ARGS) -A outputs.default >/dev/null
	@echo "OK: Nix eval succeeded for poco-f1 (PANEL=$(PANEL))"
else ifeq ($(DEVICE),pixel-4a)
	nix-instantiate $(NIX_FLAGS) . $(ARGS) \
		-A config.system.build.initialRamdisk \
		-A config.system.build.toplevel \
		-A config.mobile.generatedFilesystems.rootfs.output >/dev/null
	@echo "OK: Nix eval succeeded for pixel-4a"
endif

eval-all:
	$(MAKE) eval DEVICE=poco-f1 PANEL=$(PANEL)
	$(MAKE) eval DEVICE=pixel-4a

kernel: check verify
	@mkdir -p "$(BUILD_DIR)/roots" "$(RESULTS_DIR)"
	$(NIX_BUILD) . $(ARGS) -A config.mobile.boot.stage-1.kernel.package -o "$(BUILD_DIR)/roots/result-kernel-$(DEVICE)"
	bash scripts/link-result.sh "$(BUILD_DIR)/roots/result-kernel-$(DEVICE)" "$(RESULTS_DIR)/result-kernel-$(DEVICE)" "$(NIX_STORE_ROOT)"
ifeq ($(DEVICE),poco-f1)
	ln -sfn result-kernel-poco-f1 "$(RESULTS_DIR)/result-kernel"
	@if [ -n "$(SPECTRE_NIX_CACHE_BIN)" ] && [ "$(SPECTRE_NIX_CACHE_PUSH)" != "0" ]; then \
		NIX_STORE_ROOT="$(NIX_STORE_ROOT)" SPECTRE_NIX_CACHE_BIN="$(SPECTRE_NIX_CACHE_BIN)" \
		SPECTRE_NIX_CACHE_KEEP_LAST="$(SPECTRE_NIX_CACHE_KEEP_LAST)" SPECTRE_NIX_CACHE_CHANNEL="" \
		bash scripts/nix-cache.sh push spectre-f1-kernel "$(CACHE_VERSION)" "$(BUILD_DIR)/roots/result-kernel-poco-f1"; \
	fi
	python3 scripts/dist.py kernel $(DIST_FLAGS)
endif

kernel-host: verify-kernel
	SPECTRE_OS_BUILD_DIR="$(BUILD_DIR)" bash scripts/build-kernel.sh "$(DEVICE)" "$(JOBS)"

kernel-upstream-tags:
	bash scripts/update-kernel-upstream.sh --list

build: check verify
ifeq ($(DEVICE),poco-f1)
	$(MAKE) kernel DEVICE=poco-f1 PANEL=$(PANEL)
	@mkdir -p "$(BUILD_DIR)/roots" "$(RESULTS_DIR)"
	$(NIX_BUILD) . $(ARGS) -A config.system.build.toplevel -o "$(BUILD_DIR)/roots/result-toplevel-$(PANEL)"
	$(NIX_BUILD) . $(ARGS) -A outputs.default -o "$(BUILD_DIR)/roots/result-$(PANEL)"
	bash scripts/link-result.sh "$(BUILD_DIR)/roots/result-$(PANEL)" "$(RESULTS_DIR)/result-$(PANEL)" "$(NIX_STORE_ROOT)"
	@if [ -n "$(SPECTRE_NIX_CACHE_BIN)" ] && [ "$(SPECTRE_NIX_CACHE_PUSH)" != "0" ]; then \
		NIX_STORE_ROOT="$(NIX_STORE_ROOT)" SPECTRE_NIX_CACHE_BIN="$(SPECTRE_NIX_CACHE_BIN)" \
		SPECTRE_NIX_CACHE_KEEP_LAST="$(SPECTRE_NIX_CACHE_KEEP_LAST)" SPECTRE_NIX_CACHE_CHANNEL="$(SPECTRE_NIX_CACHE_CHANNEL)" \
		bash scripts/nix-cache.sh push "spectre-f1-$(PANEL)" "$(CACHE_VERSION)" "$(BUILD_DIR)/roots/result-toplevel-$(PANEL)"; \
	fi
	python3 scripts/inspect-images.py "$(RESULTS_DIR)/result-$(PANEL)" --panel "$(PANEL)"
	python3 scripts/dist.py system $(DIST_FLAGS)
else ifeq ($(DEVICE),pixel-4a)
	BUILD_MODE="$(BUILD_MODE)" \
	PIXEL_4A_ROOT="$(PIXEL_4A_ROOT)" PIXEL_4A_FIRMWARE="$(PIXEL_4A_FIRMWARE)" \
	SPECTRE_OS_BUILD_DIR="$(BUILD_DIR)" \
	PREBUILT_KERNEL="$(PREBUILT_KERNEL)" NIX_STORE_ROOT="$(NIX_STORE_ROOT)" \
	JOBS="$(JOBS)" MAX_JOBS="$(MAX_JOBS)" \
	bash scripts/build-pixel4a.sh
endif

boot-image: check verify
	@test "$(DEVICE)" = poco-f1 || { echo 'boot-image is for DEVICE=poco-f1'; exit 1; }
	@mkdir -p "$(BUILD_DIR)/roots" "$(RESULTS_DIR)"
	$(NIX_BUILD) . $(ARGS) -A outputs.android-bootimg -o "$(BUILD_DIR)/roots/result-boot-$(PANEL)"
	bash scripts/link-result.sh "$(BUILD_DIR)/roots/result-boot-$(PANEL)" "$(RESULTS_DIR)/result-boot-$(PANEL)" "$(NIX_STORE_ROOT)"
	python3 scripts/inspect-images.py "$(RESULTS_DIR)/result-boot-$(PANEL)" --panel "$(PANEL)" --boot-only
	python3 scripts/dist.py boot $(DIST_FLAGS)

test:
	python3 tests/test_unified_os.py
	python3 tests/test_supervisor.py
	python3 tests/test_flash.py
	python3 tests/test_version.py
	python3 tests/test_dist.py
	python3 tests/test_release_install.py
	python3 tests/test_usb_ssh.py
	python3 tests/test_usb_uplink.py
	python3 tests/test_uboot.py
	python3 tests/test_phone_debug.py
	bash -n scripts/flash.sh scripts/flash-pixel4a.sh scripts/pixel4a-debug.sh scripts/fetch.sh scripts/link-result.sh scripts/nix-cache.sh scripts/build-managed.sh scripts/stage-pixel4a-firmware.sh scripts/build-pixel4a.sh scripts/build-kernel.sh scripts/update-kernel-upstream.sh

devices:
	fastboot devices
boot:
	@SERIAL="$(SERIAL)" bash scripts/flash.sh boot "$(BOOT_TARGET)"
install:
ifeq ($(DEVICE),poco-f1)
	@SERIAL="$(SERIAL)" ERASE_USERDATA="$(ERASE_USERDATA)" bash scripts/flash.sh install "$(RESULTS_DIR)/result-$(PANEL)"
else ifeq ($(DEVICE),pixel-4a)
	@SERIAL="$(SERIAL)" NIX_STORE_ROOT="$(NIX_STORE_ROOT)" SPECTRE_OS_BUILD_DIR="$(BUILD_DIR)" \
		bash scripts/flash-pixel4a.sh "$(BUILD_DIR)/pixel-4a/runs/latest" $(if $(SERIAL),--serial "$(SERIAL)",)
endif
version:
	python3 scripts/version.py
optimise-store:
	nix-store $(NIX_FLAGS) --optimise
gc-store:
	nix-store $(NIX_FLAGS) --gc
