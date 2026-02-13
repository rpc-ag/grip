# CLI Parser and Command Config Validation (MVP)

The MVP CLI uses `clap` derive with one root parser (`Cli`) and subcommand modules.

## Command-specific validation

After argument parsing, command config is validated before execution:

- `login`: `--token` must not be blank after trimming.
- `http`: `--path` must start with `/` and must not contain whitespace.
- `tcp`, `status`, `logout`: currently no additional validation beyond parser constraints.

If command-specific config validation fails:

- exit code is `2` (usage/configuration error)
- stderr includes actionable validation text.

This keeps parser-level shape checks and command-level config checks explicit and testable.
