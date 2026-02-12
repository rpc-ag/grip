# Strategic Architecture: Project Grip
## The RPC-Native Tunneling Platform for rpc.ag

## 1. Executive Summary
Grip is not merely a "localhost tunnel"; it is the Edge Connector for the rpc.ag global mesh. While incumbents like ngrok focus on generic HTTP webhooks, Grip is engineered specifically for the high-concurrency, schema-heavy world of RPC (gRPC, JSON-RPC, ConnectRPC) and blockchain infrastructure.

It adheres to a "Zero-Config, High-Traction" philosophy:

- **Transport:** UDP/QUIC by default for performance, with seamless TCP fallback for enterprise firewalls.
- **Observability:** Automatic, schema-aware introspection of binary protocols (gRPC) without manual configuration.
- **Stability:** A strictly versioned, pre-compiled internal binary protocol (Grip Control Protocol) that guarantees backward compatibility.

## 2. Core Architecture: The "Iron Grip"
The system is composed of three primary components, all written in idiomatic Rust.

### 2.1 The Transport Layer (QUIC + MASQUE)
We abandon legacy TCP-over-TCP tunneling to eliminate Head-of-Line (HoL) blocking.

- **Primary Transport:** QUIC (via `quinn` & `h3`). This allows multiplexing thousands of streams over a single UDP connection. Packet loss on one stream (e.g., a large asset upload) does not stall RPC calls on another.
- **The Firewall Fallback:** If UDP:443 is blocked, Grip silently downgrades to WebSocket over TLS 1.3 (`tokio-tungstenite`).
- **Protocol:** We implement the IETF MASQUE standard (RFC 9298) for encapsulating traffic.

### 2.2 The Internal Protocol (GCP)
The communication between the Agent (CLI) and the Edge (Server) is governed by the Grip Control Protocol (GCP). This is **not** user-configurable. It is a stable, pre-compiled binary contract defined in the `grip-proto` crate.

- **Serialization:** `rkyv` (Zero-Copy). Unlike `serde_json` or `bincode`, `rkyv` guarantees valid data layout in memory, allowing us to read network packets without parsing/allocating.

**Schema:**

```rust
// grip-proto/src/lib.rs
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub enum ControlPacket {
    /// "I am Agent v1.2, authenticating with Token X"
    Hello { version: u16, token: String },
    /// "Open a new bi-directional stream for Request ID #99"
    StreamOpen { stream_id: u64, protocol: TunnelType },
    /// "Keep-alive / Latency check"
    Heartbeat { timestamp: u64 },
}
```

### 2.3 The "Smart" Agent (CLI)
The CLI is a "Fat Binary" containing:

- **Tunnel Engine:** The `quinn` runtime.
- **Introspection Engine:** A background service that polls localhost for `grpc.reflection.v1alpha`.
- **Embedded UI:** A React/Vite dashboard compiled into the binary via `rust-embed`.
- **TUI:** A `ratatui` based terminal interface for headless environments.

## 3. The Developer Experience (DX)
### 3.1 The "Magic" Command
The user runs one command. No flags required for basic usage.

```bash
$ grip 50051
```

What happens internally:

1. **Auth:** Checks `~/.config/rpc.ag/grip.toml` or OS Keyring for a token.
2. **Connect:** Establishes QUIC connection to `tunnel.rpc.ag`.
3. **Probe:** The Agent sends a standard HTTP/2 PRI check to `localhost:50051`.
   - If HTTP/2: It attempts to list gRPC services via Reflection.
   - If HTTP/1: It treats it as standard web traffic.
4. **Ready:** Displays: `https://dark-star.grip.rpc.ag -> localhost:50051`.

### 3.2 The "Deep" Observability
Grip differentiates itself by understanding RPCs.

- **gRPC:** If Reflection is detected, the Web UI automatically decodes binary Protobuf payloads into editable JSON.
- **JSON-RPC:** If a batch request is detected (common in Solana/Eth), the UI breaks it down into individual calls, highlighting failed sub-requests in red.

### 3.3 Zero-Copy Replay
To prevent OOM (Out of Memory) crashes on long-running sessions:

- **Storage:** All request logs are written to an embedded `redb` database (ACID, pure Rust) in a temporary directory.
- **Replay:** When a user clicks "Replay", the Agent uses `tokio::io::copy` to stream the payload from disk to the socket. RAM usage remains flat, even with 100MB payloads.

## 4. Implementation Strategy
### 4.1 Workspace Structure
We utilize a Cargo Workspace to enforce separation of concerns and compile-time guarantees.

```text
grip/
├── Cargo.toml              # Workspace root
├── grip-proto/             # SHARED: rkyv definitions, error types
├── grip-core/              # SHARED: Utility traits, config parsing
├── grip-edge/              # SERVER: The relay running on rpc.ag infra
│   └── src/main.rs         # Uses 'quinn', 'h3', 'redis' (for auth)
├── grip-cli/               # CLIENT: The tool users download
│   ├── src/tui.rs          # 'ratatui' interface
│   ├── src/proxy.rs        # Local forwarding logic
│   └── build.rs            # Embeds the UI assets
└── grip-ui/                # FRONTEND: React + Vite + Protobuf.js
```

### 4.2 Key Crate Selection
- **Async Runtime:** `tokio` (Standard).
- **QUIC:** `quinn` (Standard, used by iroh/cloud-hypervisor).
- **HTTP/3:** `h3` (Interoperability).
- **gRPC:** `tonic` (For the introspection client).
- **TUI:** `ratatui` (Modern, rich terminal UIs).
- **Storage:** `redb` (Fast, embedded, safe).
- **Self-Update:** `self_update` (Essential for keeping the binary protocol in sync).

## 5. Roadmap & Rollout
### Phase 1: The Iron Grip (Weeks 1-6)
**Objective:** Stable, high-performance piping.

- [ ] Implement `grip-proto` with `rkyv`.
- [ ] Build `grip-edge` server (QUIC + TCP fallback).
- [ ] Build `grip-cli` with basic forwarding.
- [ ] Auth integration: Verify JWTs against rpc.ag public keys.

**Milestone:** `grip 8080` works for a simple generic HTTP server.

### Phase 2: The Lens (Weeks 7-12)
**Objective:** RPC Observability.

- [ ] Build the Embedded React UI (`grip-ui`).
- [ ] Implement the tonic-reflection client in `grip-cli`.
- [ ] Implement `redb` storage for request logging.

**Milestone:** A user can see decoded gRPC requests in the local dashboard and replay them.

### Phase 3: The Mesh (Weeks 13+)
**Objective:** Productization.

- [ ] Custom Domains: `grip --domain my-api.grip.rpc.ag`.
- [ ] Team Access: "Log in with rpc.ag" (Device Flow).
- [ ] Rate Limiting: Enforce tiers at the Edge based on User ID.

**Milestone:** Public launch as part of the rpc.ag suite.

## 6. Closing Thought
By anchoring Grip to rpc.ag, we solve the hardest problem of a tunneling tool: Trust. Developers already trust rpc.ag with their blockchain infrastructure. Grip becomes the natural extension of that trust—a tool that doesn't just "tunnel" traffic, but understands it, debugs it, and accelerates it.
