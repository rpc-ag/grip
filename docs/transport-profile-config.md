# Transport Profile Config (Phase 02)

Phase 02 transport runtime config supports profile-driven buffer pool sizing and flow-control
budgets.

## Profile selection

Transport profile resolution precedence:

1. CLI `--transport-profile <PROFILE>`
2. `GRIP_TRANSPORT_PROFILE` environment variable
3. Config file (`grip.toml` via default path or `GRIP_CONFIG_PATH`): `transport_profile = "<PROFILE>"`
4. Fallback default: `default`

Accepted profile names:

- `dev`
- `default`
- `high-throughput` (also accepts `high_throughput`)

## Buffer pool settings by profile

| Profile | Page size | Page count | Approx pool size |
| --- | ---: | ---: | ---: |
| `dev` | 4 KiB | 1024 | 4 MiB |
| `default` | 4 KiB | 8192 | 32 MiB |
| `high-throughput` | 8 KiB | 32768 | 256 MiB |

These defaults match the CTO decision baseline for Phase 02 transport hot-path pooling.

## Flow-control settings by profile

| Profile | Max streams | Send window | Receive window |
| --- | ---: | ---: | ---: |
| `dev` | 16 | 128 KiB | 128 KiB |
| `default` | 32 | 256 KiB | 256 KiB |
| `high-throughput` | 128 | 1024 KiB | 1024 KiB |

## Smoke tests

- `config_smoke_loads_dev_transport_profile`
- `config_smoke_loads_default_transport_profile`
- `config_smoke_loads_high_throughput_transport_profile`
- `quic_transport_profile_applies_flow_control_settings`
- `ws_transport_profile_applies_flow_control_settings`

Suggested command:

```bash
cargo test --test transport_profile_config -- --test-threads=1
```
