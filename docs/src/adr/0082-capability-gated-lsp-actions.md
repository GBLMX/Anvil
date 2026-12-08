# ADR-0082: Capability-Gated LSP Actions and Buffer-Local Presentation Toggles

- Status: Accepted; partially implemented: capability-derived availability is wired into key dispatch, palette, Ex, and `:lsp-status`; buffer-local presentation toggles pending
- Version: 1.1.0
- Date: 2026-12-08
- Owner: @GBLMX
- Review after: 2027-06-06
- Related: [ADR-0025](0025-lsp-and-language-breadth.md),
  [ADR-0038](0038-project-settings-trust.md),
  [ADR-0045](0045-settings-patch-layers.md),
  [ADR-0048](0048-per-root-language-tooling-and-lsp-workspace.md),
  [ADR-0053](0053-settings-scopes-and-language-overlays.md),
  [ADR-0063](0063-command-architecture-and-execution-boundary.md),
  [ADR-0065](0065-provider-protocols-and-execution-classes.md),
  [ADR-0066](0066-bounded-background-task-lifecycle.md),
  [ADR-0075](0075-settings-environment-compatibility-surface.md),
  [ADR-0076](0076-built-in-lsp-profile-scope.md),
  [ADR-0079](0079-document-view-ownership-for-tui-buffers.md)
- Supersedes:
- Superseded by:

## Context

`anvil-lsp-client` already exposes a broad LSP surface and routes one client per
trusted workspace root and language (ADR-0025, ADR-0048). The request transport
checks that a buffer and an active worker exist, but the interaction surface is
not derived from the server's advertised capabilities:

- `send_lsp_request_id` in the TUI checks only the open file and the active
  worker. It does not check whether the server implements the method before
  sending.
- The default keymap (`gd`, `gD`, `gy`, `gI`, `gr`, `K`, `Space a`,
  `Space r`, `Space F`, `Space s`, `Space S`, `gi`/`go`, `z*`) and the command
  palette list LSP actions independently of the active server. A server that
  does not implement a method produces an error, an empty result, or a no-op
  after the key has already been accepted.
- Persistent settings (`[lsp] inlay_hints`, diagnostics defaults) and
  `languages.toml` overlays (`format_on_save`) are workspace/language scoped.
  There is no session-only per-buffer way to silence noisy inlay hints,
  semantic tokens, diagnostics, or code lens. A user must edit persistent
  settings or reopen the workspace with a different configuration.
- The gap grows with the profile catalog (ADR-0076): each additional server or
  language adds actions that may be dead for that buffer.

AstroNvim v7.0.0 demonstrates a working interaction contract for the same
problem in a different runtime:

- every default LSP action mapping in `_astrolsp_mappings.lua` declares a
  `cond` that is either a method string or a `(client, bufnr) -> bool`
  predicate; unsupported mappings are not registered;
- buffer-local and global toggles exist for code lens, autoformat, signature
  help, inlay hints, and semantic tokens;
- formatting is a policy (enabled, allow/ignore filetypes, disabled servers,
  timeout), not a single boolean.

This ADR adopts that interaction contract, not Neovim's Lua runtime, its
in-process trust model, or its plugin manager. Anvil remains a Rust editor with
trusted external language servers and a capability-scoped plugin boundary.

Constraints:

- LSP servers remain trusted external tools (ADR-0025); no plugin runtime or
  sandbox change.
- No new LSP request kinds. The advertised surface remains the ADR-0025 list.
- LSP remains per-root (ADR-0048); capability state is per client generation.
- Commands continue to use the existing registry (ADR-0063). The TUI is an
  adapter, not a second command source.
- Persistent settings keep their provenance and trust rules (ADR-0038,
  ADR-0045, ADR-0053, ADR-0075).
- Per-buffer state follows document/view ownership (ADR-0079).
- LSP requests remain bounded tasks (ADR-0066); no new event loop and no
  blocking call on the TUI thread.

