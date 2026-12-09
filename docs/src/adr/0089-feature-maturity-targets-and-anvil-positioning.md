# ADR-0089: Feature Maturity Targets and Anvil Positioning

- Status: Proposed; not implemented
- Version: 1.0.0
- Date: 2026-12-09
- Owner: @GBLMX
- Review after: 2027-06-07
- Related: [ADR-0025](0025-lsp-and-language-breadth.md),
  [ADR-0026](0026-persistent-undo-decision.md),
  [ADR-0032](0032-language-tooling-service.md),
  [ADR-0048](0048-per-root-language-tooling-and-lsp-workspace.md),
  [ADR-0058](0058-sandbox-capability-profiles-and-trust-boundaries.md),
  [ADR-0063](0063-command-architecture-and-execution-boundary.md),
  [ADR-0070](0070-ide-extension-contributions-and-execution-trust.md),
  [ADR-0071](0071-tui-terminal-capability-and-frame-delivery.md),
  [ADR-0073](0073-tui-motion-and-transition-boundary.md),
  [ADR-0076](0076-built-in-lsp-profile-scope.md),
  [ADR-0078](0078-gateway-authorization-scopes-and-audit.md),
  [ADR-0079](0079-document-view-ownership-for-tui-buffers.md),
  [ADR-0080](0080-release-cadence-and-synchronization.md),
  [ADR-0082](0082-capability-gated-lsp-actions.md),
  [ADR-0084](0084-palette-first-visual-surface.md),
  [ADR-0085](0085-tool-catalog-and-runtime-guarantees.md),
  [ADR-0087](0087-line-number-modes-and-document-scoped-folding.md),
  [ADR-0088](0088-tui-render-pipeline-and-visual-capability-boundary.md)
- Supersedes:
- Superseded by:

## Context

Anvil has reached a split identity:

- its editing core, LSP main path, Git, terminal/task integration, control
  surface, security boundary, and large-file performance are already credible;
- its platform layer, plugin ecosystem, visual accessibility, remote workspace,
  and debugger depth are not yet at the same level;
- public documentation sometimes describes the first group as if it also
  describes the second.

At the same time, the editor market has three different reference points:

- **Neovim** is a programmable modal editor with a large plugin ecosystem,
  built-in LSP/tree-sitter/terminal, and a 0.12 release that moved more common
  features into the core;
- **Helix** is a batteries-included modal editor with built-in LSP,
  tree-sitter, fuzzy navigation, multiple selections, and no plugin system; its
  community discussions show that navigation history, plugin extensibility,
  release cadence, and completeness still matter;
- **Zed** is a GPU GUI editor whose identity includes AI agents, collaboration,
  remote development, debugger, Git, tasks, terminal, and extensions.

A feature-count race against all three produces the wrong editor. Anvil is not
a Neovim-compatible distribution, a Zed clone, or a GUI. It needs an explicit
position and maturity scale so that features are judged by their actual state,
not by presence in a README.

The 0.8.0 audit can be summarized as:

| Layer | Current assessment |
|---|---|
| editing core | M3: daily-driver quality for Linux TUI use |
| LSP/Git/performance | M2–M3: strong main path, edge gaps |
| plugin framework | M2: sandbox/API exists, ecosystem does not |
| visual/accessibility | M2: truecolor/256 and themes, but 16-color/`NO_COLOR`/full contrast pending |
| project/remote/debug depth | M1–M2: IDE-platform plan active, remote later |
| AI/collaboration | M0: not a current product surface |
| docs/release | M2: excellent detail, but stale status claims reduce trust |

Failure mode if deferred: every roadmap discussion reopens the same questions
(should Anvil chase Zed AI? should it clone Neovim? is plugin ecosystem a 1.0
gate?), documentation claims drift ahead of implementation, and effort goes to
feature-count parity instead of the editor's actual identity.

## Decision

### 1. Position Anvil as a Linux-first terminal editor with IDE depth and a capability-scoped plugin host

Primary user and target:

- a developer working primarily in a local Linux terminal or over SSH/tmux;
- modal editing is preferred, but the editor must be usable before a large
  personal plugin configuration exists;
- the project may have multiple roots and needs LSP, Git, search, terminal,
  tasks, tests, and a basic debugger in the same surface;
- safety and performance are part of the product, not afterthoughts.

Anvil is **not** targeting:

