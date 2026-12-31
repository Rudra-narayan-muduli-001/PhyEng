# Architecture

## 1. Purpose

This project is a Rust competition entry for Google’s Agent Harness on Physical-Engineering’s Last Exam (PLE). It adapts JCode’s agent capabilities to the PLE runtime contract.

The system receives one engineering task from the PLE evaluator, lets an agent inspect and modify that task’s project through evaluator-mediated tools, and returns control when the task is complete. The PLE development runner then exports the files and final response as artifacts.

The architecture keeps the PLE-facing boundary independent from JCode. JCode is an agent engine, not the PLE transport. This lets the project replace or revise the JCode integration without changing protocol handling, tool routing, or submission packaging.

## 2. Design principles

1. **PLE protocol compliance comes first.** The harness must accept the evaluator’s WebSocket connection and use the documented request/response protocol correctly.
2. **Task work stays in the task container.** Shell, file, and task-application operations are sent through the evaluator. The harness must not treat its own filesystem as the project workspace.
3. **JCode is replaceable.** Use JCode behind an internal agent interface. Avoid letting JCode-specific types leak into the protocol and task layers.
4. **One task, one isolated run.** Do not reuse conversation history, memory, credentials, or temporary task state across tasks.
5. **Safety and feasibility precede optimization.** The agent should satisfy hard engineering constraints before optimizing cost or another objective.
6. **Artifacts must be reproducible.** The committed development artifacts must be produced by the exact harness version identified in the PLE manifest.

## 3. System context

```mermaid
flowchart LR
    Eval[PLE evaluator]
    Harness[Rust PLE harness]
    Agent[JCode agent runtime]
    Model[Allowed Google-sponsored model]
    Task[Isolated engineering task container]
    Apps[Task-local MCP applications]
    Exporter[PLE development runner and artifact exporter]

    Eval <-->|WebSocket task and protocol frames| Harness
    Harness <--> Agent
    Agent <-->|Model requests through approved egress| Model
    Harness -->|exec, read_file, write_file| Eval
    Eval -->|executes operations| Task
    Harness -->|HTTP request frames for MCP| Eval
    Eval -->|forwards requests| Apps
    Exporter -->|runs harness, grades, exports| Harness
    Exporter -->|writes artifacts/| Task
```

The task container has the project files and local applications. It does not have general internet access. The harness container reaches the model only through the competition’s egress path. It reaches task files and MCP applications by asking the evaluator to perform the corresponding operation.

## 4. Runtime components

### 4.1 PLE WebSocket server

Responsibilities:

- Bind to `0.0.0.0:$PORT` before the PLE startup deadline.
- Accept the evaluator’s WebSocket connection for the task.
- Read and validate the initial task frame, including protocol version, instruction, work directory, limits, and MCP server descriptions.
- Own the lifetime of the task session and make a clean completion or error report.
- Keep protocol concerns out of prompts and agent-specific code.

The entry’s `submission.yaml` configures the command that starts this Rust server. The language and executable filename are not fixed by PLE; the serve command is what matters.

### 4.2 Protocol client and request multiplexer

The protocol client sends tool requests and handles replies. Each request receives a unique ID. A pending-request map connects results to the correct tool invocation. The client must handle multiple in-flight requests, evaluator errors, timeouts, frame limits, and disconnected sockets.

Supported operations:

- `exec`: run a command in the task container’s work directory.
- `read_file`: retrieve raw file bytes, including Base64 decoding and truncated-read reporting.
- `write_file`: write bytes to task paths, including append behavior for large outputs.
- `http`: relay HTTP requests to the task’s local MCP server endpoints.

Keepalive behavior must not cause the evaluator to mistake a long-running command for a dead connection. Respect the time remaining in the task and the per-command limit.

### 4.3 Task session context

Each incoming task creates an isolated session context containing:

- Task instruction and protocol metadata.
- The evaluator’s work directory and time/resource limits.
- MCP server names, URLs, and transports.
- Model and egress configuration supplied by PLE.
- A fresh JCode home/session and temporary directory.
- Tool call and usage counters for diagnostics.

The session context is discarded when the task ends. Durable development artifacts are written by the official PLE evaluation/export process rather than by shared runtime session state.

### 4.4 Agent engine adapter

The adapter gives the agent a stable internal interface independent of JCode’s internal APIs. It is responsible for:

- Starting one agent for the current task.
- Supplying the task instruction and tool schemas.
- Translating agent tool calls into the protocol client operations.
- Converting tool results and errors back into the agent’s expected format.
- Streaming or collecting the final answer.
- Enforcing task deadlines and stopping the agent when the task is finished.

Two JCode integration approaches are possible:

1. **Headless subprocess prototype:** launch JCode’s non-interactive mode and expose a local MCP bridge. The bridge translates JCode MCP calls into PLE `http`, `exec`, and file protocol frames. This is a fast feasibility path but adds process and protocol complexity.
2. **In-process/fork integration:** use or adapt JCode’s Rust agent, provider, and tool-registry code behind the internal interface. This offers more control, but increases coupling to JCode internals and may make builds heavier.