Failure mode if deferred: dead keys and palette entries, inconsistent
behavior across servers, and a growing surface that requires persistent config
edits to silence presentation noise.

## Decision

### 1. Availability is a typed property of every LSP action

Define one availability descriptor shared by the keymap, command palette,
help, Ex commands, and `:lsp-status`.

A descriptor declares:

- the LSP method or method set the action depends on, for example
  `textDocument/declaration`, `textDocument/formatting`, or
  `workspace/symbol`;
- an optional local predicate for conditions that are not server
  capabilities: no active client, missing file, formatting disabled, large-file
  policy, or an external formatter that can satisfy the action.

Availability is computed from:

- the active client's advertised capabilities (the `LspCapabilities` captured
  at `initialize`);
- the buffer's workspace root and language id;
- the client generation, incremented on attach, detach, or restart;
- the local predicate above.

Cache the result per
`(buffer_id, workspace_root, language_id, client_generation)` and invalidate it
on attach, detach, restart, root change, language change, buffer switch, and
local policy change. The lookup is an in-memory cache check; it must not send a
JSON-RPC request or wait on the server.

If multiple clients attach to one buffer, an action is available when at least
one client advertises the required method. Dispatch keeps the existing
client-selection and routing policy. If none advertises it, the action is
unavailable.

Availability is UX state, not authorization. Existing request routing,
document revision checks, stale-response rejection, and `WorkspaceEdit` checks
remain authoritative.

### 2. Every LSP action surface uses the same availability source

- **Key dispatch**: a bound but unavailable action does not send a request. It
  reports one concise status line, for example
  `E: LSP action unavailable: textDocument/declaration`. It must not silently
  no-op.
- **Command palette and help**: unavailable actions are filtered out or marked
  unavailable from the same descriptor. Do not maintain a second hard-coded
  list.
- **Ex commands**: `:format` and other LSP-backed Ex commands use the same
  check and report unsupported explicitly. Symbol rename uses `Space r` and
  the same availability check. This ADR does not add a force variant.
- **`:lsp-status`**: reports the active client, root, state, and capability
  generation. It may summarize which methods are unsupported; it must not
  become a second capability registry.
- **Keymap catalog**: the existing catalog remains the single source of
  default bindings. Availability is a runtime attribute, not a second keymap.
- **Local-only actions**: actions over data that has already been received
  (diagnostics navigation, Problems panel, already-rendered code lens) are not
  hidden merely because the server no longer advertises the method. Their
  availability follows the local data and the action's actual execution path.
- **Formatting**: `:format` and `Space F` remain available when a configured
  external formatter exists (ADR-0065). LSP formatting is one provider, not the
  only reason the action is meaningful.

### 3. Buffer-local presentation toggles are session-only

Add toggles for the presentation-heavy features:

- inlay hints;
- semantic tokens;
- diagnostics display (in-buffer decorations: signs, underlines, and virtual
  text; the Problems panel and diagnostic picker remain data-driven);
- code lens.

Rules:

- Toggle state is stored with the buffer/document state (ADR-0079). Split views
  of the same buffer share it. It survives buffer switches within the session
  and resets when the buffer is closed or the workspace session ends.
- Global defaults remain persistent settings or current default behavior
  (`[lsp] inlay_hints`, diagnostics defaults, semantic token and code lens
  defaults). This ADR does not add per-buffer settings keys.
- Turning a feature off cancels in-flight requests of that kind for the buffer
  and clears the buffer's cached presentation data. A stale response that
  arrives after the toggle must be ignored.
- Turning it on re-requests data when the client supports the method and the
  buffer is visible. No server restart is required.
- Turning diagnostics display off only hides rendering. Diagnostics continue to
  be stored from `textDocument/publishDiagnostics`, so re-enabling is immediate
  and the server behavior does not change.
- `format_on_save` is explicitly out of scope. It remains the existing
  `[editor] format_on_save` plus the `languages.toml` overlay. A buffer-local
  format toggle would introduce a second precedence source and requires a
  separate ADR.
