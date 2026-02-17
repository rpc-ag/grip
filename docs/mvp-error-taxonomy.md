# MVP Error Taxonomy (`miette::Diagnostic`)

This document is the canonical mapping for operator-facing public error/signal codes.
Each code includes a trigger condition and remediation hint so automation and on-call
workflows do not depend on message-string parsing.

## Top-level type

- `GripError` is the root operator error type.
- Subsystem hierarchy is explicit:
  - `GripError::CliValidation`
  - `GripError::ControlApi`
  - `GripError::Domain`
  - `GripError::Runtime`
  - `GripError::Transport`
- Subsystem enums preserve source chaining (`#[source]`) for representative failures.

## Exit class mapping

- `2`: usage/configuration failures (`GripError::CliValidation`)
- `10`: runtime/operator failures (`GripError::ControlApi`, `GripError::Domain`, `GripError::Runtime`, `GripError::Transport`)

## Diagnostic and signal code mapping

| Code | Trigger condition | Remediation hint |
|---|---|---|
| `grip::cli::unknown_profile` | Runtime profile value from CLI/env/config is not one of supported names. | Use `production`, `debug`, `chaos`, or `introspection`; respect precedence `--profile` > `GRIP_PROFILE` > config > default. |
| `grip::cli::profile_config_not_found` | `GRIP_CONFIG_PATH` points to a file that does not exist. | Create the file or unset `GRIP_CONFIG_PATH` to use default profile resolution. |
| `grip::cli::profile_config_read_failed` | Profile config file exists but cannot be read (permissions/path issue). | Fix file permissions/path accessibility and retry. |
| `grip::cli::profile_config_parse_failed` | Profile config file is not valid TOML profile config. | Use valid TOML with `profile = \"production|debug|chaos|introspection\"`. |
| `grip::cli::login_token_empty` | `grip login --token` is empty after trimming. | Pass a non-empty token value. |
| `grip::cli::http_path_invalid` | HTTP path does not start with `/` or contains whitespace. | Use a path like `/` or `/api` with no whitespace. |
| `grip::control_api::token_missing` | Control API request has no `Authorization: Bearer <token>` header. | Include a bearer token in the request header. |
| `grip::control_api::token_invalid` | Control API bearer token does not match any known token. | Re-run login and retry with a valid token. |
| `grip::control_api::token_revoked` | Control API bearer token is found but marked revoked. | Re-authenticate with a non-revoked token. |
| `grip::control_api::token_expired` | Control API bearer token is found but marked expired. | Refresh token and retry. |
| `grip::control_api::invalid_request` | Control API request payload fails field validation. | Fix invalid request fields and retry. |
| `grip::control_api::endpoint_name_invalid` | Requested endpoint name violates endpoint naming policy. | Use lowercase letters, digits, and `-` for endpoint names. |
| `grip::control_api::endpoint_name_conflict` | Requested endpoint name is already reserved by another tunnel. | Choose a different endpoint name and retry. |
| `grip::control_api::tunnel_not_found` | Requested tunnel id does not exist. | List tunnels and retry with an existing tunnel id. |
| `grip::control_api::owner_mismatch` | Authenticated owner is not the owner of the target tunnel. | Use a token owned by the tunnel owner. |
| `grip::control_api::state_unavailable` | In-memory control API state cannot be accessed (mutex/state failure). | Retry request; if persistent, restart edge control-plane process. |
| `grip::control_api::idempotency_key_missing` | Mutating control-plane request omits the `Idempotency-Key` header. | Send a non-empty `Idempotency-Key` header for `POST`/`DELETE` requests. |
| `grip::control_api::idempotency_key_invalid` | Mutating control-plane request provides empty/non-UTF8 idempotency key. | Provide an ASCII-compatible non-empty `Idempotency-Key` value. |
| `grip::control_api::idempotency_payload_conflict` | Same idempotency key is reused with a different normalized mutation payload. | Reuse identical payload for the key or generate a new idempotency key for changed intent. |
| `grip::domain::invalid_id` | Domain identifier constructor received zero/out-of-range value. | Provide a non-zero identifier within supported numeric range. |
| `grip::domain::illegal_transition` | Connection FSM event is not legal for the current state. | Apply only events legal for the active state. |
| `grip::runtime::operator_failure` | Runtime actor lifecycle operation failed with operator-visible error. | Inspect logs and retry; restart process if persistent. |
| `grip::runtime::shutdown_timeout` | Coordinated shutdown exceeded deadline before all workers drained. | Check blocked workers; increase grace period or reduce in-flight work. |
| `grip::runtime::conn_supervisor_overflow` | `ConnSupervisor` mailbox reached configured bounded capacity. | Reduce command rate or use a larger mailbox-capacity profile. |
| `grip::runtime::stream_registry_overflow` | `StreamRegistry` mailbox reached configured bounded capacity. | Reduce command rate or use a larger mailbox-capacity profile. |
| `grip::runtime::persistence_worker_overflow` | `PersistenceWorker` mailbox reached configured bounded capacity. | Reduce command rate or use a larger mailbox-capacity profile. |
| `grip::runtime::introspection_worker_overflow` | `IntrospectionWorker` mailbox reached configured bounded capacity. | Reduce command rate or use a larger mailbox-capacity profile. |
| `grip::runtime::pool_io_overloaded` | IO isolation pool utilization exceeded overload threshold. | Shed/defer IO-bound work or raise IO pool capacity. |
| `grip::runtime::pool_blocking_overloaded` | Blocking isolation pool utilization exceeded overload threshold. | Reduce blocking workload concurrency or raise blocking pool capacity. |
| `grip::runtime::pool_introspection_overloaded` | Introspection isolation pool utilization exceeded overload threshold. | Throttle introspection workload or raise introspection pool capacity. |
| `grip::runtime::pool_plugin_policy_overloaded` | Plugin-policy isolation pool utilization exceeded overload threshold. | Throttle plugin-policy hooks or raise plugin-policy pool capacity. |
| `grip::transport::io_failure` | Transport operation returned an I/O error (`connect`, `read`, `write`, etc.). | Check transport connectivity and retry operation. |

