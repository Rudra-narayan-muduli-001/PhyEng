# Phase 2 JCode compatibility prototype

## Current result

The compatibility adapter is now implemented in `src/agent/jcode.rs`. It uses
JCode's documented `--quiet --no-update --no-selfdev ... run --json` lifecycle,
reads `MODEL_NAME`, `OPENAI_BASE_URL`, and `OPENAI_API_KEY` only from the
runtime environment, creates a unique `JCODE_HOME` for every invocation, and
removes it on success, failure, or timeout. JSON is parsed into a typed final
result and empty or malformed output is rejected. A bounded polling loop kills
the subprocess at the request deadline. Tool schemas can be supplied at the
internal boundary, while execution remains reserved for the PLE protocol
bridge. This establishes subprocess-plus-MCP-bridge as the integration route.

The PowerShell probe accepts either `JCODE_BIN` or a `jcode` executable on PATH,
uses the same fresh-home behavior, and never prints credentials.

Validation in this workspace confirms Rust formatting, repository whitespace,
PowerShell parsing, and the probe's fail-fast behavior when JCode is absent.
`cargo test --offline` cannot resolve the locked `digest` crate from the local
cache, and network access cannot reach crates.io or GitHub.

The first probe is `scripts/phase2-jcode-probe.ps1`. It launches JCode's documented non-interactive `run --json` command with `--quiet --no-update --no-selfdev`, selects the model named by `MODEL_NAME`, and puts JCode state under a new temporary `JCODE_HOME` for each run. It reads `OPENAI_API_KEY`, and uses `OPENAI_BASE_URL` when set. Otherwise the probe defaults to Google's OpenAI-compatible Gemini endpoint, `https://generativelanguage.googleapis.com/v1beta/openai/`. It does not print the key or echo malformed output.

The requested implementation direction is to work from JCode's source and adapt it for this harness, instead of creating a separate JCode-like agent prototype. This direction is not implemented yet. JCode is not installed in the checked PATH, `%LOCALAPPDATA%\\jcode\\bin`, `%LOCALAPPDATA%\\jcode\\builds\\stable`, or `%USERPROFILE%\\.cargo\\bin` locations. A source fetch was attempted from `https://github.com/1jehuang/jcode.git`, but the current environment could not start DNS resolution (`getaddrinfo() thread failed to start`); the earlier Cargo install attempt also failed to reach GitHub. No JCode source or executable is available locally to modify or build.

The model environment variables `MODEL_NAME`, `OPENAI_BASE_URL`, and `OPENAI_API_KEY` are also absent. Therefore no live model request, custom-tool round trip, or release build has been demonstrated. The adapter is ready for those checks, but Phase 2 goals remain unchecked until JCode source/CLI and authorized runtime credentials are available.

## Prototype sequence

1. Make a JCode checkout or source archive available in this workspace, or restore network access to the public repository. Build or install the JCode CLI locally.
2. Set `MODEL_NAME` and `OPENAI_API_KEY` for the authorized model endpoint. The probe defaults `OPENAI_BASE_URL` to Google's Gemini endpoint above; set `OPENAI_BASE_URL` only when using a different endpoint. Do not put credentials in this repository.
3. Adapt JCode to the internal agent interface and evaluator-mediated tool boundary. Keep JCode-specific types inside `src/agent/jcode.rs`; do not expose JCode's local shell or filesystem tools to task work.
4. Run `./scripts/phase2-jcode-probe.ps1` and record the returned provider, model, final text, and usage availability. A successful response completes the basic model and headless-output checks only.
5. Register or bridge one custom tool that relays through the agreed PLE protocol client. Verify a complete model-tool-result round trip.
6. Run two invocations with different temporary homes and confirm task history and temporary state do not leak between them.
7. Build the selected JCode distribution and bridge for Linux `amd64`; record elapsed build time and binary/bundle sizes.

## Requested integration direction

Use the JCode source repository as the agent implementation and adapt the minimum necessary JCode components to this harness's internal agent boundary and PLE-mediated tools. Task shell, file, and MCP operations must continue through the evaluator protocol. Once source is available, inspect JCode's current provider, tool registry, headless lifecycle, and build layout before choosing a patch boundary. Prefer a documented/configurable adapter when it satisfies the project contract; modify JCode internals only when a concrete compatibility gap requires it.

JCode documents headless JSON output and a one-shot `run` lifecycle. Those docs establish a possible interface, not compatibility with this project. Tool registration, PLE proxy access, per-task isolation, and release-build cost still need runtime evidence. The source-based route is not yet demonstrated as passing because those checks cannot run without source, an executable, and authorized runtime model settings.

## Evidence needed before checking Phase 2 goals

Keep goals 2.1-2.7 unchecked until the source-based integration is available and the live model request, custom-tool round trip, isolated session behavior, and release build are observed. The available probe and public JCode documentation alone do not establish those results.
