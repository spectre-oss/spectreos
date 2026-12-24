# Default work is confined to OnePlus 6T. Never select a phone implicitly for boot.
.DEFAULT_GOAL := check
.PHONY: all check fajita verify-sunfish
all check fajita:
	$(MAKE) -C devices/fajita check

verify-sunfish:
	sha256sum --quiet -c ../../../dist/os/spectre-lab/ssh/serial/SHA256SUMS \
	  ../../../dist/os/spectre-lab/candidate.PNZYG1oE/serial/SHA256SUMS \
	  ../../../dist/os/spectre-lab/gpu266/inputs.sha256