## Control API envelope code mapping

`ControlApiError` also emits stable external API `CONTROL_*` envelope codes.

| Public code | Trigger condition | Remediation hint | Linked diagnostic code |
|---|---|---|---|
| `CONTROL_TOKEN_MISSING` | Missing `Authorization: Bearer <token>` header. | Include bearer token in request. | `grip::control_api::token_missing` |
| `CONTROL_TOKEN_INVALID` | Bearer token does not match known token. | Re-run login and retry with valid token. | `grip::control_api::token_invalid` |
| `CONTROL_TOKEN_REVOKED` | Bearer token is revoked. | Re-authenticate with non-revoked token. | `grip::control_api::token_revoked` |
| `CONTROL_TOKEN_EXPIRED` | Bearer token is expired. | Refresh token and retry. | `grip::control_api::token_expired` |
| `CONTROL_INVALID_REQUEST` | Request body failed field validation. | Fix invalid request field and retry. | `grip::control_api::invalid_request` |
| `CONTROL_ENDPOINT_NAME_INVALID` | Endpoint name violates endpoint naming policy. | Use lowercase letters, digits, and `-`. | `grip::control_api::endpoint_name_invalid` |
| `CONTROL_ENDPOINT_NAME_CONFLICT` | Endpoint name is already reserved. | Choose different endpoint name. | `grip::control_api::endpoint_name_conflict` |
| `CONTROL_TUNNEL_NOT_FOUND` | Tunnel id does not exist. | Retry with existing tunnel id. | `grip::control_api::tunnel_not_found` |
| `CONTROL_OWNER_MISMATCH` | Token owner is not tunnel owner. | Use owner-matching token. | `grip::control_api::owner_mismatch` |
| `CONTROL_STATE_UNAVAILABLE` | Control API state cannot be accessed. | Retry request; restart process if persistent. | `grip::control_api::state_unavailable` |
| `CONTROL_IDEMPOTENCY_KEY_MISSING` | `Idempotency-Key` header is missing for a mutating control-plane request. | Send a non-empty `Idempotency-Key` header for `POST`/`DELETE` requests. | `grip::control_api::idempotency_key_missing` |
| `CONTROL_IDEMPOTENCY_KEY_INVALID` | `Idempotency-Key` header is present but invalid/blank. | Provide an ASCII-compatible non-empty `Idempotency-Key` value. | `grip::control_api::idempotency_key_invalid` |
| `CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT` | Same idempotency key is reused with a different normalized payload. | Reuse identical payload for the key or generate a new key for changed payload. | `grip::control_api::idempotency_payload_conflict` |

## Verification

- `cargo test --test error_taxonomy -- --test-threads=1`
- `cargo test --test error_taxonomy_doc -- --test-threads=1`
- `cargo test --test runtime_diagnostics_metadata -- --test-threads=1`
