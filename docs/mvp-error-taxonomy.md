# MVP Error Taxonomy (`miette::Diagnostic`)

Operator-facing command failures are modeled with typed diagnostics.

## Top-level type

- `GripError` is the root operator error type.
- Every variant implements `miette::Diagnostic`.
- Subsystem hierarchy is explicit:
  - `GripError::CliValidation`
  - `GripError::ControlApi`
  - `GripError::Domain`
  - `GripError::Runtime`
  - `GripError::Transport`
- Subsystem enums preserve source chaining (`#[source]`) for representative failures.

## Exit code mapping

- `2`: usage/configuration errors (`GripError::CliValidation`)
- `10+`: runtime/operator errors (`GripError::ControlApi`, `GripError::Domain`, `GripError::Runtime`, `GripError::Transport`)

## Current diagnostic codes

- `grip::cli::login_token_empty`
- `grip::cli::http_path_invalid`
- `grip::domain::invalid_id`
- `grip::domain::illegal_transition`
- `grip::runtime::operator_failure`
- `grip::transport::io_failure`

These codes are stable machine-readable identifiers intended for operator workflows and automation.

## Snapshot verification

`tests/cli_miette_snapshot.rs` snapshots the rendered `miette` stderr text for current
CLI validation failures and asserts the presence of:

- stable diagnostic `code`
- remediation `help` text
- concise root-cause text