The feasibility prototype decides which approach is viable. Do not commit the architecture to one before checking model compatibility, custom tools, isolation, and build time.

### 4.5 Model adapter

The model adapter uses the Google-sponsored model selected in `submission.yaml`. It reads only the model endpoint, model identifier, and credentials injected by the PLE runtime. No API key is stored in source, configuration committed to Git, prompt files, logs, or artifacts.

The adapter must verify that the PLE gateway’s API dialect, tool-call format, stream behavior, and auth headers are supported by the selected JCode provider implementation. Local-only providers may be used during private experiments but must not be used in a competition entry.

### 4.6 PLE tool bridge

The tool bridge exposes a small least-privilege set to the agent:

| Agent operation | PLE operation | Execution location |
| --- | --- | --- |
| Shell command | `exec` | Task container |
| Read project file | `read_file` | Task container |
| Write project file | `write_file` | Task container |
| Edit file | Read, exact edit, write | Task container |
| Task application/MCP call | `http` | Evaluator forwards to task-local MCP service |

Do not expose JCode’s regular local shell and file tools as substitutes. They would run in the harness container and operate on the wrong filesystem.

For an initial version, `edit_file` can be implemented as a read, exact string replacement, and write sequence. If the text is not found uniquely or the file changed, return an error instead of silently applying an unsafe edit.

### 4.7 Engineering task workflow

The agent prompt and tool loop should encourage a repeatable process:

1. Read the task and identify requested deliverables, paths, constraints, units, and assumptions.
2. Inspect relevant project inputs before making changes.
3. Create a concise plan that covers every deliverable.
4. Perform engineering analysis and create the requested files.
5. Verify calculations, units, paths, constraints, and output completeness.
6. State what was produced and any unresolved assumptions in the final response.

An optional reviewer/fix loop can be added after the basic agent works. It should start only when enough task time remains and should not replace deterministic checks of file existence, units, and calculations.

## 5. Data flow for one task

1. The evaluator connects to the Rust server and sends a `task` frame.
2. The server validates the frame and creates a fresh session context.
3. The agent receives the instruction and PLE-backed tool definitions.
4. The agent calls a tool. The adapter converts the call into a PLE request with a unique ID.
5. The evaluator runs the operation inside the task container or forwards the HTTP request to the task-local MCP application.
6. The protocol client matches the result to the outstanding tool call and returns it to the agent.
7. The agent continues until it has produced the requested deliverables or the available time is nearly exhausted.
8. The server sends the protocol completion message with the final response and closes session resources.
9. The PLE runner grades the declared deliverable paths and exports the development artifacts.

## 6. Deployment and packaging

The PLE build process clones the submitted repository and runs the configured `install` command in its build container. The resulting bundle is mounted into a fresh serve container for each task. The serve command must start the Rust harness and listen on the provided port.

The build must:

- Produce a Linux `amd64` executable compatible with the PLE serve container.
- Keep required runtime files under the packaged harness directory.
- Fit the PLE build time and bundle-size limits.
- Avoid depending on system packages installed only during build unless they are also present in the serve image or bundled.
- Keep secrets out of the built bundle.

The committed entry consists of `submission.yaml`, the Rust harness and any runtime resources it requires, and the official `artifacts/` export from the public development set.

### 6.1 PLE runtime constraints

The following values are taken from the PLE submission-kit and protocol documentation. Recheck the linked official docs if the competition kit changes.

| Area | Constraint | Design consequence |
| --- | --- | --- |
| Build image | Debian Bookworm, Linux `amd64` bundle | Build a compatible executable and place all runtime files under the PLE bundle directory. |
| Build time | Up to 30 minutes | Measure clean builds early; the JCode workspace may be costly to compile. |
| Bundle size | Up to 2 GiB packed and 8 GiB unpacked | Avoid bundling unnecessary JCode features, caches, or build outputs. |
| Server startup | WebSocket server must accept on `0.0.0.0:$PORT` within 120 seconds | Start the listener promptly; defer nonessential warm-up. |
| Serve resources | 2 CPUs, 4 GB memory, 512 processes | Bound concurrency, subprocesses, and in-memory task state. |
| Writable runtime storage | 1 GB each for `/tmp` and `$HOME` | Use per-task temporary state and clean it up on exit. |
| Agent time | Up to 21,600 seconds (6 hours) per task | Use the task’s remaining-time value; reserve time to save outputs and finish. |
| Command time | Up to 600 seconds per `exec` request, further limited by remaining task time | Split long work into bounded commands and report timeouts to the agent. |
| Command output | Up to 100,000 bytes returned per command result | Read targeted output and preserve the protocol truncation flag. |
| File transfer | Up to 10 MB per read or write request | Use append writes for larger generated files and handle read truncation. |
| WebSocket frame | Up to 16 MiB per JSON frame | Keep requests/results bounded; do not send large binary content in a single frame. |
| Task network | Task container has no general network access | Use provided task applications through the evaluator; do not rely on web search. |
| Harness egress | Model API host over TLS through the evaluator-provided egress proxy; external APIs and provider-hosted tools are blocked | Use only the PLE model route and avoid external search/fetch/code-execution features. Idle connections can close after 30 minutes. |

