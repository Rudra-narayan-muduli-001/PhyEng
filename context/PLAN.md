# Development Plan

## 1. Intended outcome

Build and submit a reliable Rust PLE agent harness based on JCode. The finished product will:

- Start as the server command configured in `submission.yaml`.
- Speak the PLE WebSocket protocol and handle each task in a fresh session.
- Use a competition-approved Google-sponsored model through PLE’s injected model configuration.
- Route shell, file, and task-MCP operations through the PLE evaluator to the correct task container.
- Use JCode’s headless agent capabilities without depending on the interactive TUI.
- Create complete engineering deliverables, verify them, and return a truthful final response.
- Include the exact `artifacts/` generated from the public development tasks by the final harness revision.

The project begins with a compatibility spike and ends with a validated, committed submission. It does not begin by porting or rebuilding all of JCode.

## 2. Development strategy

Work from the outer contract inward, while splitting implementation into two tracks after the shared interface is agreed:

1. Learn the PLE contract and freeze the interfaces both developers will implement against.
2. In parallel, prove JCode compatibility and build the protocol server.
3. In parallel, implement the remote tool bridge and the JCode agent/model adapter against the frozen interfaces or mocks.
4. Merge the tracks and complete end-to-end integration.
5. Validate packaging and runtime behavior.
6. Run public tasks and improve based on observed failure patterns.
7. Freeze the final harness, regenerate artifacts, validate, and submit.

Every phase has an exit gate. If a JCode integration assumption fails, revise the integration design before spending time on downstream features.

## 2.1 Two-developer parallel workflow

Parallel work is safe only after Phase 1 and a short interface handoff. Developer A should publish one shared integration commit containing the Rust workspace skeleton, request/response types, and trait contracts. The developers confirm the contract, then use separate branches and non-overlapping modules:

| Track | Developer | Phases/goals | Responsibilities |
| --- | --- | --- | --- |
| Runtime and task tools | Developer A | Phase 3 and Phase 4 | Implement the PLE WebSocket/protocol client, request correlation, remote exec/file tools, and MCP HTTP relay |
| JCode and model | Developer B | Phase 2 and Phase 5 | Run the JCode feasibility prototype and implement the provider adapter, agent integration, prompts, and session setup |
| Integration | Developer A as main developer | Phase 6 onward | Coordinate shared configuration, merge branches, run full-kit validation and development runs, and prepare the release commit |

The two developers may run Phase 2 and Phase 3 concurrently once the protocol and agent interfaces are documented. Phase 4 and Phase 5 may also proceed concurrently if each uses the frozen contracts or mocks instead of editing the other track’s modules. Phase 6 can prepare the build and submission wiring against a stub executable, but the final build check requires the merged binary.

Do not have both developers edit the root manifest, entry point, `submission.yaml`, shared protocol types, or the same module at once. Developer A coordinates changes to shared files and merges each branch after its phase exit gate passes. Keep each branch buildable against the agreed contract; integration changes go through a small interface update reviewed by both developers.

## 2.2 Merge contract

Before parallel implementation starts, agree on:

- The request/response types and PLE operation semantics.
- The agent interface: task input, tool definitions, tool results, deadline, final response, and cancellation.
- Which branch changes each module and which changes need coordination.
- Error categories and whether each error can be retried.
- How fake protocol and fake agent implementations are used while the other track is incomplete.
- The integration branch and merge order: protocol/types first, agent adapter second, end-to-end wiring last.

If a contract must change, stop dependent work, update the relevant plan/architecture documentation with the user’s direction, and notify both developers before either branch continues.

## 3. Phase-by-phase development sequence

### Phase 1 — Requirements and Architecture

**Start:** Use the PLE project’s protocol, kit, model, rules, and artifact docs as the contract. Record runtime limits and task operations. Compare JCode’s provider and tool abstractions against those requirements.

**Work:** Confirm which entry files are required, how `submission.yaml` launches the program, what the evaluator sends, what operations it accepts, and how artifacts are exported. Create module boundaries for protocol, task sessions, agent integration, model access, tools, and logging.

