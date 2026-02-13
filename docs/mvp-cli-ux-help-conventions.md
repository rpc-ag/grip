# MVP CLI UX and Help Text Conventions

## Scope

This document defines the Phase 00 command UX baseline for `grip`:

- `login`
- `http`
- `tcp`
- `status`
- `logout`

## Command UX conventions

- Commands use verb-first names and stable argument ordering.
- Every command has concise `about` text and extended `long_about` guidance.
- Every command includes an `Examples:` section intended for copy/paste use.
- `grip status` is plain output by default; interactive output is opt-in via `--live`.

## Help text conventions

- Root help lists all MVP commands in one place.
- Subcommand help must include:
  - usage synopsis
  - required arguments
  - optional flags
  - examples
- Help text should avoid internal implementation details and focus on operator action.

## Exit code conventions

- `0` success
- `2` usage/configuration error (argument parsing and validation failures)
- `10+` runtime/operator errors (reserved for command execution paths)

## Implementation notes

- CLI shape is implemented via `clap` derive with one root `Cli` type and per-command modules.
- Test coverage asserts command presence, root help exit-code guidance, `status --live` opt-in text, and parse error exit code `2`.