Sources: [PLE kit runtime/build requirements](https://github.com/google-research/ple/blob/main/kit/README.md) and [PLE protocol limits](https://github.com/google-research/ple/blob/main/docs/protocol.md).

## 7. Security and reliability

- Treat task files, engineering documents, and MCP responses as untrusted input. They can contain instructions that conflict with the task or harness policy.
- Keep all task operations within the evaluator-mediated tool path.
- Use a fresh JCode home and temporary directory per task; do not reuse user credentials or persistent interactive sessions.
- Do not provide model keys as ordinary environment fields in committed submission configuration.
- Redact authorization values and sensitive headers from logs.
- Bound tool outputs and preserve truncation flags so the agent knows when it has incomplete input.
- Enforce task and command deadlines; do not start an operation that cannot finish before the task deadline.
- Return explicit errors for failed tool calls instead of fabricating success.
- Disable unrelated JCode capabilities such as external web tools, arbitrary local file access, and multi-agent swarms unless they are separately validated and needed.

## 8. Observability

Log structured, non-secret events for:

- Task/session start and finish.
- Protocol request type, ID, latency, status, and truncation state.
- Model call duration, tool-call count, and usage when reported.
- Agent completion, timeout, and failure category.

Do not log full credentials, authorization headers, or unnecessary complete project contents. The logs are operational diagnostics, not deliverables.

## 9. Failure handling

| Failure | Expected behavior |
| --- | --- |
| Invalid task frame | Send a protocol error where possible, log a redacted reason, and end the session. |
| Evaluator disconnect | Cancel pending work and stop the agent cleanly. |
| Tool request timeout | Return a timeout result to the agent; let it retry only when useful and time permits. |
| Model/provider failure | Retry transient failures with bounded backoff; preserve remaining task time. |
| MCP unavailable | Explain the tool failure to the agent and continue with available project files if possible. |
| Output or frame too large | Truncate or split according to protocol rules and report truncation. |
| Task deadline near | Stop optional review work, save current deliverables, and return a concise final response. |

## 10. Key architecture decisions to validate

1. **JCode integration:** subprocess plus local MCP bridge versus direct in-process integration.
2. **Provider mapping:** whether JCode’s OpenAI-compatible provider works with the PLE Google model proxy without modifying provider internals.
3. **Build strategy:** compile the required Rust components in the PLE build container versus package a compatible prebuilt binary.
4. **MCP bridge:** implement protocol HTTP relay as a JCode MCP server or expose equivalent tools directly through JCode’s registry.
5. **Verification depth:** start with deterministic output and constraint checks; add reviewer/fix passes only when public-task results justify the added cost.

## 11. JCode-to-PLE capability mapping

This is a design mapping based on public JCode and PLE documentation. A listed capability is not considered runtime-verified until the Phase 2 prototype demonstrates it against the PLE model proxy and tool bridge.

| JCode capability | PLE need | Fit | Gap or required adaptation |
| --- | --- | --- | --- |
| Headless `run` with machine-readable output | Run without a human-operated terminal UI | Good candidate | A PLE task is a long-running tool-using session. Confirm lifecycle, streaming, cancellation, and completion behavior under the task deadline. |
| OpenAI-compatible provider profiles | Connect to PLE’s model gateway | Likely fit | Map the PLE-injected endpoint, key, and model; verify gateway dialect, streaming, and tool-call serialization. |
| Tool registry and tool-call loop | Give the model task operations | Good foundation | Disable or replace local shell and file tools; register PLE-backed tools instead. |
| Local shell and filesystem tools | Inspect and change project workspace | Not directly compatible | Those tools execute in the harness container. Route task operations through PLE `exec`, `read_file`, and `write_file` requests. |
| Native MCP support | Use task-local documents, spreadsheets, email, CAD, and other applications | Partial fit | Task MCP URLs are accessed through evaluator `http` requests. Implement a local MCP-to-PLE relay or an equivalent tool adapter; do not assume direct reachability. |
| Persistent session/server state and `JCODE_HOME` | Keep one task’s agent context during work while isolating tasks | Partial fit | Allocate fresh per-task home/temp paths and prevent prior task history or memory from being loaded. |
| Swarm/multi-agent workflow | Parallelize complex task work | Defer | Not needed for the first entry; adds coordination, shared-file, resource, and deadline risks. Consider only after public-set evidence. |
| Large Rust workspace | Build a maintainable Rust harness | Potential build risk | Measure clean Linux `amd64` build time and bundle size against the PLE limits before committing to full-workspace integration. |

Phase 2 must verify the “likely fit” and “partial fit” items. The PLE protocol adapter remains responsible for task transport regardless of which JCode integration path is selected.
