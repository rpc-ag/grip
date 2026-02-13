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

## Feature profile resolution

Runtime profile selection is resolved in fixed precedence order:

1. `--profile <PROFILE>`
2. `GRIP_PROFILE` environment variable
3. config file (`grip.toml` in the current working directory, or explicit `GRIP_CONFIG_PATH`)
4. default `production`

Accepted profile names are:

- `production`
- `debug`
- `chaos`
- `introspection`

Unknown profile names are rejected at startup with an actionable `miette` diagnostic.

This keeps parser-level shape checks and command-level config checks explicit and testable.
