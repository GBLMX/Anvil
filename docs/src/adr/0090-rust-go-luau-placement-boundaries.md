# ADR-0090: Rust, Go, and Luau Placement Boundaries

- Status: Proposed; not implemented
- Version: 1.0.0
- Date: 2026-12-09
- Owner: @GBLMX
- Review after: 2027-06-07
- Related: [ADR-0001](0001-plugin-isolation.md),
  [ADR-0002](0002-go-daemon.md),
  [ADR-0007](0007-jsonrpc-envelope-and-capability-token.md),
  [ADR-0012](0012-plugin-host-isolation.md),
  [ADR-0014](0014-plugin-api-v1-freeze.md),
  [ADR-0017](0017-plugin-activation-and-lifecycle.md),
  [ADR-0028](0028-module-contract.md),
  [ADR-0035](0035-plugin-wit-seams.md),
  [ADR-0058](0058-sandbox-capability-profiles-and-trust-boundaries.md),
  [ADR-0065](0065-provider-protocols-and-execution-classes.md),
  [ADR-0070](0070-ide-extension-contributions-and-execution-trust.md),
  [ADR-0074](0074-anvil-tui-state-decomposition-and-crate-boundary.md),
  [ADR-0089](0089-feature-maturity-targets-and-anvil-positioning.md)
- Supersedes:
- Superseded by:

## Context

Anvil already uses three implementation languages:

- **Rust** for the editor kernel, TUI, session, LSP/DAP clients, project/index,
  control/MCP, plugin host, and trusted source-level modules;
- **Go** for the per-session policy gateway, filesystem/network/process I/O,
  the exec runner, package fetch/verification, and the LSP process supervisor;
- **Luau** for untrusted runtime plugins inside the Rust plugin host.

The boundaries are split across [ADR-0002](0002-go-daemon.md),
[ADR-0012](0012-plugin-host-isolation.md),
[ADR-0028](0028-module-contract.md),
[ADR-0058](0058-sandbox-capability-profiles-and-trust-boundaries.md), and
[ADR-0065](0065-provider-protocols-and-execution-classes.md). That is enough
for the current code, but not enough to decide where a new feature belongs.
Without a placement rule:

- a hot-path feature can be implemented through a cross-language RPC;
- policy can be duplicated in Rust and Go;
- the plugin host can grow editor state or policy authority;
- an official native module can be treated as a runtime plugin;
- Lua can be described as unable to edit text, contradicting the plugin API.

Documentation already exposes two concrete drifts:

- README says TypeScript plugins use QuickJS, but
  `crates/anvil-plugin-host/Cargo.toml` currently depends only on `mlua`
  (Luau); QuickJS/TS is not the shipped runtime.
- README says “not a VM or public plugin API”, while
  `docs/src/spec/plugin-api-v1.md` defines a stable plugin API v1 wire contract.
  The debug host surface and the plugin API need distinct wording.

### The text-edit correction

Untrusted plugins **do** mutate editor text, through the host RPC and editor
API. The official `plugins/official/trim-whitespace/main.luau` calls:

```text
editor.get_snapshot()   // editor.read; returns buffer_id, revision, text
editor.apply_edit({ buffer_id, base_revision, edits })  // editor.write
```

The plugin computes edits. The editor validates the capability, buffer,
`base_revision`, ranges, and current revision, then applies the transaction and
owns undo/selection/focus semantics. The plugin host only forwards the RPC; it
does not apply the edit.

The correct boundary is therefore:

- allowed: a plugin requests a validated edit through `editor.apply_edit`;
- not allowed: a plugin holds or borrows the Rust text model, mutates it
  directly, or bypasses capability/revision/undo/selection validation.

API v1 exposes `editor.apply_edit`; it does not expose separate
`insert_text`/`replace_range` methods. A future convenience wrapper in the host
must still end in the same validated transaction.

## Decision

### 1. Place code by trust, hot path, state ownership, and failure domain

The placement tests, in order:

1. **Trust boundary**: untrusted code goes to Luau in the sandboxed plugin host;
   privileged OS/policy work goes to Go; trusted editor state and invariants go
   to Rust.
2. **Hot path**: per-keystroke, layout, rendering, text model, LSP/DAP protocol
   state, and cursor/selection stay in-process Rust.
3. **State ownership**: the component that owns the authoritative state applies
   mutations; callers request them through a typed/validated interface.
4. **Failure domain**: plugin failure must not kill the editor; gateway failure
   must fail closed for `sys.*` while the editor remains usable; editor failure
   ends the session.
5. **Distribution**: trusted, performance-sensitive, source-level distribution
   features are Rust modules; user-authored, optional logic is Luau.

### 2. Placement matrix

