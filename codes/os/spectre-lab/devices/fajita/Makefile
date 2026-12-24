# Default target inspects the DTB. Explicit image target is offline only.
ROOT := $(abspath ../../../../..)
KERNEL := $(ROOT)/codes/kernel
QCOM := $(KERNEL)/arch/arm64/boot/dts/qcom
LAB := $(ROOT)/dist/os/spectre-lab
OUT := $(LAB)/fajita
DTB := $(OUT)/lab.dtb
# Reuse installed host tools or cached host binaries. No kernel build needed.
DTC ?= $(or $(shell command -v dtc),$(LAB)/kernel/scripts/dtc/dtc)
PYTHON ?= $(if $(shell python3 -c 'import libfdt' 2>/dev/null && echo yes),python3,$(ROOT)/dist/os/evidence/sunfish-20261212/venv/bin/python)

.PHONY: check
check: $(DTB)
	$(PYTHON) -B test_profile.py "$<"

$(DTB): lab.dts check.py Makefile
	mkdir -p "$(OUT)"
	$(CPP) -P -nostdinc -undef -D__DTS__ -x assembler-with-cpp \
	  -I"$(QCOM)" -I"$(KERNEL)/scripts/dtc/include-prefixes" \
	  -MMD -MP -MF "$@.d" -MT "$@" "$<" -o "$@.dts"
	$(DTC) -I dts -O dtb -o "$@.tmp" "$@.dts"
	$(PYTHON) check.py "$@.tmp"
	mv "$@.tmp" "$@"

-include $(DTB).d

.PHONY: kernel initramfs image
kernel:
	bash kernel.sh

initramfs:
	mkdir -p "$(OUT)"
	$(CC) -Wall -Wextra -Werror -fsanitize=undefined test_timer.c -o "$(OUT)/test-timer"
	"$(OUT)/test-timer"
	bash initramfs.sh

image: kernel initramfs
	PYTHON="$(PYTHON)" bash image.sh

.PHONY: check-usb reconnect-image
check-usb:
	python3 -B test_frames.py
	python3 -B test_usb.py
	@if test -x "$(OUT)/tools/busybox-1.37.0/busybox" && test -x "$(ROOT)/dist/os/evidence/sunfish-20261212/continuation/usr/bin/qemu-aarch64-static"; then \
	  python3 -B test_usb.py "$(ROOT)/dist/os/evidence/sunfish-20261212/continuation/usr/bin/qemu-aarch64-static" "$(OUT)/tools/busybox-1.37.0/busybox"; \
	fi

reconnect-image: image check-usb
	PYTHON="$(PYTHON)" bash image.sh --test-reconnect

.PHONY: display-image
display-image: image
	PYTHON="$(PYTHON)" bash display-image.sh

.PHONY: input-image
input-image: image
	PYTHON="$(PYTHON)" bash display-image.sh --input

.PHONY: input-fs-image
input-fs-image: image
	PYTHON="$(PYTHON)" bash display-image.sh --input-fs

.PHONY: power-image
power-image: image
	PYTHON="$(PYTHON)" bash display-image.sh --power

.PHONY: sleep-image
sleep-image: image
	PYTHON="$(PYTHON)" bash display-image.sh --sleep

.PHONY: gpu-image
gpu-image: image
	PYTHON="$(PYTHON)" bash display-image.sh --gpu

.PHONY: prime-image
prime-image: image
	PYTHON="$(PYTHON)" bash display-image.sh --prime

.PHONY: hfi-image
hfi-image: image
	PYTHON="$(PYTHON)" bash hfi-image.sh

.PHONY: virt-regression screen-image
virt-regression:
	python3 -B virt-regression.py

screen-image:
	python3 -B test_screen.py
	bash display-image.sh --screen

.PHONY: screen-contacts-image
screen-contacts-image:
	python3 -B test_screen.py
	python3 -B test_screen_switch.py
	bash slider-kernel.sh
	bash display-image.sh --screen-contacts
