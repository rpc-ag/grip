# Progress Log

| Date | Phase | Task | Commit | Verification |
| --- | --- | --- | --- | --- |
| 2026-02-13 | Phase 00 | Define MVP command UX and help text conventions | 28e7477eb4945d7b3ee58b6532ce50d47eb6710e | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Implement control API v1 for tunnel lifecycle and token validation | 8935c31e4f63229f0e5c7a1d69a4e7507a764f7f | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Implement ingress route resolution (host/path/tcp) and offline tunnel behavior | 6fe50725da92d3753498c9dac09300ab42ac1713 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add endpoint policy module (naming rules, collision behavior, ownership) | 6196ddc1c8d803d61873469a4d9eb4ee915162a9 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add dev deployment artifacts (Dockerfile + compose + sample env) | 82eaaf6a8adf9783f06a3cf5ef0b63f1aed77c8c | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Wire CLI parser with `clap` derive and command-specific config validation | 00a4445db283a955356f9c6a48a9af4403464309 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Introduce MVP error taxonomy implementing `miette::Diagnostic` for operator-facing commands | ea49c8deeb9775df22e3ccd95167853c45dae178 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Implement `ratatui` live status dashboard with fallback non-interactive output mode | 8149d6e2f63824d218355291e74c4806c1e0bec3 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add span instrumentation wrapper for all `tokio::spawn` callsites with `task_name` and `parent_id` | 3b2ba958e1b6e1ed8a23a4a27c111256546dad5d | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Create `docs/adr/` structure and initial ADR index for core architecture choices | 2baff72ac036f4b36fa80b0f36a3e68fa50e0ed8 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add root `RED_LINES.md` and CI/PR checklist hook for red-line enforcement | f7e41222509dbef0c65f9c334dc08a4e45b1becf | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add feature profile wiring (`production`, `debug`, `chaos`, `introspection`) with validation | d100a45128b3eb7d246bc0672b386d11a3e6b682 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | E2E quickstart test: create tunnel and verify public-to-local HTTP flow | ecefc33e204976e555efd746270d81f744f702f7 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Auth tests for invalid token, revoked token, and expired token behavior | 659335d4cf54ed41b263952dbd20ee9a48802743 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Reconnect storm smoke test with bounded retry assertions | dd73f85a8e487456a76d139ed3b490afde26a9f1 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | API contract tests for lifecycle endpoints | 4e91439600462a086ad09ee1da809de37f093c03 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | CLI snapshot tests for `miette` output (error code + help text present) | 5e91398bb6820834d72251b8b596a8434ccd26b1 | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Status UX tests for TUI widget rendering and non-TUI fallback behavior | 8149d6e2f63824d218355291e74c4806c1e0bec3 | `cargo test --test status_output` (pass) |
| 2026-02-13 | Phase 00 | Telemetry test ensuring spawned task spans include required metadata fields | 3b2ba958e1b6e1ed8a23a4a27c111256546dad5d | `cargo test --test spawn_instrumentation` (pass) |
| 2026-02-13 | Phase 00 | CI check verifies `RED_LINES.md` checklist gate is present for PR review templates/workflow | f7e41222509dbef0c65f9c334dc08a4e45b1becf | `cargo test --test red_lines_enforcement` (pass) |
| 2026-02-13 | Phase 00 | Add one-minute quickstart | 023e4b2430d73f333ad681cf899b1832e4df516b | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add self-host deployment guide | 56c3e08ed1fb28a85c99e7303571248bae930dba | `cargo test` (pass) |
| 2026-02-13 | Phase 00 | Add troubleshooting matrix (DNS/TLS/auth/connectivity) | b6927ea65f7c361976e2a9bd097960eca3f61767 | `cargo test --test troubleshooting_matrix_doc` (pass) |
| 2026-02-13 | Phase 00 | Document feature profiles and intended runtime behavior per profile | 8408c5a0aee940e2bb101534ef0a2e6a3c2b23fb | `cargo test --test feature_profiles_doc` (pass) |
| 2026-02-13 | Phase 00 | CLI supports `login`, `http`, `tcp`, `status`, and `logout` commands | 7a5bd078f74db597ee5c3f439a978f6a515a8617 | `cargo test --test mvp_cli_command_support` (pass) |
| 2026-02-13 | Phase 00 | Endpoint strategy documented: default wildcard domain + custom domain path | 9a6b881b11d116662e9db6139285fb4bf4f6704f | `cargo test --test endpoint_strategy_doc` (pass) |
| 2026-02-13 | Phase 00 | TLS strategy documented and runnable in dev/staging (self-signed or proxy-terminated) | e99e7f1ac1e5b4a3559f8903589c0938eb474436 | `cargo test --test tls_strategy_doc` (pass) |
| 2026-02-13 | Phase 00 | Quickstart and troubleshooting docs validated by a clean-machine test | 9750bd776079201091c97c837965143fcdbdf2e7 | `cargo test --test clean_machine_docs_validation --test quickstart_doc --test troubleshooting_matrix_doc` (pass) |
| 2026-02-13 | Phase 00 | Publish ADR authoring guide and update policy | 2b0f0a195ea1522d451b61db128c9b24ec1d44fa | `cargo test --test adr_authoring_guide --test adr_structure` (pass) |
| 2026-02-13 | Phase 01 | Define ID newtypes and validation constructors | fb6618319efeb31f5e058a37c61f4cccc3261d2d | `cargo test domain::id::tests` (pass) |
| 2026-02-13 | Phase 01 | Implement connection FSM transition API | 21476b7f0f478d55fe5be4f67f8a52d2f3de7e16 | `cargo test domain::connection_fsm::tests` (pass) |
| 2026-02-13 | Phase 01 | Introduce typed error hierarchy | cc603493eab9fe6b18063fedd67f74e67e163a2d | `cargo test --test error_taxonomy` (pass) |
| 2026-02-13 | Phase 01 | Implement actor skeleton graph | 4f946459c9b93788d955a4b13258fa6a578f1abf | `cargo test --test actor_skeleton_graph` (pass) |
| 2026-02-13 | Phase 01 | Define shared `Actor` trait contract | 6f8a55f3a24c5b71737820c873fb2973f79853a5 | `cargo test --lib core_workers_compile_against_actor_trait` (pass) |
| 2026-02-13 | Phase 01 | Add bounded queue/backpressure policy | 70d2d81b9de88920f04212430202cad66961e631 | `cargo test --test actor_overflow` (pass) |
| 2026-02-13 | Phase 01 | Build shutdown coordinator | 75b5f7593370a03f1bb04012d0d0220a31dc5b44 | `cargo test --test shutdown_coordinator` (pass) |
| 2026-02-13 | Phase 01 | Implement typestate session transitions | 3f021989d7f674e1799914e8ec17d4d0cf6b2032 | `cargo test --doc session && cargo test domain::session::tests` (pass) |
| 2026-02-13 | Phase 01 | Add `miette` diagnostics to operator-facing errors | 14d8eabf8d6270a265548fbf16bc0394490d249a | `cargo test --test operator_error_snapshot` (pass) |
| 2026-02-13 | Phase 01 | Enforce spawn instrumentation wrapper | c10e04e83da5ed4fa2e951d5b6eb935dcf69bee3 | `cargo test --test spawn_instrumentation` (pass) |
| 2026-02-13 | Phase 01 | Add property tests for ID/state invariants | 108d7689b369815e0a4636e9676aae72880748da | `cargo test --test id_state_invariants` (pass) |
| 2026-02-13 | Phase 01 | Add actor overflow tests | 42d0c46802a69fd1502e12dfa51b1514e9d8694d | `cargo test --test actor_overflow -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Add shutdown race tests | 3919a6fc57d0c714b91d6be992bc5074f95ebf1a | `cargo test --test shutdown_coordinator -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Add short soak test profile | 8e5d3e990c0cd3b6e02a544d08e4fc09d7a341dd | `cargo test --test bounded_memory_soak -- --test-threads=1 && cargo test runtime::soak::tests -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Add typestate API tests | 1cf311da342932c39f613cc2425ccd92a8e6ada6 | `cargo test --test typestate_api -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Add task-span metadata checks | 6abfbf7b68728be022832d4cfd4d8f39c40f1d5d | `cargo test --test spawn_instrumentation -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Enforce Rust house gates | 81f5e646c52ba8dfc6a4fa44219f7b5c4a902a7b | `cargo test --test rust_house_gates_ci -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Capture failing test artifacts | 2d72a9ea967b8c63d7cb0f189aa0460d98267334 | `cargo test --test rust_house_gates_ci -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Add profile-specific capacity config | 2ded698633ff4718b8396f4d51a0a9228ff8f415 | `cargo test --test mailbox_capacity_profile_config -- --test-threads=1 && cargo test runtime::actor_graph::tests -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Add async-debug profile tooling | c15abb7a2a37c77657eb8afccc034c97558fb4a7 | `cargo test --test async_debug_profile_tooling -- --test-threads=1 && cargo test --test feature_profiles_doc -- --test-threads=1 && cargo check --bin grip-edge && cargo test runtime::async_debug::tests -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Author actor ownership ADR | 269d2af02baa14d83d479c9d0ab9dba81e898832 | `cargo test --test actor_ownership_adr -- --test-threads=1 && cargo test --test adr_structure -- --test-threads=1 && cargo test --test adr_authoring_guide -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Publish queue capacity table | 83787f024a87b8f00b917abaf9e14f074e4e793a | `cargo test --test queue_capacity_runbook_doc -- --test-threads=1 && cargo test --test mailbox_capacity_profile_config -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 01 | Document shutdown runbook | 33a117dab9edcbf149d28b19e5a3b53f70d561f1 | `cargo test --test shutdown_runbook_doc -- --test-threads=1 && cargo test --test shutdown_coordinator -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Implement `TransportAdapter` trait and shared event model | e3b60ef78580bed6ee6c0919b43298e9d9c2fc5f | `cargo test --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Build QUIC adapter path | 4484a701b505f50c0130e0fe0315ae4c59590533 | `cargo test --test quic_adapter_integration -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Build WS fallback adapter path | f31fc7ad26edfc07eb3739d173eb0497a985b689 | `cargo test --test ws_adapter_integration -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Implement reconnect policy machine | d63fbd4c0aab5ed693f2beffa34081104d166dd7 | `cargo test reconnect::tests --lib -- --test-threads=1 && cargo test --test reconnect_storm_smoke -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Integrate persistence write actor | 2a5715ed6089a21c6b2161c17bb9115a57a7757d | `cargo test --test persistence_write_actor -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Implement replay chunk streaming | e4419cdb049014f78cb615b9b877d2696cb5b73c | `cargo test --test replay_chunk_streaming -- --test-threads=1 && cargo test --test persistence_write_actor -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Add overload response mapping | e8c99dd6ffd4ee0e463cc1c3ac823811397e42db | `cargo test --test overload_response_mapping -- --test-threads=1 && cargo test --test ingress_routing -- --test-threads=1 && cargo test --test replay_chunk_streaming -- --test-threads=1 && cargo test --test persistence_write_actor -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Add transport buffer pool | c25df6b9fdcea3865fcf781c06dd35654ce68286 | `cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_buffer_pool_doc --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Implement `rkyv` metadata schema | c490097d014e6d685a174e559185397a99d69b40 | `cargo test --test rkyv_metadata_schema --test data_plane_metadata_schema_doc -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Enforce spawn instrumentation helper | ca9c28c6a23d0a521718e1d55895d4e3ecda0a2f | `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Conformance suite for adapter parity | 62f8e154d106327608df5891f117343e1c71c959 | `cargo test --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Packet-loss chaos tests | facd0dbc209806f1191cdce6672a4d63626ac721 | `cargo test --test packet_loss_chaos --test packet_loss_chaos_doc -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Reconnect-storm tests | 1a9a192fc3acc35ac1fd0016d60ab213aac14080 | `cargo test --test reconnect_storm_multi_client --test reconnect_storm_multi_client_doc --test reconnect_storm_smoke -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Persistence crash-recovery tests | 9d842acd36d5ccd702fad40e67fcf47b12fb6e2a | `cargo test --test persistence_crash_recovery --test persistence_crash_recovery_doc --test persistence_write_actor --test replay_chunk_streaming -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Replay memory bounds tests | e6c0cec333ed523d311e1404e91c3fc9c2856b35 | `cargo test --test replay_memory_bounds --test replay_memory_bounds_doc --test replay_chunk_streaming -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Buffer reuse soak test | c5c34cbf5d777772455bd090ff98d4a4246ed967 | `cargo test --test buffer_reuse_soak --test buffer_reuse_soak_doc --test transport_adapter_conformance_compile -- --test-threads=1 && cargo test --test quic_adapter_integration --test ws_adapter_integration -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | `rkyv` validation fuzz tests | 1574f9a3cf1706523ce4786e22f059b7a172302c | `cargo test --test rkyv_metadata_schema --test rkyv_validation_fuzz --test rkyv_validation_fuzz_doc --test data_plane_metadata_schema_doc -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Add transport profile configs | d996dc6ccacd5cef7ef03c136598ffa238c3c3b8 | `cargo test --test transport_profile_config --test transport_profile_config_doc --test quic_adapter_integration --test ws_adapter_integration --test transport_buffer_pool_doc --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Wire transport/persistence metrics exporters | f8317fed8cdb5ff104c383c9c327deb2ab0f7769 | `cargo test --test transport_persistence_metrics_exporter --test transport_persistence_metrics_exporter_doc --test persistence_write_actor --test replay_chunk_streaming --test quic_adapter_integration --test ws_adapter_integration --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Add nightly chaos jobs | 6ed052e8b1fb6841ba617e7d0361c46c7f3d19ef | `cargo test --test phase02_chaos_jobs_ci --test phase02_chaos_jobs_doc --test packet_loss_chaos --test reconnect_storm_multi_client -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Add async-debug profile wiring | 337b7d3080b6dd0220dc0a35c9cf7099e6d4109e | `cargo test --test phase02_async_debug_profile_tooling --test async_debug_profile_tooling -- --test-threads=1 && cargo check --bin phase02-async-debug-smoke --bin grip-edge` (pass) |
| 2026-02-13 | Phase 02 | Write parity contract document | 722d424a110c073aa3f9de38e8f0e965812336ec | `cargo test --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile -- --test-threads=1` (pass) |
| 2026-02-13 | Phase 02 | Publish persistence queue/backpressure table | 0efa636d68317206ba8124ed1bd29621fdbc5b87 | `cargo test --test persistence_queue_backpressure_table_doc --test persistence_write_actor --test overload_response_mapping -- --test-threads=1` (pass) |