| Capability | Rust | Go | Luau |
|---|---|---|---|
| Text model, undo, selection, cursor, commands | authoritative | no | no direct access |
| TUI, layout, rendering, theme, settings, keymap | authoritative | no | no |
| LSP client/protocol, DAP client/protocol | authoritative | process supervision only | no |
| Project model, workspace index, task/test model | authoritative | I/O/process execution only | no |
| File I/O, `openat2`, workspace confinement | requests | authoritative | no direct I/O |
| Network fetch, DNS/SSRF, package download/verify | requests/UI | authoritative | no direct network |
| Exec policy, process groups, exec runner | requests | authoritative | only `sys.exec` request through host |
| Native workspace watcher | consume events | authoritative | no |
| Plugin host, Luau VM, sandbox, editor RPC proxy | authoritative | no | no |
| Plugin commands/providers/events/UI | editor API | no | authoritative logic |
| Plugin text edits | validate/apply transaction | no | request via `editor.apply_edit` |
| Official Git/index/desktop/language modules | authoritative source-level | no | no |
| Control socket, `anvil-ctl`, `anvil-mcp` | authoritative | no | no |
| Terminal PTY / DAP adapter | trusted direct-spawn exception | no | no |
| Marketplace UI | authoritative | download/verify/store only | no |

### 3. Rust boundaries

Rust owns:

- `anvil-core`, `anvil-editor`, `anvil-session`, `anvil-tui`,
  `anvil-tui-kit`, `anvil-tui-theme`;
- `anvil-lsp-client`, `anvil-dap`, `anvil-project`, `anvil-task`,
  `anvil-workspace`, `anvil-runtime`, `anvil-control`, `anvil-ctl`,
  `anvil-mcp`;
- `anvil-plugin-host`, `anvil-module`, and official `anvil-mod-*` crates.

Rust must not:

- implement a second filesystem/exec/network policy path that can disagree with
  the gateway;
- execute untrusted plugin code in the editor process;
- put the text model, render loop, or LSP/DAP state behind a per-keystroke
  cross-process call;
- grant a native module ambient plugin capability or a plugin token;
- add a dynamic Rust ABI or load native modules from a workspace/marketplace.

### 4. Go boundaries

Go owns the per-session `anvil-gateway` and `anvil-exec-runner`:

- `openat2`-confined filesystem operations and chunked file I/O;
- native workspace watching;
- DNS validation, SSRF-constrained fetch, TLS and redirect policy;
- executable allowlist, argv policy, child process groups, timeouts, reaping;
- sanitized exec runner sandbox setup;
- package download, signature/digest verification, content-addressed store;
- LSP process start/supervision and stream forwarding;
- gateway-owned grant lookup, deadlines, cancellation, and failure closure.

Go must not:

- become the plugin runtime or host Lua/QuickJS;
- own editor text, cursor, selection, undo, view, or TUI state;
- parse or own LSP/DAP semantics beyond process supervision and transport;
- grant permissions on its own;
- execute tools directly from the gateway process instead of the exec runner;
- become a global daemon shared across sessions;
- absorb marketplace UI or editor policy orchestration.

### 5. Luau boundaries

Luau runs only inside the Rust `anvil-plugin-host` process. The host applies
Landlock/seccomp/`no_new_privs`/cgroup limits before loading plugin code and
passes a capability token by inherited FD.

Allowed Luau work:

- manifest-declared and dynamic commands;
- completion/formatter/test/provider handlers defined by the plugin API;
- activation/event handlers;
- `ui.notify`/`ui.status`;
- `editor.get_snapshot`, `editor.apply_edit`, `editor.set_mode`, and other
  capability-checked editor API calls;
- `sys.*` requests routed by the host to the gateway, never direct OS access.

Forbidden Luau work:

- direct filesystem, network, process, or environment access;
- holding or borrowing the Rust text model;
- mutating editor state without the editor API's capability, buffer, and
  revision validation;
- bypassing undo, selection, focus, or transaction semantics;
- emitting raw ANSI/OSC or terminal escape sequences;
- becoming the owner of core editing, rendering, LSP/DAP protocol, or policy;
- startup-critical failure surfaces that can prevent the editor from opening.

A plugin crash, timeout, or sandbox failure disables only that plugin. It must
not take down the editor, gateway, or other plugins.

### 6. Trusted native modules are not runtime plugins

Official Git, workspace index, desktop, LaTeX, and Typst modules are trusted
source-level Rust crates compiled into the distribution under
[ADR-0028](0028-module-contract.md).

They:

- use typed registration and the frozen module contract;
- receive no ambient plugin capability and no plugin token;
- perform I/O through the same session/gateway APIs as other callers;
- cannot be installed from a marketplace or loaded at runtime.

A feature belongs in a native module only when it is trusted, distribution-
scoped, performance-sensitive, and needs deeper integration than the plugin API
can safely expose. Otherwise it belongs in Luau or the core Rust API.

### 7. Protocol semantics stay in Rust; process supervision stays in Go

