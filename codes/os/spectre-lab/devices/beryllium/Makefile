# SPDX-License-Identifier: GPL-2.0-only
.PHONY: kernel initramfs image uboot screen-image ui-image ui park fastboot clean-build check

kernel:
	bash kernel/kernel.sh

initramfs:
	bash init/initramfs.sh

image: kernel initramfs
	bash init/image.sh

uboot: image
	bash uboot/uboot.sh
	python3 uboot/pack-uboot.py

screen-image:
	bash init/screen-image.sh

ui-image:
	bash init/ui-image.sh

ui:
	bash tests/ui-launch.sh

park:
	python3 -B tests/screen-control.py park

fastboot:
	python3 -B tests/screen-control.py fastboot

clean-build:
	bash clean-build.sh

check:
	python3 kernel/check_config.py ../../../../../dist/os/spectre-lab/beryllium/kernel/.config
	python3 kernel/check_dtb.py ../../../../../dist/os/spectre-lab/beryllium/kernel/scripts/dtc/dtc ../../../../../dist/os/spectre-lab/beryllium/beryllium.dtb
