# Development Phases

Goals remain unchecked until their acceptance condition has been met and recorded. Phase 1 progress is updated below based on the documents and scaffold currently present.

## Parallel development model

After Phase 1, two developers can work in parallel on separate branches:

- **Developer A — Runtime and tools:** Phases 3 and 4.
- **Developer B — JCode and model:** Phases 2 and 5.
- **Integrator — Shared entry and merges:** owns root entry/configuration, Phase 6 final packaging, and integration from Phase 7 onward.

Phase 2 and Phase 3 can start together after Phase 1 freezes the shared interfaces. Phase 4 and Phase 5 can proceed together against those same interfaces or mocks. Phase 6 may prepare a build using a stub executable, but its final acceptance waits for merged code. Phases 7 and 8 require an integrated harness. Phase 9 can split failure categories between developers, with one integrator controlling merges and the final full run. Phase 10 is a coordinated release task.

Before splitting branches, document the protocol request/response types, agent interface, errors, cancellation behavior, and mock strategy. Avoid simultaneous edits to the same files. Merge protocol/types first, agent/tool implementations next, and the end-to-end wiring last.

## Phase 1 — Requirements and Architecture

**Purpose:** Establish the PLE contract and a modular design before implementation.

- [x] **1.1** Read and summarize the PLE submission, protocol, model, scoring, and artifact requirements.
- [x] **1.2** Record runtime constraints: startup deadline, task deadline, request/frame limits, container resources, build limit, and egress rules.
- [x] **1.3** Map JCode’s public provider, headless, tool-registry, MCP, and session features to PLE needs.
- [x] **1.4** Document unresolved JCode compatibility assumptions and the tests needed to settle each one.
- [x] **1.5** Define module boundaries for protocol, session, agent, provider, tools, and logging.

**Phase complete when:** Architecture and PRD agree on system boundaries and all JCode compatibility questions have a prototype plan. Before parallel implementation starts, publish the shared interface contract described in `context/PLAN.md`.

## Phase 2 — JCode Compatibility Prototype

**Purpose:** Prove the highest-risk JCode integration details before building the full harness.

**Owner:** Developer B. Can run in parallel with Phase 3 after Phase 1 is complete and the shared interface contract is published.

- [ ] **2.1** Configure a local JCode prototype to use the PLE-compatible model endpoint and runtime-style credentials.
- [ ] **2.2** Confirm one model request succeeds through the PLE model proxy using an allowed model.
- [ ] **2.3** Register or bridge one custom tool and confirm a complete model-tool-result round trip.
- [ ] **2.4** Confirm headless execution returns machine-readable final output without TUI interaction.
- [ ] **2.5** Verify a fresh JCode home/session isolates task history and temporary state.
- [ ] **2.6** Measure a release build and estimate whether the integration fits PLE build and bundle limits.
- [ ] **2.7** Select subprocess-plus-MCP-bridge or in-process/fork integration and document why.

**Phase complete when:** A minimal task can call the model and a custom tool, and the integration route has a credible packaging estimate.

## Phase 3 — Rust PLE WebSocket Server

**Purpose:** Implement the evaluator-facing protocol independently from JCode.

**Owner:** Developer A. Can run in parallel with Phase 2 using the frozen protocol/agent contract.

- [x] **3.1** Start a Rust server on `0.0.0.0:$PORT` and accept a WebSocket connection.
- [x] **3.2** Parse the initial task frame, protocol version, instruction, work directory, limits, and MCP descriptors.
- [x] **3.3** Implement unique request IDs and a pending-request map for protocol results.
- [x] **3.4** Parse `exec`, `read_file`, `write_file`, and `http` result shapes, including errors and truncation fields.
- [x] **3.5** Handle timeouts, disconnects, task completion, and cancellation without leaving child processes running.
- [x] **3.6** Add redacted structured logs for task and protocol lifecycle events.

**Validation evidence:** `cargo test --target x86_64-pc-windows-gnu` passed 6 unit tests covering task/result parsing, out-of-order concurrent correlation, timeout cleanup, active and queued cancellation, and disconnect. `cargo build --target x86_64-pc-windows-gnu` passed. A local fake evaluator smoke flow passed the valid task/`exec`/`done` exchange and the unsupported-version `error` response. Rust formatting and `git diff --check` passed. This phase uses no model or JCode. Official PLE kit and Linux `amd64` packaging checks remain in their later phases.

**Phase complete when:** The protocol server completes the PLE smoke flow without model or JCode dependencies.

## Phase 4 — Remote Task Tools and MCP Bridge

**Purpose:** Ensure all task operations run in the correct task container.

**Owner:** Developer A. Can run in parallel with Phase 5 once the tool interface is frozen; use a fake agent while needed.

- [ ] **4.1** Implement an agent-facing shell tool backed by PLE `exec` requests.
- [ ] **4.2** Implement file read and write tools with Base64, size-limit, append, and truncation handling.
- [ ] **4.3** Implement safe exact-edit behavior or explicitly omit it from the first version.
- [ ] **4.4** Implement MCP HTTP relay through PLE `http` requests using the task-provided server descriptors.
- [ ] **4.5** Confirm no task operation accidentally falls back to local harness filesystem or shell execution.
- [ ] **4.6** Return tool errors as structured results that the agent can act on.

**Phase complete when:** The agent tool layer can read/write a smoke-task file and successfully call a provided MCP tool.

## Phase 5 — JCode Agent and Model Integration

