# Shared runtime interface contract

This contract is the Phase 1 handoff required before parallel Phase 2/3 work.
It follows PLE serve protocol v1 (`docs/protocol.md`, checked 2026-12-31).

## Evaluator transport

- The server binds `0.0.0.0:$PORT`; each evaluator WebSocket carries one task.
- The first text frame is a `task` object with `protocol: 1`, `session`, `instruction`, `workdir`, `limits`, and `mcp_servers`.
- Evaluator requests are JSON objects with a unique non-empty string `id` (max 128 UTF-8 characters). Results are `{"type":"result","id":..., ...}` and may arrive out of order.
- Supported requests are `exec`, `read_file`, `write_file`, and `http`. Their operation fields and result fields are passed through as JSON at this layer; tool adapters own operation-specific decoding.
- At most eight evaluator requests may be in flight. Text frames are limited to 16 MiB. The server disables WebSocket keepalive pings.
- `cancel` stops session work; `done` and `error` are one-way terminal messages. Disconnect fails all pending requests and ends the task.

## Agent boundary

The agent adapter receives an owned `TaskFrame`, a cloneable `ProtocolClient`, and a cancellation signal. It returns either a final response or a categorized failure. Agent code must use only `ProtocolClient::request` for task operations. JCode-specific types stay inside `agent::jcode`; protocol and tool modules must not import them.

The initial Phase 3 smoke agent issues one `exec` request and reports the evaluator result. It is intentionally model-free and will be replaced behind the boundary in Phase 5. Tool schemas and operation-specific types belong to Phase 4.

## Errors and retry policy

- Invalid task frame, unsupported protocol, transport close, serialization failure, and cancellation are terminal for that task.
- An evaluator result with `ok: false`, a nonzero `exec.exit_code`, or `timed_out: true` is an operation result, not a transport failure; the agent/tool layer decides whether retry is useful.
- A locally elapsed request timeout removes its pending ID and returns an error. It is not automatically retried because the evaluator may still be finishing the operation.
- Unknown or late result IDs are ignored. IDs are monotonically allocated per connection and never reused.

## Mock strategy and ownership

Protocol tests should use a local fake WebSocket evaluator that sends task frames, returns deliberately reordered result IDs, and can send cancel/disconnect frames. Phase 3 owns `src/ple/*`, `src/main.rs`, and this contract. Phase 2 owns its prototype and `src/agent/*` until an explicit integration change is coordinated. Shared changes to Cargo.toml must be reviewed during integration.

## Current implementation status

The Phase 3 protocol implementation and controlled smoke validation are complete. Six Rust unit tests cover frame parsing, request correlation, timeout, cancellation, and disconnect behavior. The official PLE kit smoke check and Linux `amd64` build remain packaging/integration checks for later phases.