- Toggles are not persisted to `settings.toml` or `languages.toml`. Persistent
  behavior uses the existing settings layers.

### 4. Registry and remote-control boundary

- Do not change the shape of `anvil-session::CommandSpec` or
  `anvil-control::CommandSpec`. Both are kernel/remote surfaces; availability is
  not a new public field.
- Attach the availability descriptor in the TUI action layer, keyed by the
  existing stable `CommandId` or action id. The command palette, keymap, help,
  and Ex dispatch all resolve the same table.
- Remote `control.exec` requests enter the TUI actor and receive the same
  availability check. A future remote client that needs preflight availability
  gets a separate read-only query; it must not infer capabilities from the
  command manifest.
- New stable `CommandId`s may be added for the toggles. Existing command IDs,
  contexts, and wire behavior remain unchanged.
- The toggles are TUI-local presentation state and are not exposed through the
  remote command manifest or MCP in this ADR. Adding a remote toggle is a
  separate capability decision.

### 5. Trust and API boundaries do not move

- Project settings and project language overlays cannot define LSP commands,
  profiles, capabilities, or buffer toggles (ADR-0038, ADR-0076).
- Runtime plugins and the plugin API gain no LSP capability or toggle surface.
  LSP remains trusted external tools under ADR-0025.
- No new LSP request kinds are advertised. Document links, document colors,
  inline values, and linked editing ranges remain out of scope (ADR-0025).
- The existing `LspRequestKind` routes, UTF-16 conversion, stale-response
  rejection, and `WorkspaceEdit` checks are unchanged.

### 6. No persistent per-buffer settings

Do not add `[buffers.*]`, per-path settings, or a second settings tree.
Session-only toggles are the boundary. Persistent per-language behavior
continues through `languages.toml`; persistent workspace behavior continues
through `settings.toml`.

## Consequences

Positive:

- Unsupported LSP actions stop appearing as dead keys or dead palette entries.
- Keymap, palette, help, Ex commands, and `:lsp-status` describe the same
  capability state.
- Users can silence noisy presentation features for one buffer without editing
  persistent settings.
- The design reuses the existing capability snapshot, command registry, and
  buffer/view state; it adds no event loop and no RPC to the key path.
- The security boundary and settings provenance model remain unchanged.

Negative:

- Availability caching adds state and invalidation paths; server restart and
  buffer-switch races must be tested.
- Key dispatch gains a cached lookup; it must not become a synchronous server
  query.
- Toggles are session-only. Users who expect them to persist will need to use
  `languages.toml` or `settings.toml` for persistent behavior.
- Multi-client semantics need an explicit any-client rule and tests.
- New toggle commands and UI state may grow the TUI maintainability budget;
  changes must be deliberate and the baseline updated only with a measured
  extraction.
- Code lens and diagnostics toggles add UI surface that must be documented and
  smoke-tested.

## Alternatives considered

### Keep unconditional actions and rely on server error responses (rejected)

This leaves dead keys, inconsistent palette entries, and avoidable error
round-trips. The surface would continue to drift from the server capabilities.

### Gate only the keymap (rejected)

The command palette, help, Ex commands, and remote control would still
advertise unsupported actions. One availability source is required.

### Persist buffer toggles in `languages.toml` or settings (rejected)

Buffer toggles are ephemeral UI decisions, not project policy. Persisting them
would complicate settings provenance, project trust, and reload behavior. Use
the existing language/global settings for persistent behavior.

### Add a force/override flag for unavailable actions (deferred)

A force variant might hide real errors and encourage requests the server does
not support. It is not needed for the first slice; revisit only with a concrete
use case.

### Copy AstroNvim's Lua `cond` and `vim.b` state directly (rejected)

Anvil is a Rust editor with a typed command registry and no Lua in the editor
process. The transferable contract is capability-derived availability plus
buffer-local state, not the Lua implementation.

### Add every AstroNvim LSP feature or request kind (rejected)

