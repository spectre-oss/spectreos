.DEFAULT_GOAL := help

.PHONY: help init clean clean-nix clean-all cleanup

help: ## Show available targets
	@awk 'BEGIN {FS = ":.*?## "}; /^[a-zA-Z0-9_-]+:.*?## / {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

# Remove build artifacts stored under `dist/`, generated bhoo-web outputs, and `context/build/`.
# Keeps `codes/os/nix-store/` (use `clean-nix` or `cleanup`) and `tools/nix-cache/dist/` (`state.db`).
clean: ## Remove build outputs (`dist/`, `context/build/`, generated `bhoo-web` artifacts)
	rm -rf dist context/build result result-*
	rm -rf \
		codes/apps/bhoo-web/site/bhoo.wasm \
		codes/apps/bhoo-web/site/catalog.json \
		codes/apps/bhoo-web/site/licenses \
		codes/apps/bhoo-web/site/source.zip \
		codes/apps/bhoo-web/site/angular \
		codes/apps/bhoo-web/site/*.xdc

# Remove the local Nix build store (`codes/os/nix-store/`).
# Nix store entries are read-only, so restore owner write permissions before deleting.
clean-nix: ## Remove the local Nix build store (`codes/os/nix-store/`)
	@if [ -e codes/os/nix-store ]; then \
		chmod -R u+w codes/os/nix-store 2>/dev/null || true; \
		rm -rf codes/os/nix-store; \
	fi

# Remove all local build artifacts including the local Nix build store.
clean-all: clean clean-nix ## Remove all build artifacts and the local Nix store

cleanup: clean-all ## Alias for `clean-all`

# Link every component/app `docs/` folder under `codes/` into the root `docs/` directory.
init: ## Link every component/app `docs/` folder under `codes/` into `docs/`
	@mkdir -p docs
	@found=0; \
	for docdir in $$(find codes \( -name target -o -name .git -o -name node_modules -o -name artifacts -o -name nix-store -o -name .build \) -prune -o -type d -name docs -print -prune | sort); do \
		project=$$(basename "$$(dirname "$$docdir")"); \
		link="docs/$$project"; \
		target="../$$docdir"; \
		if [ -e "$$link" ] && [ ! -L "$$link" ]; then \
			echo "skip: $$link exists and is not a symlink"; \
			continue; \
		fi; \
		ln -sfn "$$target" "$$link"; \
		echo "linked: $$link -> $$target"; \
		found=1; \
	done; \
	if [ "$$found" -eq 0 ]; then \
		echo "No docs folders found under codes/"; \
	fi
