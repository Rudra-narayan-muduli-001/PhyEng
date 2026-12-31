# Product Requirements Document

## 1. Product summary

Build a Rust agent harness for the PLE Kaggle competition. The harness receives engineering tasks from the PLE evaluator, uses an allowed Google-sponsored model through JCode-based agent capabilities, operates on task files and applications through the PLE protocol, and produces the requested engineering deliverables.

This product is the **competition entry and task-solving runtime**, not a general-purpose coding assistant or an engineering design product for unsupervised real-world use.

## 2. Problem statement

PLE tasks require agents to complete multi-step engineering work across structural, civil, electrical, and mechanical disciplines. A capable model alone is insufficient: the entry must reliably inspect project data, use tools in the correct container, create files at exact required paths, satisfy constraints, and finish within task limits.

JCode offers a Rust agent foundation, but its normal local development workflow differs from PLE’s evaluator-mediated tool and model interface. The product must bridge that gap and demonstrate performance on the public development set.

## 3. Goals

- Produce a valid PLE entry implemented primarily in Rust.
- Use JCode agent capabilities where they can be integrated reliably.
- Speak the PLE WebSocket protocol correctly.
- Use the allowed competition model configuration and avoid embedding credentials.
- Let the agent inspect and modify task-container project files through evaluator requests.
- Use task-local MCP applications when a task provides them.
- Produce complete, clear, reviewable engineering deliverables.
- Improve results by analyzing scores and failures on the public development tasks.
- Commit the harness and the matching exported `artifacts/` as one submission revision.

## 4. Non-goals

- Reimplement the PLE evaluator, task containers, dataset, or graders.
- Train or fine-tune a foundation model.
- Use hidden test data or grader internals during development.
- Depend on internet search or external web tools during task execution.
- Submit a local-only or personally authenticated model configuration.
- Guarantee professional engineering certification or replace a licensed engineer.
- Add multi-agent swarms before single-agent PLE execution is reliable and beneficial.

## 5. Users and stakeholders

| Stakeholder | Need |
| --- | --- |
| Competition evaluator | A server that starts on time, speaks the protocol, and completes each task cleanly. |
| Task grader | Deliverable files at declared paths and a final response that accurately summarizes the work. |
| Project developer | A maintainable Rust codebase, clear phase gates, reproducible builds, and actionable failure logs. |
| Competition participant | A valid, reproducible entry whose public artifacts match the submitted harness. |

## 6. Functional requirements

### FR-1: Entry configuration

The entry must provide a valid `submission.yaml` with a valid name, an allowed `google-cloud/<id>` model, and commands to build/start the harness.

**Acceptance:** The PLE kit parses the configuration and runs the configured server command.

### FR-2: WebSocket server

The Rust harness must bind to `0.0.0.0:$PORT`, accept the evaluator connection before the startup deadline, read the task frame, and support the documented protocol version.

**Acceptance:** The kit smoke check can connect and exchange protocol frames with the server.

### FR-3: Request correlation

Every request requiring a response must have a unique ID. The harness must correlate out-of-order or concurrent results with the correct agent tool call.

**Acceptance:** Multiple in-flight requests return correct results to their initiating calls; malformed, duplicate, and unknown IDs are handled without corrupting session state.

### FR-4: Remote task operations

The agent must be able to execute shell commands, read files, and write files through PLE evaluator requests, not through local harness-container tools.

**Acceptance:** A smoke task can inspect a task file, write a file in the task workspace, and read it back.

### FR-5: MCP operations

When the task message includes MCP server information, the agent must be able to call the available task-local tools through an evaluator-mediated HTTP bridge.

**Acceptance:** The PLE MCP check succeeds and the agent can receive a tool result from an MCP task.

### FR-6: JCode integration

The system must use JCode’s agent capabilities through a documented, maintainable boundary. It must not rely on interactive TUI behavior during evaluation.

**Acceptance:** A headless task run can use the PLE-backed tools, receive model tool calls, and return a final answer. The chosen integration path is documented and reproducible.

### FR-7: Model access

The harness must use the PLE-injected endpoint, key, and model information for its selected allowed model. It must not store credentials in source or artifacts.

