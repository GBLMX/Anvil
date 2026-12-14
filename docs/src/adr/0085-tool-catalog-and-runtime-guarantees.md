# ADR-0085: Declarative Tool Catalog and Runtime Guarantees

- Status: Accepted; implemented 2026-12-14: read-only catalog,
  setup/doctor/:languages reporting, doctor environment row, visual profiles,
  state schema `2`, required-tool probes, and bounded version probes landed.
- Version: 1.5.0
- Date: 2026-12-08
- Owner: @GBLMX
- Review after: 2027-06-06
- Related: [ADR-0017](0017-plugin-activation-and-lifecycle.md),
  [ADR-0032](0032-language-tooling-service.md),
  [ADR-0052](0052-language-tool-setup-and-source-resolution.md),
  [ADR-0065](0065-provider-protocols-and-execution-classes.md),
  [ADR-0066](0066-bounded-background-task-lifecycle.md),
  [ADR-0070](0070-ide-extension-contributions-and-execution-trust.md),
  [ADR-0076](0076-built-in-lsp-profile-scope.md),
  [ADR-0081](0081-stable-pr-benchmark-gate.md),
  [ADR-0084](0084-palette-first-visual-surface.md)
- Supersedes:
- Superseded by:

## Context

Anvil already has most of the pieces the AstroNvim analysis called out, but
they are not expressed as one contract:

- `anvil setup` and `anvil doctor` resolve language servers through the
  existing provider model (Rustup, Go, npm, pip, system packages, manual
  instructions) and record installed tools in
  `$XDG_DATA_HOME/anvil/tools/state.json`.
- `anvil-lsp-client` reports a `ToolSource` (`root-profile`, `user-commands`,
  `managed`, `search-path`, `module`) and resolves module providers before
  explicit user profiles and the built-in catalog.
- Debug-adapter providers already reject PATH-dependent programs: a
  `DapAdapterSpec` carries an absolute executable, and runtime plugins cannot
  register adapters. Execution providers are different from LSP discovery by
  design (ADR-0065, ADR-0070).
- Formatters and test runners are discovered/selected through separate paths;
  there is no single read-only catalog that reports all of them with the same
  source/missing-tool vocabulary.
- The UI notification queue already deduplicates by severity/source/message,
  caps at 50 entries, and expires by severity TTL. Startup notices are held in
  UI state, but first-frame flush/order is not a stated or tested guarantee.
- Degradation thresholds are scattered: syntax highlighting stops above
  256 KiB, bracket scanning stops above 256 KiB, the open limit is 256 MiB, the
  external-format payload limit is 4 MiB, terminal/task output truncates at
  256 KiB, and DAP buffers 8 MiB messages/256 events. Each has a test or a
  guard; there is no single matrix.
- `anvil doctor` checks kernel/Landlock/SSH/tmux/truecolor/XDG paths, but the
  minimum environment matrix is not a release/test contract.
- Cargo.lock/go.sum pin build dependencies and `state.json` records installed
  tools, but the installed-tool record has no version field and LSP tools are
  intentionally not bundled.

AstroNvim v7 demonstrates the desired ergonomics:

- Mason `ensure_installed` gives one declared tool list;
- installed Mason servers are enabled automatically, while a separate `servers`
  list covers system-installed servers;
- DAP adapters probe a managed path and fall back to PATH;
- `notify.lua` defers startup notifications;
- `lazy_snapshot.lua` pins the distribution's plugin set;
- `health.lua` separates required from optional programs;
- CI runs minimum, visual/stable, and nightly Neovim versions.

Anvil should take the catalog/diagnostics/reproducibility discipline. It must
not take the runtime PATH fallback for execution providers, the in-process
tool installation, or a bundled language-server set.

Failure mode if deferred: `setup`, `doctor`, `:languages`, the TUI, and docs
disagree about where a tool came from or why it is missing; degradation
behavior varies by path; startup notices can be lost or reordered; and
environment support claims exceed the tested matrix.

## Decision

### 1. One read-only tool catalog

Introduce a typed `ToolSpec` catalog used by `anvil setup`, `anvil doctor`,
`:languages`, and the docs:

