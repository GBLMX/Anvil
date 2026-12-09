# ADR-0091: Luau-First Plugin Portfolio and API Sequencing

- Status: Proposed; not implemented
- Version: 1.1.0
- Date: 2026-12-09
- Owner: @GBLMX
- Review after: 2027-06-07
- Related: [ADR-0007](0007-jsonrpc-envelope-and-capability-token.md),
  [ADR-0012](0012-plugin-host-isolation.md),
  [ADR-0014](0014-plugin-api-v1-freeze.md),
  [ADR-0017](0017-plugin-activation-and-lifecycle.md),
  [ADR-0028](0028-module-contract.md),
  [ADR-0035](0035-plugin-wit-seams.md),
  [ADR-0058](0058-sandbox-capability-profiles-and-trust-boundaries.md),
  [ADR-0070](0070-ide-extension-contributions-and-execution-trust.md),
  [ADR-0089](0089-feature-maturity-targets-and-anvil-positioning.md),
  [ADR-0090](0090-rust-go-luau-placement-boundaries.md)
- Supersedes:
- Superseded by:

## Context

Anvil has a stable plugin API v1 wire contract, a sandboxed plugin host, signed
package installation, and a reference plugin. It does not yet have a plugin
portfolio or ecosystem.

The current API surface is intentionally narrow:

- commands;
- picker and completion providers only;
- `editor.get_view` / `editor.get_snapshot` / `editor.apply_edit`;
- `ui.notify` / `ui.status`;
- `event.subscribe` for `diagnostics.changed`;
- capability-gated `sys.*` through the gateway.

It does **not** expose custom panels, statusline items, themes, keymaps, mouse
capture, cursor/selection setting, open-file navigation, formatter/DAP/LSP/test
providers, streaming AI, or arbitrary process execution. `sys.exec` is limited
to `rg`, `fd`, `git` with a small argument subset, `rustfmt`, `gofmt`, and
`rust-analyzer`.

The shipped runtime is Luau only. `crates/anvil-plugin-host/Cargo.toml` depends
on `mlua`; it does not include QuickJS. README text that implies TypeScript
plugins are runnable is not a current contract.

The popular Neovim plugin set is dominated by Treesitter, LSP config, fuzzy
finders, statuslines, completion, snippets, formatting, Git, DAP, AI, and
editing support. Anvil already provides most of those as core features. Copying
the plugin list would duplicate core behavior; copying a UI plugin that the API
cannot express would produce dead plugins.

Failure mode if deferred: plugin authors write TypeScript that cannot run,
reimplement core features, or depend on unavailable UI/navigation APIs; API
growth is driven by hypothetical plugins instead of reference consumers; and
the plugin ecosystem stalls before its first useful release.

## Decision

### 1. Luau is the only plugin runtime until QuickJS is actually shipped

- New plugins are written in Luau (`mlua`).
- TypeScript plugins are not advertised or accepted until:
  1. the Rust plugin host embeds QuickJS;
  2. the sandbox, token, editor RPC, capability, packaging, and test matrix
     cover it;
  3. a separate ADR accepts the second runtime.
- A TypeScript plugin source may exist later, but it runs only through the Rust
  plugin host, never Go or the editor process.
- README and plugin documentation must state the actual runtime.

### 2. First plugin portfolio: five reference plugins

The first ecosystem slice consists of five small plugins that exercise each
stable API seam:

| Plugin | API seam | Scope |
|---|---|---|
| `snippets` | completion provider | language snippets, emoji, Unicode, abbreviations |
| `textops` | view + snapshot + apply_edit | sort/dedupe/align/case/escape/JSON/Base64/Markdown table |
| `insert` | command + apply_edit | date, UUID, license header, Lorem, file header |
| `diagnostics-hud` | event.subscribe + status/notify | diagnostic counts and first error in the status surface |
| `link-title` | view + sys.fetch + apply_edit | selected URL → fetched title → Markdown link |

These are intentionally not the most ambitious plugins. They are the smallest
set that proves:

- command registration and palette invocation;
- completion-provider data flow;
- selection/cursor access and revision-checked edits;
- event subscription and bounded delivery;
- capability-gated network access;
- plugin failure isolation and permission-denied behavior.

They also provide immediate user value without duplicating core LSP, Git,
terminal, DAP, file tree, or fuzzy-finder features.

### 3. Second wave: permission-bearing utilities

After the reference plugins pass host and UI tests, add:

- `env-complete`: read `.env`/project config and expose completion candidates;
- `issue-link`: fetch issue/PR metadata through an allowlisted host and insert a
  reference;
- `project-notes`: fixed project-specific inserts from the current selection.

The second wave uses only v1 methods. `scaffold` is deferred until an additive
API version adds `sys.write_file` (API 1.1 or later): v1 exposes
`sys.read_file`, `sys.create_dir`, `sys.rename`, `sys.remove`, `sys.copy`, and
`sys.remove_all`, but not `sys.write_file`. Adding file writes requires an
additive method, `fs.write` permission, generated bindings, and
failure/permission tests.

These remain zero-argument commands or data-only completion providers. They do
not add a prompt UI, a custom panel, or arbitrary process execution.

### 4. Navigation, formatter, test, DAP, and UI plugins wait for API/ADR work

The following are **not** current plugin targets:

- harpoon/bookmark/file-navigation pickers;
- Git branch/stash/commit UI beyond the existing core Git surface;
- formatter, linter, test, DAP, or LSP providers;
- AI chat/agent panels;
- statusline, tabline, theme, keymap, tree decorations, gutter, or custom
  panels;
- mouse capture, highlights, multi-cursor installation, or dependency graph
  overlays.

They require one or more of:

