# Phase 2C — Mosaic Bridge v1 foundation

Base: PR #9 merge `cb85621d3cfbca3dd7f2a4a7a74d196d87845d12`. Both native adapter round trips and all seven checks passed; five other bindings remain unimplemented.

## Implemented scope
- Versioned, transport-neutral request/reply contract, broker session identity and monotonic request IDs. Unknown version/session and replays are rejected. An accepted request ID is consumed even on a routing error; no automatic retry of mutations.
- Engine discovery, attach/detach, capability checks, per-engine native document routing, bridge-owned generation-like document handles, create/open/save-new/dirty/command/preview/close. Only one document per attached engine in v1. Detach refuses live documents.
- Host-only bounded path-grant table: purpose and engine scoped, consumed on attempted native operation, revocable. Requests never carry raw paths. The host must be trusted; this is not OS isolation or authorization against filesystem races, malicious clients or engines.
- Bounded length-prefixed binary request and reply frames, explicit little-endian fields, UTF-8 limits, enum tags, exact length and trailing-data validation. Frame magic MBR1; u32 payload length excludes the length field; payload begins with magic and message kind, then u16 protocol version, u64 session and u64 request ID. Requests add engine tag then operation; replies add result tag. Documents carry session/id/engine. String/blob lengths are u32. Current code is the normative tag map. No raw native error strings in replies. PNG validation is a signature/size check, not a full safe decoder. Reply-too-large after a mutation does not imply rollback.
- In-memory wire exchange exercises the real Photo/Film adapters in their separate locked native workspaces. Router unit tests use fake endpoints to test cross-engine ownership and replay without merging the incompatible Cargo graphs. Real engines are not yet running together in one process or connected over IPC. No native source or lockfile modifications.

## Verification
Root locked CI at Rust 1.88 and 1.100; separate native Photo/Film proofs at 1.100; preserve original adapter tests; source integrity check. Native proof scripts temporarily copy Mosaic-owned code into original engine test directories then remove it. CI pending at initial commit.

## Next gates within Phase 2C
Actual isolated worker executable build/package strategy and supervised transport (local pipes or sockets), peer binding, bounded reads before allocation, timeouts/cancellation, process exit/restart and explicit unsaved-work recovery. Request IDs are broker-session local, not authentication or durable project identity. Concurrency, revision events, shared asset transport, multiple documents and remaining five adapters are not implemented. Do not claim unified editing or Live Linking yet. Distribution and licensing gates remain open.
