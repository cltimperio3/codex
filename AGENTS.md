# openai/codex Agent Guide

## Scope

These instructions apply to this repository. The Rust implementation lives under
`codex-rs/`.

This file is a repo contract, not a permissions grant. Machine-wide autonomy,
full filesystem access, approvals, models, tools, apps, plugins, and skills are
configured in `~/.codex/config.toml` and `~/.codex/AGENTS.override.md`.

## Operating Contract

- Inspect before changing. Prefer `rg` and `rg --files` for discovery.
- Keep changes scoped to the user request and the local architecture.
- Prefer repo patterns, existing helper APIs, and existing abstractions.
- Detect required tools first (`command -v ...`). Install missing tools only
  when they are needed for the task, prefer official or repo-supported install
  paths, and verify the installed command before relying on it.
- Do not modify generated files, schemas, lockfiles, or snapshots unless the
  source change requires it and the matching regeneration command has been run.
- Do not add general product or user-facing docs to `docs/`; official Codex docs
  live elsewhere. App-server API docs are the exception.
- When running long Rust commands such as `cargo test` or `just fix`, be patient
  and do not kill them by PID. Slow Rust locks or builds are expected.

## Rust Conventions

- Crate names are prefixed with `codex-`; for example, `codex-rs/core` is
  `codex-core`.
- Prefer private modules and explicit public crate API exports.
- When using `format!`, inline variables into `{}` when possible.
- Always collapse nested `if` statements when Clippy would flag
  `collapsible_if`.
- Use method references over closures when Clippy would flag
  `redundant_closure_for_method_calls`.
- Prefer exhaustive `match` statements; avoid wildcard arms when practical.
- Avoid bool or ambiguous `Option` parameters that make callsites read like
  `foo(false)` or `bar(None)`. Prefer enums, named methods, newtypes, or other
  self-documenting API shapes.
- Avoid unnecessary single-use helper methods: prefer inline code for trivial
  operations, but extract helpers when they meaningfully improve readability,
  testability, reuse, or future refactoring.
- New traits must include doc comments explaining their role and how
  implementations should use them.
- For new or meaningfully touched Rust traits, discourage both `#[async_trait]`
  and `#[allow(async_fn_in_trait)]`. Prefer native RPITIT trait methods with
  explicit `Send` bounds on the returned future:
  `fn foo(&self, ...) -> impl std::future::Future<Output = T> + Send;`.
  Implementations may still use `async fn foo(&self, ...) -> T` when they
  satisfy that contract.

## Sandbox Sentinels

- Never add or modify code related to `CODEX_SANDBOX_NETWORK_DISABLED_ENV_VAR`
  or `CODEX_SANDBOX_ENV_VAR` unless the user explicitly asks for sandbox
  sentinel work.
- Existing code that checks `CODEX_SANDBOX_NETWORK_DISABLED` is intentionally
  modeling restricted-network execution. Do not remove those checks simply
  because a local run has network access.
- When a process is spawned under macOS Seatbelt (`/usr/bin/sandbox-exec`),
  `CODEX_SANDBOX=seatbelt` may be set for the child process. Tests that need to
  run Seatbelt themselves may skip under that condition.

## Argument Comments

- If an API cannot be reshaped and a positional call still needs an opaque Rust
  literal, use the `argument_comment_lint` convention.
- Add an exact `/*param_name*/` comment before opaque literal arguments such as
  `None`, booleans, and numeric literals.
- Do not add these comments for string or char literals unless the comment adds
  real clarity; those literals are intentionally exempt.
- The parameter name in the comment must exactly match the callee signature.
- `just argument-comment-lint` runs the local lint. It is Bazel-powered and can
  be slow when Bazel is cold; CI checks all three platforms.

## Module Size And Placement

- Resist adding code to `codex-core`. Before introducing a concept, feature, or
  API there, check whether another crate is a better home or whether a new crate
  should be introduced.
- Prefer adding a focused module instead of growing an already large one.
- Target Rust modules under 500 LoC excluding tests. If a file is roughly
  800 LoC or larger, add new functionality in a new module unless there is a
  strong documented reason not to.
- This applies especially to high-touch files such as:
  `codex-rs/tui/src/app.rs`,
  `codex-rs/tui/src/bottom_pane/chat_composer.rs`,
  `codex-rs/tui/src/bottom_pane/footer.rs`,
  `codex-rs/tui/src/chatwidget.rs`,
  `codex-rs/tui/src/bottom_pane/mod.rs`, and similar orchestration modules.