- new editor methods for open-file/cursor/selection/navigation;
- new provider kinds and corresponding runtime/UI contracts;
- wider `sys.exec` policy with a security decision;
- the proposed plugin API 1.1 mouse/canvas additions;
- an AI/collaboration product decision.

The `plugin-mouse-canvas-plan` is an input to that work, not a commitment that
the API already exists.

### 5. API growth is seam-driven and additive

- Plugin API 1.0 remains frozen (ADR-0014).
- New plugin capabilities require a reference plugin, an accepted ADR, bounded
  limits, capability checks, tests, and generated bindings.
- Additive changes use a minor API version; breaking changes require a major
  decision.
- No escape hatch: no raw terminal output, no direct Rust state, no direct
  filesystem/network/process, no plugin-owned window/event loop.
- Provider kinds are added only with their editor-side UI and failure paths.
  “Formatter provider” is not added merely because a Lua function can run
  `rustfmt`.
- `sys.exec` additions are tool-by-tool policy changes, not a plugin-specific
  allowlist bypass.
- Navigation APIs must return editor-owned positions/IDs; plugins cannot
  construct raw cursor state.

### 6. Plugins do not duplicate core features

Plugin authors should not rebuild:

- LSP client/actions, diagnostics UI, completion engine;
- Git gutter/stage/blame/conflict core;
- file tree, fuzzy file finder, command palette, search;
- terminal, tasks/tests, DAP;
- statusline, themes, keymaps, or layout.

A plugin may extend these surfaces only through a future explicit contribution
API. “Rewrite it as a plugin” is not a maturity strategy.

### 7. Packaging and documentation

- The first portfolio is installable as signed packages where possible, with
  local source fallback for development.
- A plugin page documents API version, permissions, activation events, and
  failure behavior.
- No marketplace is required for the first portfolio; marketplace/index UI
  remains deferred.
- The plugin API spec is the source of truth for method/provider/permission
  shape.
- README must distinguish:
  - the current Luau runtime;
  - the planned QuickJS/TS runtime;
  - the plugin API wire contract;
  - the debug plugin-host surface.

### 8. Success criteria for the first ecosystem slice

- Five reference plugins pass host tests, permission tests, stale-revision
  tests, and a real TUI/PTY smoke.
- At least one completion, one command/edit, one event, one network, and one
  filesystem-read plugin (`env-complete`) exist.
- Every plugin declares minimal permissions and no direct I/O.
- No reference plugin requires an API method that is not in v1.
- The API gaps exposed by the portfolio are documented and, if accepted, become
  the basis for API 1.1/2.0 work.

## Consequences

Positive:

- Plugin authors get a runnable target instead of a promised TS runtime.
- The first plugins exercise real API seams and expose gaps early.
- Core features are not reimplemented in a slower sandboxed runtime.
- API growth is justified by reference consumers rather than speculative UI.
- The ecosystem path is independent of marketplace work.

Negative:

- The first plugin set is modest and cannot match Neovim's UI plugin depth.
- Navigation, custom UI, formatter/test/DAP providers, and AI remain blocked.
- TypeScript authors must wait for a second runtime.
- Five plugins add maintenance and release surface before the ecosystem is
  large.

## Alternatives considered

### TypeScript-first because the ecosystem expects it (rejected)

QuickJS is not in the plugin host today. Shipping TS documentation or packages
before the runtime is a broken promise. The host must exist first.

### Copy the top Neovim plugins (rejected)

Most top plugins exist because Neovim lacks built-in LSP, tree-sitter, fuzzy
finders, statusline, Git, and completion. Anvil has those in core; copying them
would duplicate behavior and bypass Anvil's capability model.

### Build UI/statusline/theme plugins first (rejected)

The v1 API has no contribution point for them. They would require a separate UI
API, layout ownership, and accessibility review before any plugin work.

### Expand the plugin API first (rejected)

Adding navigation, panels, providers, and arbitrary exec without reference
plugins would create speculative API and security surface. Growth follows
demonstrated seams.

### Marketplace before plugins (rejected)

There is nothing valuable to distribute yet. Signed package install and a small
reference portfolio come first; marketplace/index UI remains deferred.

### Put plugin logic in Rust native modules (rejected for user plugins)

Native modules are trusted source-level distribution features under ADR-0028,
not user-installable plugins. They cannot replace the sandboxed runtime.

## Verification

- Five reference plugins exist with minimal manifests and no direct I/O.
- Host tests cover command registration, completion provider queries,
  `get_snapshot`/`apply_edit`, diagnostics event delivery, fetch permission
  denial, revision conflicts, and plugin stop cleanup.
- A real TUI/PTY smoke installs and invokes at least one reference plugin.
- No reference plugin uses a method, provider kind, or permission outside the
  v1 spec.
- TS/QuickJS is absent from release claims until its host and ADR land.
- API additions include a reference plugin, ADR, generated bindings, and
  failure tests.
- README, plugin docs, and the plugin API spec agree on runtime and surface.

## References

- [Plugin API v1](../spec/plugin-api-v1.md)
- [Official trim-whitespace reference plugin](https://github.com/GBLMX/Anvil/blob/main/plugins/official/trim-whitespace/main.luau)
- [Plugin mouse/canvas API 1.1 plan](../plans/proposed/plugin-mouse-canvas-plan.md)
- [Dotfyle Top Neovim Plugins](https://dotfyle.com/neovim/plugins/top)
  — demand for snippets, completion, formatting, Git, diagnostics, and DAP.
- [Zed Extensions](https://zed.dev/docs/extensions)
  — extension surfaces are not a general-purpose UI-plugin model.
- [ADR-0014: Plugin API v1 freeze](0014-plugin-api-v1-freeze.md)
- [ADR-0090: Rust, Go, and Luau placement boundaries](0090-rust-go-luau-placement-boundaries.md)
