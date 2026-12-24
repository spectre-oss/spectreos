# Tasktree documentation

Whenever you change a command, flag, help text, or user-facing behavior, update
both `cmd.yml` and the embedded user manual at `cmd/tasktree/manual.txt`.
Keep the manual's explanations and examples consistent with the new behavior.

Run `make docs` to regenerate `cmd.txt` from the YAML and rebuild the binary
with the updated manual. Run `make check-docs` to verify that the generated
text matches the renderer byte for byte.
