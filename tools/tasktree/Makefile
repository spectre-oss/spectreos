.PHONY: build test docs check-docs install

build:
	go build -o bin/tasktree ./cmd/tasktree

test:
	go test ./...

docs: build
	bin/tasktree render cmd.yml > cmd.txt.tmp && mv cmd.txt.tmp cmd.txt
	$(MAKE) build

check-docs: build
	bin/tasktree render cmd.yml > bin/cmd.txt && cmp cmd.txt bin/cmd.txt

install: build
	install -m 0755 bin/tasktree "$(HOME)/tasktree"