**Exit gate:** Architecture and product requirements are written, JCode capabilities and PLE constraints are mapped, and JCode unknowns have prototype plans. Before parallel implementation begins, Developer A publishes the shared interface contract described in section 2.1.

### Phase 2 — JCode Compatibility Prototype

**Parallel owner:** Developer B. This phase can run alongside Phase 3 after Phase 1 and the shared interface handoff are complete.

**Start:** Use the smallest headless JCode path and one PLE-compatible model configuration. Keep the prototype isolated from the final public-task runner.

**Work:** Test a model request against the PLE model proxy, one tool-call round trip, custom tool registration, headless final output, fresh session state, and an `amd64` release build. Compare subprocess plus MCP bridge with in-process integration only where the simple route fails.

**Exit gate:** Select an integration approach based on a working tool round trip and known build cost. If neither integration path supports PLE tools and model configuration, stop and reassess the JCode base before implementing the rest.

### Phase 3 — Rust PLE WebSocket Server

**Parallel owner:** Developer A. Implement against the frozen protocol contract; do not wait for JCode integration.

**Start:** Implement the PLE server and protocol client without involving the model. Use a mock agent or controlled protocol flow to isolate wire-level issues.

**Work:** Bind to `$PORT`, accept the evaluator, parse the task message, validate protocol version, issue uniquely identified requests, match results, and handle connection closure and errors. Support deadlines, byte limits, truncation, and safe cancellation.

**Exit gate:** The harness starts within the PLE limit and completes a smoke task using protocol operations.

### Phase 4 — Remote Task Tools and MCP Bridge

**Parallel owner:** Developer A, after the protocol request API is agreed. This can run alongside Phase 5 using a fake agent adapter.

**Start:** Define the agent-facing tool schema around PLE operations. Keep tool execution in a dedicated module that only knows the protocol client.

**Work:** Add `exec`, `read_file`, and `write_file`. Implement safe exact-edit behavior if needed. Add the `http` relay for MCP, including headers/body encoding, response decoding, size checks, and errors. Ensure every operation targets the task environment through the evaluator.

**Exit gate:** The agent tool adapter can inspect, modify, and read back a smoke-task file. The PLE MCP check can call a task application when one is supplied.

### Phase 5 — JCode Agent and Model Integration

**Parallel owner:** Developer B, after Phase 2 chooses the integration path. Implement against the frozen agent/tool interfaces and a mock PLE tool service.

**Start:** Connect the chosen JCode integration to the protocol-backed tool interface, not to local task tools.

**Work:** Supply task instruction and deadline to a fresh agent. Map JCode tool calls to PLE tool operations. Configure the allowed model using PLE-injected settings. Add bounded retries, context handling, and task-finalization behavior. Ensure tool results are returned in JCode’s expected format.

**Exit gate:** One complete engineering task can be run headlessly: model calls, remote file/tool use, deliverable creation, and final response all succeed.

### Phase 6 — Container Build and Submission Configuration

**Owner:** Integrator. Build configuration and the `submission.yaml` serve command may be drafted against a stub executable while Phases 3–5 are in progress. Final packaging acceptance happens only after merge.

**Start:** Package the executable and runtime resources for the PLE builder and serve containers.

**Work:** Write `submission.yaml`, build the Rust executable for Linux `amd64`, confirm required runtime resources are included under the bundle, and verify all environment variables and model credentials remain injected rather than committed. Measure build time, bundle size, startup time, and memory.

**Exit gate:** The PLE kit can build and start the entry within its limits, with the selected allowed model.

### Phase 7 — Smoke Checks and Protocol Validation

**Owner:** Both developers plus integrator, after the parallel branches are merged. This is the first full-system integration gate.

**Start:** Run the project readiness check before a full development-set run.

**Work:** Resolve model connectivity, smoke-task, protocol, MCP, startup, artifact-review, and secret-scan issues. Exercise invalid frames, timeouts, truncated tool output, and evaluator disconnection in controlled local checks.

