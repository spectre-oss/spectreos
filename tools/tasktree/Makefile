PYTHON ?= python3
PYTHON_SITE ?= $(shell $(PYTHON) -m site --user-site)

.PHONY: build test docs check-docs install test-python install-python

build:
	go build -o bin/tasktree ./cmd/tasktree

test:
	go test ./...

test-python: build
	$(PYTHON) -B -m unittest discover -s python -v

docs: build
	bin/tasktree render cmd.yml > cmd.txt.tmp && mv cmd.txt.tmp cmd.txt
	$(MAKE) build

check-docs: build
	bin/tasktree render cmd.yml > bin/cmd.txt && cmp cmd.txt bin/cmd.txt

install: build
	install -m 0755 bin/tasktree "$(HOME)/tasktree"

install-python: install
	test -n "$(PYTHON_SITE)"
	install -d "$(PYTHON_SITE)"
	install -m 0644 python/tasktree.py "$(PYTHON_SITE)/tasktree.py"