- `id`, display name, kind (`lsp`, `formatter`, `dap`, `test`);
- language ids/extensions;
- provider and source precedence;
- required or optional;
- executable validation class (search path allowed, or absolute path
  required);
- the missing-tool remediation text.

The catalog is metadata plus resolution results. It does not install, spawn,
or grant anything by itself. Extend the existing `LanguageServerSpec` and
provider model; do not add a second manifest or a second source of truth.

### 2. Keep execution trust classes separate

- LSP servers remain trusted external tools. Resolution keeps the ADR-0076
  order: module provider, explicit user profile, then the built-in catalog;
  the built-in catalog may use user-command, managed, and search-path sources.
  ADR-0075 removed language-server environment overrides. `setup` and `doctor`
  report the chosen source and absolute path.
- Formatters, DAP adapters, and test tools use the same catalog for discovery
  and missing-tool reporting, but their execution providers keep the existing
  trust rules: an absolute validated executable, per-root grant where
  applicable, and no inherited ambient PATH authority.
- A `PATH` hit may be recorded as an absolute path by `setup`/`doctor`. It is
  not a runtime fallback inside the adapter/execution provider.
- Runtime plugins cannot register DAP/formatter/LSP providers (ADR-0065,
  ADR-0070). This ADR does not widen that surface.

### 3. Make cold-start activation a tested invariant

A declared plugin command or key must be discoverable before its host process
starts, and invoking it must start the host and dispatch the command. The
existing activation/lifecycle machinery (ADR-0017) remains the mechanism; no
parallel lazy-loading layer is added.

Tests cover:

- command/key appears in the palette/keymap before activation;
- invocation activates exactly one host;
- a failed activation reports one bounded error and does not wedge the UI;
- a runtime plugin cannot claim a kernel command.

### 4. Make startup notifications explicit and bounded

- The existing `NotificationQueue` is the single queue. It keeps
  severity/source/message deduplication, the 50-entry cap, and severity TTLs.
- Startup notices are buffered until the first frame and flushed in generation
  order. A notice emitted before the first draw is not silently dropped.
- The queue remains bounded; no startup log is appended without a cap.
- `doctor`/`:lsp-status` do not add a second notification channel; they use
  the same UI surface.

### 5. Publish and test the degradation matrix

Record one table in the docs and test each threshold:

| Surface | Threshold | Behavior |
|---|---|---|
| Syntax highlighting | 256 KiB | plain text, no partial spans |
| Bracket scan | 256 KiB | disabled for the buffer |
| File open | 256 MiB | reject with a clear error |
| External format payload | 4 MiB | reject, LSP fallback may still apply |
| Terminal/task output | 256 KiB | truncate with an explicit marker |
| DAP message/event buffer | 8 MiB / 256 events | close or drop oldest per the existing bound |

No new threshold is introduced by this ADR. Changing a threshold requires a
reference-machine measurement under ADR-0081 and the corresponding test update.

Expensive lint/format providers do not run on every keystroke. The catalog
records the trigger (`save`, `manual`, or `background`); a provider that cannot
be bounded runs on save or explicit request only.

### 6. Define the minimum environment matrix

The supported/degraded matrix is:

- Linux with Landlock and seccomp;
- Linux without Landlock, with the documented seccomp fallback (trusted
  plugins only where required);
- SSH/tmux remote sessions, including missing `COLORTERM` and forwarded
  `TERM`;
- `TERM=dumb`;
- truecolor, 256-color, and 16-color terminals;
- `NO_COLOR`;
- `XDG_RUNTIME_DIR` unset with the state-directory fallback.

`anvil doctor` reports the active row and the reason for degradation. The
visual behavior of the color rows is defined by ADR-0084. Release and manual
smoke tests cover the feasible rows; a row that is not exercised is not
claimed as supported.

### 7. Keep reproducibility a report, not a bundle

- Cargo.lock and go.sum remain the build dependency pins.
- `state.json` records provider, command, path, and (when the provider can
  report it) version for tools installed by `anvil setup`; the schema version
  is bumped for the new field.