**Exit gate:** The readiness command passes, and the entry can complete representative tool operations without protocol corruption or state leakage.

### Phase 8 — Public Development-Set Runs

**Owner:** Integrator, after Phase 7 passes. Developers can investigate categorized failures in parallel, but each fix must land through the shared integration branch.

**Start:** Run the official PLE development evaluator on the 29 public tasks with the exact harness revision intended for analysis.

**Work:** Capture scores, final messages, generated files, task timing, tool errors, and model usage where available. Avoid editing generated artifacts by hand. Keep runs reproducible and record which harness revision generated each run.

**Exit gate:** A complete public run has finished or every failed task has a categorized infrastructure reason and a rerun plan.

### Phase 9 — Failure Analysis and Iteration

**Owner:** Shared. Assign non-overlapping failure categories/modules to each developer; the integrator owns final selection and full rerun.

**Start:** Analyze the results by failure category rather than changing prompts based on isolated anecdotes.

**Work:** Classify misses: protocol failure, missing output, wrong path, incomplete task coverage, calculation/unit error, hard constraint violation, poor explanation, model/provider failure, MCP/tool failure, timeout, or context issue. Fix the most frequent and highest-impact causes. Rerun the relevant tasks, then rerun the full dev set for a candidate final version.

**Exit gate:** The candidate harness is stable, public-set failures are understood, and the final architecture and model choice are justified by measured results.

### Phase 10 — Artifact Validation and Submission

**Owner:** Integrator with review from both developers. Freeze code before the final artifact run.

**Start:** Freeze the candidate harness and run the full public set one final time.

**Work:** Export artifacts, inspect the outputs, run artifact checks and the full readiness check, verify that the manifest matches the harness, and scan for accidental secrets. Commit the harness and artifacts together, push the commit, and submit that commit through Kaggle.

**Exit gate:** The submission is a single reviewable GitHub commit with the matching public-task artifacts and a successful PLE readiness result.

## 4. How the final product should look

The final repository should be a focused competition entry, not an unmodified JCode checkout. It should contain:

- PLE-compatible `submission.yaml` with an allowed `google-cloud/<id>` model.
- A Rust executable source/build setup that produces the configured server.
- A PLE WebSocket server and request multiplexer.
- A JCode agent integration behind a small internal interface.
- PLE-backed remote tools for command, file, and MCP operations.
- Task prompts/configuration and operational documentation needed by the runtime.
- The official `artifacts/` export from the final public development-set run.

At runtime, the evaluator should be able to start the server, send one task, receive the expected protocol messages, and have all task operations occur through the evaluator. A developer should be able to run the PLE checks and reproduce the development artifacts from the submitted harness revision.

## 5. Decision gates and fallback paths

### Gate A: Model endpoint compatibility

If JCode’s provider cannot use the PLE gateway correctly, implement a narrow provider adapter using the PLE-injected endpoint and credentials. Do not silently fall back to a personal model provider.

### Gate B: Tool injection

If the headless JCode CLI cannot expose the needed custom tools reliably, use an in-process JCode tool registry integration or a local MCP bridge. Do not let the agent operate on the harness container’s local task files.

### Gate C: Build budget

If compiling the full JCode workspace exceeds PLE limits, identify the smallest necessary JCode components or use a smaller Rust agent loop with compatible provider/tool interfaces. Keep the PLE protocol layer unchanged.

### Gate D: Score improvement

Only add reviewer agents, multi-agent swarms, or elaborate planning when development-set evidence shows a net improvement after accounting for timeout rate, model cost, and reliability.

## 6. Definition of done

The project is complete when:

- The PLE kit accepts and runs the entry.
- The allowed model connection works with runtime-injected credentials.
- All task operations use the evaluator-mediated protocol.
- MCP tasks are supported through the relay.
- A full public development run exports valid artifacts.
- Artifact and readiness checks pass for the final harness commit.
- The harness and artifacts are committed together and the commit is submitted on Kaggle.