**Purpose:** Connect JCode’s headless agent workflow to PLE-backed tools and the allowed model.

**Owner:** Developer B. Can run in parallel with Phase 4 against a mock PLE tool service.

- [ ] **5.1** Implement the internal agent interface so protocol modules do not depend on JCode-specific types.
- [ ] **5.2** Start one fresh JCode agent session per PLE task.
- [ ] **5.3** Supply task instruction, work directory context, constraints, tool schemas, and remaining time.
- [ ] **5.4** Map JCode tool calls to the remote PLE tool bridge and return results correctly.
- [ ] **5.5** Connect to the allowed model using PLE-injected endpoint and credential variables.
- [ ] **5.6** Add bounded retries for transient provider failures and stop retrying when the task deadline is near.
- [ ] **5.7** Implement truthful final-response and task-completion behavior.
- [ ] **5.8** Disable unneeded local tools, external web features, persistent memory, and multi-agent spawning.

**Phase complete when:** One complete task runs headlessly from evaluator connection through model/tool use to final response.

## Phase 6 — Container Build and Submission Configuration

**Purpose:** Package the Rust harness in the format expected by the PLE kit.

**Owner:** Integrator. The build skeleton can be prepared against a stub executable in parallel; final packaging depends on the merged implementation.

- [ ] **6.1** Write a valid `submission.yaml` with a compliant entry name and allowed `google-cloud/<id>` model.
- [ ] **6.2** Configure the build command to compile or install the Linux `amd64` Rust harness into the packaged runtime directory.
- [ ] **6.3** Configure the serve command to start the harness and listen on the PLE-provided port.
- [ ] **6.4** Verify required resources are bundled and not dependent on build-only system packages.
- [ ] **6.5** Measure build duration, package size, server startup time, memory, and process use.
- [ ] **6.6** Confirm no credentials or local-only provider configuration are committed.

**Phase complete when:** PLE kit builds and starts the entry within its documented limits.

## Phase 7 — Smoke Checks and Protocol Validation

**Purpose:** Validate the complete runtime in controlled tasks before a full dev-set run.

**Owner:** Both developers and integrator after Phases 3–6 are merged. This phase is not independently completable by one branch.

- [ ] **7.1** Run the PLE kit check and resolve entry validation and build failures.
- [ ] **7.2** Pass model connectivity and tool-call checks using the allowed model.
- [ ] **7.3** Pass the smoke task with remote shell and file operations.
- [ ] **7.4** Pass the MCP task through the evaluator HTTP relay.
- [ ] **7.5** Exercise truncated output, tool timeout, provider error, malformed frame, and evaluator disconnect paths.
- [ ] **7.6** Confirm each task starts with isolated agent state and leaves no persistent subprocess behind.

**Phase complete when:** The readiness check passes and protocol failures are visible, bounded, and recoverable.

## Phase 8 — Public Development-Set Runs

**Purpose:** Measure real performance on the public development tasks.

**Owner:** Integrator after Phase 7 passes. Failure investigations can be assigned in parallel after the run.

- [ ] **8.1** Confirm gated dataset access and local evaluation environment are ready.
- [ ] **8.2** Run the official evaluator across all public development tasks.
- [ ] **8.3** Preserve generated `artifacts/` without manually editing exporter-owned files.
- [ ] **8.4** Record task scores, missing outputs, runtime, tool failures, and model usage when available.
- [ ] **8.5** Ensure the run is associated with the exact harness revision that produced it.

**Phase complete when:** A full run finishes or every incomplete task is tied to a clear infrastructure cause and rerun plan.

## Phase 9 — Failure Analysis and Iteration

**Purpose:** Improve robust task completion using measured evidence.

**Owner:** Shared. Split failure categories or modules between developers; merge through the integrator and rerun the full set on integrated candidates.

- [ ] **9.1** Categorize failures as protocol, tool, provider, timeout, missing deliverable, wrong path, calculation, unit, constraint, or communication errors.
- [ ] **9.2** Rank failure categories by frequency and score impact.
- [ ] **9.3** Fix high-impact general causes before adding task-specific behavior.
- [ ] **9.4** Compare prompt, tool, provider, and verification changes on relevant tasks.
- [ ] **9.5** Evaluate whether reviewer/fix loops or multi-agent features improve score enough to justify cost and runtime.
- [ ] **9.6** Run the full public development set on the candidate final version.
- [ ] **9.7** Freeze the selected harness version and record the reason for model/integration choices.

**Phase complete when:** The candidate is stable and remaining failures are understood rather than hidden by untracked changes.

## Phase 10 — Artifact Validation and Submission

**Purpose:** Produce a valid final entry and submit its exact revision.

**Owner:** Integrator, with review from both developers. Freeze the merged harness before generating final artifacts.

- [ ] **10.1** Run the public development set on the frozen final harness.
- [ ] **10.2** Inspect task deliverables and final messages for completeness and correctness.
- [ ] **10.3** Run artifact validation and offline artifact grading where configured.
- [ ] **10.4** Confirm the manifest matches the harness files and all artifacts are committed.
- [ ] **10.5** Run the final PLE readiness check and resolve every blocking issue.
- [ ] **10.6** Scan the repository and artifacts for secrets and unsupported model settings.
- [ ] **10.7** Commit harness and artifacts together, push the commit, and submit it on Kaggle.

**Phase complete when:** The submitted GitHub commit contains the validated harness and matching public artifacts.