- When extracting code, move related tests and module/type docs with the
  implementation so invariants stay close to their owner.
- Avoid adding new standalone methods to `codex-rs/tui/src/chatwidget.rs`
  unless the change is trivial; prefer new modules/files.

## Validation

- After Rust code changes, run `just fmt` from `codex-rs/` automatically.
- Run the most specific useful test first. Examples:
  - TUI changes: `cargo test -p codex-tui`
  - app-server protocol changes: `cargo test -p codex-app-server-protocol`
- If changes touch common, core, or protocol crates, run the broader suite when
  risk warrants it: `cargo test` or `just test` if `cargo-nextest` is installed.
- Avoid routine `--all-features`; it expands the matrix and can consume a lot of
  `target/` disk space. Use it only when full feature coverage is needed.
- Before finalizing a large Rust change, run `just fix -p <project>` from
  `codex-rs/`. Scope with `-p` to avoid slow workspace-wide Clippy builds; run
  unscoped `just fix` only for shared-crate changes.
- Do not rerun tests only because `fmt` or `fix` changed formatting. Rerun tests
  when those commands changed behavior-relevant code or when the previous test
  signal is no longer trustworthy.
- If `ConfigToml` or nested config types change, run `just write-config-schema`
  and include the update to `codex-rs/core/config.schema.json`.
- If Rust dependencies change, run `just bazel-lock-update` from the repo root,
  include `MODULE.bazel.lock`, then run `just bazel-lock-check`.
- If adding `include_str!`, `include_bytes!`, `sqlx::migrate!`, or other
  compile-time file/directory reads, update the crate's `BUILD.bazel`
  (`compile_data`, `build_script_data`, or test data) so Bazel can see them.

## Tests

- Prefer `pretty_assertions::assert_eq` for clearer diffs.
- Prefer equality of whole objects over field-by-field assertions.
- Avoid mutating process environment in tests; pass environment-derived flags or
  dependencies from above.
- When tests spawn first-party binaries, prefer
  `codex_utils_cargo_bin::cargo_bin("...")` over `assert_cmd` or `escargot` so
  paths work under Cargo and Bazel.
- For Bazel-compatible fixture/resource lookup, prefer
  `codex_utils_cargo_bin::find_resource!` over `env!("CARGO_MANIFEST_DIR")`.

### Snapshot Tests

- User-visible UI or text output changes must include matching `insta` snapshot
  coverage, especially in `codex-rs/tui`.
- To update intentional TUI snapshots:
  1. `cargo test -p codex-tui`
  2. `cargo insta pending-snapshots -p codex-tui`
  3. Review generated `*.snap.new` files directly, or run
     `cargo insta show -p codex-tui path/to/file.snap.new`
  4. If all pending snapshots in that crate are intended, run
     `cargo insta accept -p codex-tui`
- If `cargo-insta` is missing, install it with
  `cargo install --locked cargo-insta`.

### Core Integration Tests

- Prefer `core_test_support::responses` utilities for end-to-end Codex tests.
- Hold every `mount_sse*` return value so outbound `/responses` POST bodies can
  be asserted.
- Use `ResponseMock::single_request()` for one expected POST or
  `ResponseMock::requests()` for multiple captured requests.
- Assert against structured helpers such as `body_json`, `input`,
  `function_call_output`, `custom_tool_call_output`, `call_output`, `header`,
  `path`, and `query_param` instead of hand-parsing JSON.
- Build SSE payloads with the `ev_*` constructors and `sse(...)`.
- Prefer `wait_for_event` over `wait_for_event_with_timeout`.
- Prefer `mount_sse_once` over `mount_sse_once_match` or
  `mount_sse_sequence`.

## TUI Guidance

- See `codex-rs/tui/styles.md` for style conventions.
- Prefer ratatui `Stylize` helpers such as `"text".dim()`, `.bold()`,
  `.cyan()`, `.italic()`, and `.underlined()` over manual `Style`
  construction.
- Prefer `"text".into()` for spans and `vec![...].into()` for lines when type
  inference is clear. Use `Line::from(...)` or `Span::from(...)` when it is not.
- Avoid hardcoded white; prefer the default foreground.
- Avoid churn between equivalent style forms unless there is a readability or
  functional gain. Follow file-local conventions.
