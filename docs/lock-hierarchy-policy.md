# Lock Hierarchy Policy (Phase 01)

This policy defines the explicit lock ordering contract for runtime exceptions where actor ownership is not sufficient.

## Lock Order

Global lock acquisition order:

`ConfigState -> SessionIndex -> StreamIndex -> PersistenceIndex -> IntrospectionIndex`

Reverse acquisition order is forbidden.

## Rules

1. Prefer actor ownership and message passing over shared mutable lock state.
2. If lock usage is unavoidable, acquire in global order only.
3. No lock is held across `.await`.
4. Lock scopes stay minimal and cannot include blocking I/O.
5. New lock-bearing code paths must document why actor ownership could not model the path.

## Allowed Pattern

```rust
let snapshot = {
    let guard = session_index.read().await;
    guard.lookup(session_id).cloned()
}; // guard is dropped before await

persist_snapshot(snapshot).await?;
```

## Forbidden Pattern

```rust
let guard = session_index.read().await;
persist_snapshot(guard.lookup(session_id)).await?; // lock held across await
```

## References

- `docs/adr/0006-actor-ownership-and-locking-rules.md`
- `docs/phase01-actor-ownership-capacity-architecture.md`
