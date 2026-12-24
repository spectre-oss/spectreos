# The historical recipes use the Lab root as their working directory.
.DEFAULT_GOAL := verify
.PHONY: verify
verify:
	$(MAKE) -C ../.. verify-sunfish

# Rebuild only on an explicit request in this device directory.
all check check-ui kernel image baseline ssh-tools ssh-archive ssh-image cpu-ui touch-image serial-image:
	$(MAKE) -C ../.. -f devices/sunfish/build.mk $@
