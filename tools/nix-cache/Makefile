BINARY_NAME := spectre-nix-cache
DIST_DIR    := dist
BINARY      := $(DIST_DIR)/$(BINARY_NAME)
TMP_BINARY  := $(DIST_DIR)/.$(BINARY_NAME).tmp
ENV_FILE    := environment.yml
GO          ?= go

.PHONY: help build test vet keygen init-env lock-env unlock-env clean

help:
	@echo "SpectreOS Nix Binary Cache (tools/nix-cache)"
	@echo ""
	@echo "Targets:"
	@echo "  make init-env    Create environment.yml (0600) from environment.yml.example"
	@echo "  make keygen      Generate a Nix-compatible Ed25519 keypair for environment.yml"
	@echo "  make build       Embed environment.yml, strip binary, chmod 0311, atomically replace dist/$(BINARY_NAME)"
	@echo "  make lock-env    Remove read & write permissions from environment.yml (chmod 0000)"
	@echo "  make unlock-env  Restore owner read & write on environment.yml (chmod 0600)"
	@echo "  make test        Run all Go unit & integration tests (no environment.yml required)"
	@echo "  make vet         Run go vet across all packages"
	@echo "  make clean       Remove compiled binary only (never deletes dist/state.db)"

init-env:
	@if [ -e "$(ENV_FILE)" ]; then \
		echo "$(ENV_FILE) already exists; leaving untouched."; \
	else \
		cp environment.yml.example "$(ENV_FILE)"; \
		chmod 0600 "$(ENV_FILE)"; \
		echo "Created $(ENV_FILE) (mode 0600). Fill in your R2 token and signing key, then run 'make build'."; \
	fi

keygen:
	@$(GO) run ./cmd/spectre-nix-cache keygen --name cache.spectre.foo-1

build:
	@if [ ! -f "$(ENV_FILE)" ]; then \
		echo "error: $(ENV_FILE) not found. Run 'make init-env' and populate your secrets first." >&2; \
		exit 1; \
	fi
	@if [ ! -r "$(ENV_FILE)" ]; then \
		echo "error: $(ENV_FILE) is not readable (locked?). Run 'make unlock-env' before building." >&2; \
		exit 1; \
	fi
	@mkdir -p "$(DIST_DIR)"
	@rm -f "$(TMP_BINARY)"
	CGO_ENABLED=0 $(GO) build -tags embed_env -trimpath -ldflags="-s -w" -o "$(TMP_BINARY)" ./cmd/spectre-nix-cache
	chmod 0311 "$(TMP_BINARY)"
	mv -f "$(TMP_BINARY)" "$(BINARY)"
	@echo "Built and atomically replaced $(BINARY) (mode 0311: write+execute, no read)."
	@echo "SQLite state database stays at $(DIST_DIR)/state.db."

lock-env:
	@test -f "$(ENV_FILE)" || { echo "error: $(ENV_FILE) does not exist" >&2; exit 1; }
	chmod 0000 "$(ENV_FILE)"
	@echo "Locked $(ENV_FILE) (chmod 0000: read and write removed)."

unlock-env:
	@test -f "$(ENV_FILE)" || { echo "error: $(ENV_FILE) does not exist" >&2; exit 1; }
	chmod 0600 "$(ENV_FILE)"
	@echo "Unlocked $(ENV_FILE) (chmod 0600)."

test:
	$(GO) test -race -v ./...

vet:
	$(GO) vet ./...

clean:
	rm -f "$(BINARY)" "$(TMP_BINARY)"
	@echo "Removed $(BINARY) (kept $(DIST_DIR)/state.db intact)."