- LSP and DAP protocol clients, request state, capability checks, stale
  responses, and UI projections are Rust.
- Go's LSP component starts/supervises a process and forwards streams; it does
  not become a second LSP client.
- Terminal PTY and DAP adapter spawns remain trusted direct-spawn exceptions
  under [ADR-0065](0065-provider-protocols-and-execution-classes.md). They are
  not evidence for a generic process broker in Go or Luau.

### 8. A second plugin runtime needs its own ADR

QuickJS/TypeScript is not the shipped runtime today. If it is added:

- it belongs in the Rust plugin host, alongside or instead of Luau;
- it receives the same sandbox, token, capability, and editor-RPC treatment;
- it needs its own ADR covering dependency cost, packaging, isolation,
  compatibility, and test matrix;
- it must not be placed in Go, the editor process, or a privileged gateway.

### 9. New features state their placement

Every new feature/ADR that crosses a boundary states:

```text
language: Rust | Go | Luau
owner: which component owns the authoritative state
interface: typed Rust / JSON-RPC / gateway sys.* / plugin API
trust: trusted / privileged / untrusted
failure: what fails and what remains available
hot path: yes/no
```

A feature that cannot fill this table is not ready to implement.

## Consequences

Positive:

- New features have a predictable home instead of an ad-hoc language choice.
- Policy stays authoritative in the gateway; the editor does not grow a second
  policy implementation.
- Text edits from plugins remain capability- and revision-validated.
- The plugin host cannot silently become a mini-editor or privileged broker.
- Native modules and runtime plugins remain clearly distinct.

Negative:

- The three-language split has a real toolchain and IPC cost.
- Go gateway and Rust core must version and test their JSON-RPC boundary.
- Luau cannot be used for hot-path or core features, limiting plugin power.
- A second runtime (QuickJS) adds another dependency/test matrix.
- Plugin authors must understand capability and revision semantics rather than
  mutating text directly.

## Alternatives considered

### Move everything to Rust (rejected for now)

This removes the second toolchain but collapses the policy gateway and plugin
host into the editor trust boundary, or requires a Rust rewrite of the gateway.
ADR-0002 deliberately chose a separate per-session policy process; revisiting
it requires a new ADR with security and lifecycle evidence.

### Host Lua/QuickJS in Go (rejected)

cgo VM runtimes in the policy gateway blur sandbox ownership and add runtime
lifecycle to the policy process. The plugin host remains a Rust process.

### Let Lua edit the text model directly (rejected)

Plugins are untrusted. Direct text-model access would bypass capability,
revision, undo, selection, and transaction validation. `editor.apply_edit` is
the correct request boundary.

### Put LSP/DAP state in Go (rejected)

The gateway owns process lifecycle and I/O policy; it should not own editor UI
state or protocol semantics. Rust clients own the protocol state.

### Load trusted Rust modules from a marketplace (rejected)

ADR-0028 freezes a source-level module contract with no stable ABI and no
runtime loading. Marketplace-installed Rust modules would create a second
execution/trust model.

### Treat the plugin host as the plugin sandbox and policy owner (rejected)

The host is untrusted after compromise and is not the policy authority. The
kernel sandbox limits it; the gateway enforces `sys.*`. Neither may be skipped.

## Verification

- Architecture check rejects forbidden cross-crate dependencies and a second
  gateway/policy path.
- Plugin tests cover `editor.get_snapshot` → `editor.apply_edit` with
  `base_revision`, denied permissions, stale revisions, and undo behavior.
- Tool tests cover `sys.exec` policy, exec-runner failure, and no direct exec
  fallback.
- LSP tests keep protocol state in Rust and process supervision in Go.
- Sandbox tests cover plugin text-edit requests, direct fs/network/process
  denial, and capability-token separation.
- Control/MCP tests stay on the editor-owned control socket.
- README and plugin API documentation state the actual runtime (Luau) and
  distinguish the debug host surface from the public plugin API.
- New-feature ADRs include the placement table in section 9.

## References

- [Architecture: process and responsibility model](../architecture.md)
- [ADR-0002: Go Gateway Is a Per-Session Policy Gateway](0002-go-daemon.md)
- [ADR-0012: Plugin-Host Isolation](0012-plugin-host-isolation.md)
- [ADR-0028: Trusted Source-Level Module Contract](0028-module-contract.md)
- [ADR-0058: Sandbox Capability Profiles and Trust Boundaries](0058-sandbox-capability-profiles-and-trust-boundaries.md)
- [ADR-0065: Provider Protocols and Execution Classes](0065-provider-protocols-and-execution-classes.md)
- [Plugin API v1](../spec/plugin-api-v1.md)
- [Official trim-whitespace Luau plugin](https://github.com/GBLMX/Anvil/blob/main/plugins/official/trim-whitespace/main.luau)