- LSP servers remain external. A pinned tool manifest is a report of what was
  resolved, not a runtime bundle or a sandbox change.
- The release layout still records its own composition; no global tool daemon
  is added.

## Consequences

Positive:

- `setup`, `doctor`, `:languages`, and docs share one tool vocabulary.
- Missing tools and source precedence are explainable without reading code.
- Execution providers keep the absolute-path/PATH distinction.
- Startup notices have explicit ordering and bounds.
- Degradation and environment behavior are testable instead of implicit.
- Installed-tool state becomes more reproducible.

Negative:

- The catalog must be kept in sync with the built-in profiles and provider
  list.
- Adding a kind/field to `ToolSpec` needs schema and doctor/test updates.
- Recording versions may require provider-specific probes and a state schema
  bump.
- The environment matrix adds manual/release work; some rows remain hard to
  automate.
- No runtime PATH fallback for DAP/formatters may be less convenient than
  AstroNvim, but it preserves the execution trust boundary.

## Alternatives considered

### Add a global tool manager or daemon (rejected)

Anvil already has per-session gateways and explicit execution providers. A
global tool manager would add a service, lifecycle, and trust surface without
removing an existing one.

### Use PATH at runtime for DAP/formatter providers (rejected)

The provider contract requires an absolute executable and per-root grant. A
runtime PATH lookup would let environment changes select an executable after
review. `setup`/`doctor` may resolve PATH candidates, but the provider receives
an absolute path.

### Bundle language servers (rejected)

ADR-0025 keeps language servers external trusted tools. Bundling would add
distribution, licensing, update, and sandbox questions.

### Add a second notification bus for startup (rejected)

The existing queue already has deduplication and a cap. A second bus would
split ordering and make loss harder to reason about.

### Treat every degradation as a bug and remove thresholds (rejected)

The thresholds are latency/memory guards. Removing them without measurement
would trade predictable behavior for unverified performance.

## Verification

- Catalog tests:
  - every built-in LSP/formatter/DAP/test entry has a kind, language mapping,
    provider, and required/optional flag;
  - `setup`, `doctor`, `:languages`, and docs report the same source/path for a
    fixture;
  - missing required tools are doctor errors; optional missing tools remain
    per-language setup/readiness status and do not make the global doctor
    catalog check fail.
- Trust tests:
  - a DAP/formatter provider with a relative or PATH-dependent executable is
    rejected;
  - `setup`/`doctor` may resolve a PATH hit but records an absolute path;
  - a runtime plugin cannot register a DAP/formatter/LSP provider.
- Activation tests:
  - command/key is visible before host start;
  - invoke starts one host and dispatches;
  - failed activation reports one bounded error.
- Notification tests:
  - startup notices survive to the first frame in generation order;
  - deduplication, 50-entry cap, and TTL still hold;
  - no second notification channel is used by doctor/LSP status.
- Degradation tests:
  - one test per row in the matrix, including the clear-error/truncation
    assertion;
  - threshold changes fail until the test and measurement record are updated.
- Environment/reporting tests:
  - `doctor` reports the active environment row and degradation reason;
  - the release/manual checklist names the exercised rows.
- Repository checks:
  - `cargo test --workspace --all-targets`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo fmt --all -- --check`
  - `scripts/architecture-check.sh`
  - `python3 scripts/docs-check.py`
  - release layout smoke for `state.json`.

## References

- AstroNvim v7.0.0 Mason LSP bridge:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/configs/mason-lspconfig.lua>`
  — automatic enablement of managed servers and suppression of a second enable
  path.
- AstroNvim v7.0.0 tool installer:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/mason-tool-installer.lua>`
  — one declared `ensure_installed` tool list.
- AstroNvim v7.0.0 startup notifications:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/notify.lua>`
  — deferred/pausable startup notifications.
- AstroNvim v7.0.0 health checks:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/health.lua>`
  — required versus optional program reporting.
- AstroNvim v7.0.0 plugin snapshot:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/lazy_snapshot.lua>`
  — pinned versions/commits for reproducible distribution tooling.