- Vimscript compatibility or a Neovim-compatible Lua configuration runtime;
- a GPU/GUI editor, Zed-style multiplayer, or an AI-agent-first workflow;
- Windows/macOS in v1;
- a plugin runtime inside the editor process;
- a dynamic Rust ABI or marketplace-installed Rust modules;
- image protocols, OSC 8, or OSC 52 clipboard writes in the default surface.

A future AI/collaboration/remote-workspace surface requires a separate ADR and
a product decision. It is not implied by “modern editor”.

### 2. Maturity is explicit and evidence-based

Every feature and release slice declares two ratings:

| Rating | Meaning |
|---|---|
| M0 | absent or deliberately deferred |
| M1 | prototype, hidden, or feature-gated |
| M2 | usable with documented gaps |
| M3 | daily-driver: errors, cancellation, stale state, tests, docs, and real-surface smoke cover it |
| M4 | hardened/differentiated: measured advantage over the peer baseline |
| U0–U4 | analogous user-facing usability scale |

Rules:

- A feature is not M3 because it exists. M3 requires focused tests, failure and
  cancellation coverage, user documentation, and a real-surface smoke.
- M4 requires a comparative measurement or a security/trust argument, not a
  design claim.
- A feature may be M3 in implementation and U2 in usability (for example a
  complete Git engine without a branch/worktree workflow); both ratings are
  reported.
- A slice that cannot state its target level is not ready to start.
- The scorecard is part of release review, not a separate marketing artifact.

### 3. Target levels for 1.0

1.0 is a **Linux daily-driver release**, not an ecosystem-parity release.

Gates:

- every table-stakes area is at least M2 and U2;
- no table-stakes area remains M0/M1;
- M3 in editing core, LSP main path, Git, performance, security/release, and
  the control/MCP surface;
- M2 in terminal/tasks/basic DAP, multi-root/workspace, plugin framework,
  visual accessibility, and folding/line-number presentation;
- plugin API v1, sandbox, install/enable/disable/rollback are stable, but a
  public marketplace is not a 1.0 gate;
- status documentation matches the ADR index and release trees;
- the 1.0 release has a published maturity scorecard and known-issues ledger.

1.0 may ship with:

- plugin ecosystem at M1/U1 if the framework and sandbox are stable;
- remote workspace absent;
- DAP lacking S6 depth;
- tree-sitter text objects/folds below M3;
- visual capability at M2, not M3.

It must not ship by silently relabeling those gaps as complete.

### 4. Post-1.0 platform targets

1.x closes the platform gaps in this order:

1. plugin ecosystem/public SDK/package management/marketplace at M2–M3;
2. tree-sitter text objects and document-scoped folding at M3;
3. project model, Go/BSP adapters, run/test configurations at M3;
4. DAP depth: conditional/log breakpoints, exception filters, multi-session,
   REPL;
5. remote workspace with explicit trust and no cross-root grant reuse;
6. visual capability at M3: 16-color, `NO_COLOR`, `TERM=dumb`, full-token
   contrast and polish;
7. LSP capability breadth: dynamic registration, folding capability, selection
   range, linked editing, on-type formatting, document color, workspace
   diagnostics where the server supports them;
8. broad language/tool coverage only where the shared tool catalog and setup
   path can support it.

AI, collaboration, GPU rendering, and image protocols remain separate product
decisions. They are not automatic 1.x commitments.

### 5. Feature tiers drive priority

| Tier | Rule | Examples |
|---|---|---|
| P0 table stakes | cannot be below M2 at 1.0 | editing, LSP, search, Git, terminal/tasks, workspace, themes/accessibility, performance, release |
| P1 peer parity | required for long-term comparison | plugin ecosystem, tree-sitter text objects/folds, debugger depth, project model, remote, LSP breadth |
| P2 differentiator | only with a measured advantage and ADR | sandbox/security, control/MCP, performance at large files, future AI/collaboration |

Do not spend P2 effort while a P0 area is M1. Do not call a P1 feature “done”
because a P0-shaped demo exists.

### 6. Evidence and documentation are part of maturity

- `README.md`, `ROADMAP.md`, `docs/src/index.md`, the ADR index, and the
  active plan status must agree.
- A landed ADR is moved to its new status and date; a deferred feature says
  “deferred”, not “planned” or “landed”.
- The known-issues ledger records user-visible limitations and resolved bugs.
- A release scorecard reports M/U per area, the test/ignored-test counts, the
  performance gate result, and the real-surface smoke set.
- The first post-acceptance action is a status audit: fix stale claims before
  adding another feature.

