OUT := $(abspath ../../../dist/os/spectre-lab)
CROSS_COMPILE ?= aarch64-linux-gnu-
BUSYBOX ?= ../../../dist/os/evidence/sunfish-20261212/continuation/module107/busybox-1.37.0/busybox
.PHONY: all check
all: $(OUT)/lab.cpio.gz

$(OUT)/init: init/init.c init/drm.c
	mkdir -p $(OUT)
	$(CROSS_COMPILE)gcc -Os -Wall -Wextra -Werror -static -s $^ -o $@

$(OUT)/lab.cpio.gz: $(OUT)/init rootfs/lab scripts/pack.sh scripts/report.py ../spectre-nix/devices/pixel-4a/firmware/nfc/build-ram-probe.py $(BUSYBOX) devices/sunfish/build.mk
	bash scripts/pack.sh "$@" "$(BUSYBOX)"

check: all
	bash tests/check.sh "$(OUT)"

.PHONY: check-ui
check-ui:
	cd devices/sunfish/ui && CARGO_TARGET_DIR="$(OUT)/cargo" cargo test --locked --offline
	cd devices/sunfish/ui && CARGO_TARGET_DIR="$(OUT)/cargo" cargo check --locked --offline --target aarch64-unknown-linux-gnu --features gles

.PHONY: kernel
kernel:
	bash kernel/build.sh

.PHONY: image baseline
image: check kernel
	bash scripts/image.sh minimal
baseline: check
	bash scripts/image.sh baseline

.PHONY: ssh-tools ssh-archive ssh-image
ssh-tools:
	bash scripts/ssh-tools.sh

$(OUT)/ssh/busybox $(OUT)/ssh/dropbearmulti &: scripts/ssh-tools.sh
	bash scripts/ssh-tools.sh

ssh-archive: cpu-ui $(OUT)/init $(OUT)/ssh/busybox $(OUT)/ssh/dropbearmulti
	cp $(OUT)/init $(OUT)/ssh/init
	bash scripts/ssh-pack.sh "$(OUT)/ssh"
	python3 tests/ssh.py "$(OUT)/ssh"

ssh-image: kernel ssh-archive
	bash scripts/image.sh ssh

.PHONY: cpu-ui
cpu-ui:
	cd devices/sunfish/ui && CARGO_TARGET_DIR="$(OUT)/cargo" \
	 CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$(CROSS_COMPILE)gcc \
	 CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C target-feature=+crt-static" \
	 cargo build --offline --locked --release --target aarch64-unknown-linux-gnu
	$(CROSS_COMPILE)strip -o "$(OUT)/lab-view" "$(OUT)/cargo/aarch64-unknown-linux-gnu/release/spectre-lab-ui"
	cp ../../utils/spectre-installer/web/fonts/Manrope-OFL.txt "$(OUT)/Manrope-OFL.txt"

.PHONY: touch-image serial-image
$(OUT)/ssh/serial/dropbearmulti: scripts/serial-dropbear.sh $(OUT)/ssh/dropbear.tar.bz2
	bash scripts/serial-dropbear.sh "$(OUT)/ssh/serial"

serial-image: PROFILE=serial
serial-image: $(OUT)/ssh/serial/dropbearmulti
touch-image: PROFILE=touch
touch-image serial-image: cpu-ui $(OUT)/init
	python3 tests/retry-touch.py
	python3 tests/actions.py
	cc -Wall -Wextra -Werror tests/labctl.c -o "$(OUT)/test-labctl"
	"$(OUT)/test-labctl"
	cc -Wall -Wextra -Werror tests/present.c -o "$(OUT)/test-present"
	"$(OUT)/test-present"
	mkdir -p "$(OUT)/ssh/$(PROFILE)"
	cp "$(OUT)/init" "$(OUT)/ssh/$(PROFILE)/init"
	$(CROSS_COMPILE)gcc -Os -Wall -Wextra -Werror -static -s init/present.c -o "$(OUT)/ssh/$(PROFILE)/present"
	$(CROSS_COMPILE)gcc -Os -Wall -Wextra -Werror -static -s init/labctl.c -o "$(OUT)/ssh/$(PROFILE)/labctl"
	if [ "$(PROFILE)" = serial ]; then $(CROSS_COMPILE)gcc -Os -Wall -Wextra -Werror -static -s init/serial.c -o "$(OUT)/ssh/serial/serial"; fi
	bash scripts/ssh-pack.sh "$(OUT)/ssh/$(PROFILE)" --$(PROFILE)
	bash scripts/image.sh $(PROFILE)