**Acceptance:** The kit model-connectivity check passes with secrets injected only by the runtime.

### FR-8: Task workflow

The agent must inspect task inputs, identify deliverables and constraints, perform the work, verify outputs, and return an accurate final response.

**Acceptance:** Public-task review shows the agent created requested outputs and did not claim completion for missing or failed deliverables.

### FR-9: Deadline and error handling

The harness must observe task and command time limits, handle transient model and tool errors, and avoid hanging after task completion or disconnection.

**Acceptance:** Timeouts and failed requests produce bounded retries or clear errors; the server terminates task work when its session ends.

### FR-10: Artifact production

The official PLE development runner must produce `artifacts/` for the public task set. The harness and generated artifacts must be committed together.

**Acceptance:** Artifact validation passes, the manifest matches the harness revision, and the final readiness check reports that the entry is ready to submit.

## 7. Non-functional requirements

### NFR-1: Runtime compatibility

The harness must build for the PLE Linux `amd64` environment and run within the serve container’s CPU, memory, process, filesystem, and startup limits.

### NFR-2: Reliability

Protocol, tool, and model failures must be visible in logs and must not silently appear as successful task completion.

### NFR-3: Isolation

Each task receives a fresh agent session and isolated temporary state. No task data or session history may be reused across tasks.

### NFR-4: Security

Secrets must not be logged or committed. Task content and MCP results are untrusted inputs. Only evaluator-mediated task operations are permitted.

### NFR-5: Maintainability

PLE protocol code, JCode integration, model-provider adaptation, task tools, and orchestration should have separate module boundaries.

### NFR-6: Reproducibility

Every artifact export must correspond to the harness digest recorded by the PLE exporter. No manual changes to generated manifest content.

## 8. Product workflow

1. The PLE evaluator starts the configured harness and opens a WebSocket.
2. The harness receives one task and creates isolated session state.
3. The JCode-based agent receives task instructions and PLE-backed tools.
4. The agent inspects inputs, produces deliverables, and verifies its work.
5. The harness returns the final response and finishes the session.
6. The PLE development runner grades the task and exports its artifacts.
7. Developers analyze results, update the harness, and rerun public tasks.

## 9. Success measures

- PLE kit build, model connectivity, smoke, and MCP checks pass.
- The harness completes every public task or clearly identifies the run failure.
- Public task score improves through evidence-based iterations.
- Deliverable completeness and hard-constraint compliance improve across iterations.
- No API key or unsupported model configuration appears in the submission.
- Final artifacts validate and match the submitted harness commit.

## 10. Dependencies and constraints

- PLE competition kit, protocol, model list, and official rules.
- Docker, `uv`, Harbor, and access to the gated public development dataset.
- Google Cloud/Vertex AI access for local calls to the Google-sponsored model proxy.
- Rust toolchain and JCode source or integration components.
- PLE build limits, task time limits, protocol message limits, and model egress restrictions.

## 11. Risks and mitigations

| Risk | Mitigation |
| --- | --- |
| JCode provider does not match PLE gateway behavior | Test one real model request and tool-call round trip before broad integration. Add a narrow provider adapter only if needed. |
| JCode local tools target the wrong container | Replace or disable local shell/file tools; route all task operations through the PLE adapter. |
| JCode MCP cannot reach task-local MCP directly | Add an evaluator-mediated HTTP relay and expose it as local MCP or registered tools. |
| Full JCode build misses PLE time or size limits | Measure early; trim features or build only required components. |
| Session history leaks across tasks | Use fresh per-task state directories and explicitly disable persistence features not required. |
| Agent produces plausible but unsafe work | Make hard constraints explicit, verify calculations and outputs, and review failures by constraint category. |
| Development score overfits to 29 public tasks | Prefer general workflow improvements and avoid task-ID-specific answers or hidden data assumptions. |

## 12. Open decisions

- Whether to integrate JCode as a subprocess with an MCP bridge or in process through its Rust components.
- Which allowed Google-sponsored model to use after public-task comparisons.
- Whether a separate reviewer/fix pass provides enough score gain to justify model cost and runtime.
- Whether to add additional deterministic engineering checks for common deliverable types.