Known current drifts to resolve under this ADR:

- README’s “0.8.0 release candidate” status while the roadmap records v0.8.0
  as published;
- ROADMAP’s “ADR-0082–ADR-0085 unimplemented” wording while ADR-0082 is landed;
- README’s “not a public plugin API” wording versus the frozen plugin API v1
  wire contract; the difference between the debug host surface and the plugin
  API must be explicit.

### 7. No broad L4 race

Anvil may claim L4 only where it can demonstrate a concrete advantage:

- sandboxed capability model and token/gateway separation;
- large-file latency and bounded memory;
- control/MCP integration;
- deterministic release/signing/provenance.

It does not claim L4 for feature count, theme count, language count, AI, or
collaboration. Those are peer or optional dimensions.

## Consequences

Positive:

- Roadmap decisions have a stable target instead of reacting to each competitor
  release.
- Users can distinguish “usable today” from “platform ambition”.
- Plugin, visual, project, remote, and debugger work is sequenced rather than
  competing for the same release gate.
- Release notes and ADR status become trustworthy.

Negative:

- Anvil explicitly declines some Zed/Neovim parity expectations.
- Plugin ecosystem and remote workspace arrive later than a feature-count
  roadmap would imply.
- M/U scoring adds review work and requires honest self-assessment.
- 1.0 may ship while the plugin marketplace is still small.

## Alternatives considered

### Chase Zed’s AI/collaboration/GPU feature set (rejected)

That changes the product category and would displace the terminal, sandbox, and
Linux-first work. AI/collaboration need separate decisions, not a checkbox.

### Become a Neovim-compatible distribution (rejected)

Vimscript/Lua compatibility and a plugin ecosystem with Neovim’s history are a
different product. Anvil’s Lua/TS plugin host is capability-scoped, not a
Neovim clone.

### Copy Helix’s no-plugin, batteries-included model (rejected)

Helix proves a complete built-in editor can succeed without plugins, but Anvil
already has a sandboxed plugin host and distribution model. Dropping it would
discard the strongest security/differentiation work.

### Declare 1.0 from the 0.8 feature list (rejected)

Feature presence is not maturity. The audit shows missing visual accessibility,
plugin ecosystem, project/remote depth, and documentation drift.

### Keep the current broad roadmap and decide priorities per release (rejected)

That is the current failure mode: every competitor comparison resets the
priority order and leaves P0/P1/P2 ambiguous.

## Verification

- A release scorecard exists for every release and uses the M/U scale.
- 1.0 table-stakes gates are checked explicitly; no table-stakes M0/M1 remains.
- Each M3 claim has focused tests, failure/cancellation coverage, docs, and a
  real-surface smoke.
- M4 claims include comparative measurements or a threat-model argument.
- README/ROADMAP/index/ADR/plan statuses pass `scripts/adr-status.py --check`
  and `scripts/docs-check.py`.
- The 0.8 status drifts listed above are corrected or explicitly marked.
- Plugin, visual, tree-sitter, project, DAP, and remote claims have their own
  ADR/plan gates; this ADR does not declare them implemented.
- 1.0 release checklist includes the scorecard, known issues, performance
  gates, signed artifacts/provenance, and installed-layout smoke.

## References

- [Helix editor](https://helix-editor.com/) — built-in LSP, tree-sitter,
  fuzzy navigation, multiple selections, and no plugin system.
- [Helix plugin-system discussion](https://github.com/helix-editor/helix/discussions/3806)
  — the community's plugin expectation and the project's stated position.
- [Helix discussion on missing features](https://github.com/helix-editor/helix/discussions/15733)
  — navigation history, plugin extensibility, release cadence, and completeness
  as user-retention concerns.
- [Neovim 0.12 notable changes](https://neovim.io/doc/user/news-0.12/) —
  built-in LSP completion/inline completion/code lens/workspace diagnostics,
  tree-sitter, terminal, and `vim.pack`.
- [Zed documentation](https://zed.dev/docs/) — AI, collaboration, terminal,
  tasks, debugger, Git, language support, and extensions as Zed's product
  surface.
- [Anvil IDE platform plan](../plans/active/ide-platform-plan.md) — project,
  workspace index, DAP, remote, and distribution workstreams.
- [Anvil performance baseline](../performance.md) — first frame, scroll, and
  large-file gates.
- [Anvil 0.9.x plan](../plans/active/0.9.x-plan.md) — active slice status and
  acceptance.