ADR-0025 bounds the advertised request surface. Adding requests is a separate
slice with routing, bounds, revision, and failure tests.

### Run LSP inside the plugin sandbox or allow plugin-provided LSP (rejected)

Language servers need normal filesystem and toolchain access. ADR-0025 keeps
them trusted external tools; moving them into the untrusted-plugin boundary
would either break real servers or weaken the plugin isolation guarantee.

## Verification

Focused tests:

- availability descriptor tests: method present/absent, predicate false, no
  active client, active client without the method, and external-formatter
  fallback for `:format`;
- client generation tests: attach, detach, restart, root change, and language
  change invalidate the correct cache entries;
- multi-client tests: any-client availability, existing dispatch selection, and
  no request when no client advertises the method;
- keymap/palette/help/Ex tests: unavailable actions are filtered or reported,
  and dispatch does not send a JSON-RPC request for an unavailable action;
- buffer-toggle tests: state survives a buffer switch, split views share it,
  close/reopen resets it, off cancels and clears, on re-requests, and stale
  responses after off are ignored;
- settings/trust tests: toggles do not mutate `settings.toml`,
  `languages.toml`, or project overlays; project settings cannot define
  availability or toggles;
- API boundary tests: `anvil-session::CommandSpec` and
  `anvil-control::CommandSpec` shapes are unchanged; remote
  `control.exec` gets the same availability result.

Failure and cancellation tests:

- server exits between capability lookup and dispatch;
- restart increments the generation while a request is in flight;
- toggle off while a response is pending;
- large-file/no-LSP policy changes between lookup and dispatch;
- unsupported method returns a clear error without mutating editor state.

Real surface smoke:

- open a Rust file with rust-analyzer, toggle inlay hints, semantic tokens,
  diagnostics, and code lens in one buffer; switch buffers and split views;
- open a file whose server does not advertise a method (for example code lens
  or declaration) and confirm the key and palette behavior;
- restart the server and confirm availability repopulates without a stale
  generation;
- confirm `:lsp-status` and help agree with the palette and keymap.

Repository checks:

- `cargo test --workspace --all-targets`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt --all -- --check`
- `scripts/architecture-check.sh`
- `scripts/tui-metrics.sh --check`
- `python3 scripts/docs-check.py`

## References

- AstroNvim v7.0.0 LSP mappings:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/_astrolsp_mappings.lua>`
  — method-string and predicate `cond` on LSP mappings; buffer/global toggles
  for code lens, autoformat, signature help, inlay hints, and semantic tokens;
  formatting predicate.
- AstroNvim v7.0.0 LSP autocmds:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/_astrolsp_autocmds.lua>`
  — capability-conditioned autocmds and per-buffer autoformat/signature-help
  state.
- AstroNvim v7.0.0 AstroLSP integration:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/_astrolsp.lua>`
  — default feature, formatting, server, handler, and file-operation options.
- AstroNvim v7.0.0 Mason LSP bridge:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/configs/mason-lspconfig.lua>`
  — automatic enablement of Mason-installed servers and suppression of a
  second enable path.
- AstroLSP setup engine at the local v7 lock:
  `<https://github.com/AstroNvim/astrolsp/blob/3076ba9bbdde354bfcd085e55c0b41d4ac75b0a4/lua/astrolsp/init.lua>`
  — server setup, attach, and capability handling.
- AstroLSP toggles at the local v7 lock:
  `<https://github.com/AstroNvim/astrolsp/blob/3076ba9bbdde354bfcd085e55c0b41d4ac75b0a4/lua/astrolsp/toggles.lua>`
  — buffer-local and global toggles for codelens, autoformat, signature help,
  inlay hints, and semantic tokens.
- AstroLSP README at the local v7 lock:
  `<https://github.com/AstroNvim/astrolsp/blob/3076ba9bbdde354bfcd085e55c0b41d4ac75b0a4/README.md>`
  — unified LSP configuration, format-on-save, capability mappings, and
  feature toggles summarized above.