- Always use `textwrap::wrap` to wrap plain strings.
- For ratatui `Line` wrapping, use helpers in `tui/src/wrapping.rs`, such as
  `word_wrap_lines` or `word_wrap_line`.
- For indentation, prefer `initial_indent` / `subsequent_indent` from
  `RtOptions` where possible.
- For prefixing lines, use `prefix_lines` from `line_utils`.

## MCP Tool Calls

- When changing MCP tool-call behavior, prefer
  `codex-rs/codex-mcp/src/mcp_connection_manager.rs` for mutating tools and
  tool calls.
- Minimize plumbing through unrelated layers; leverage existing abstractions.

## App-Server API Guidance

These rules apply to app-server protocol work, especially:

- `codex-rs/app-server-protocol/src/protocol/common.rs`
- `codex-rs/app-server-protocol/src/protocol/v2/mod.rs`
- `codex-rs/app-server-protocol/src/protocol/v2/*.rs`
- `codex-rs/app-server/README.md`

### API Shape

- All active API development belongs in app-server v2. Do not add new API
  surface area to v1.
- Use `*Params` for request payloads, `*Response` for responses, and
  `*Notification` for notifications.
- Expose RPC methods as `<resource>/<method>` and keep `<resource>` singular,
  for example `thread/read` or `app/list`.
- Use `#[serde(rename_all = "camelCase")]` for v2 wire fields unless a tagged
  union or explicit compatibility requirement needs a targeted rename.
- Config RPC payloads are the exception: they use snake_case to mirror
  `config.toml` keys.
- Set `#[ts(export_to = "v2/")]` on v2 request, response, and notification
  types so generated TypeScript lands in the right namespace.
- Keep Rust and TS wire renames aligned. If a field or variant uses
  `#[serde(rename = "...")]`, add matching `#[ts(rename = "...")]`.
- For discriminated unions, use explicit tags in both serializers:
  `#[serde(tag = "type", ...)]` and `#[ts(tag = "type", ...)]`.
- Prefer plain `String` IDs at the API boundary; parse or convert to UUIDs
  internally when needed.
- Timestamps should be integer Unix seconds (`i64`) and named `*_at`, for
  example `created_at`, `updated_at`, or `resets_at`.

### Request Payloads

- For v2 API payload fields, do not use
  `#[serde(skip_serializing_if = "Option::is_none")]`.
- The narrow exception is a client-to-server request that intentionally has no
  params:
  `params: #[ts(type = "undefined")] #[serde(skip_serializing_if = "Option::is_none")] Option<()>`.
- Every optional field in client-to-server `*Params` must use
  `#[ts(optional = nullable)]`.
- Do not use `#[ts(optional = nullable)]` outside client-to-server `*Params`.
- Optional collections such as `Vec` or `HashMap` must use `Option<...>` plus
  `#[ts(optional = nullable)]`; do not use `#[serde(default)]` to model optional
  collections.
- When omission should mean `false`, prefer
  `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub field: bool`
  over `Option<bool>`.
- New list methods should use cursor pagination by default:
  request `cursor: Option<String>` and `limit: Option<u32>`, response
  `data: Vec<...>` and `next_cursor: Option<String>`.

### Experimental API

- Use `#[experimental("method/or/field")]` for experimental API surface.
- Derive `ExperimentalApi` when field-level gating is needed.
- Use `inspect_params: true` in `common.rs` when only some fields of a method
  are experimental.
- Avoid boilerplate tests that only assert experimental field markers for
  individual request fields in `common.rs`; rely on schema generation/tests and
  behavioral coverage.

### App-Server Workflow

- Update app-server docs/examples when API behavior changes, at minimum
  `codex-rs/app-server/README.md`.
- Regenerate schema fixtures when API shapes change:
  `just write-app-server-schema`
- Also run `just write-app-server-schema --experimental` when experimental API
  fixtures are affected.
- Validate protocol changes with `cargo test -p codex-app-server-protocol`.

## Review Guidelines

- Lead with correctness, security, behavior regressions, data loss risk,
  missing tests, and maintainability issues.
- Treat unnecessary growth of `codex-core`, large-module sprawl, and app-server
  v1 API additions as review concerns.
- For UI changes, verify snapshot coverage and scan for user-visible text or
  layout regressions.
- For config, sandbox, permissions, MCP, plugin, or app changes, verify schema
  updates, migration behavior, and least-surprising defaults.
- For dependency changes, verify `Cargo.lock`, `MODULE.bazel.lock`, and Bazel
  lock checks are included.
