# ADR Index

Status: canonical index for architecture decision records. Accepted ADRs are
records; a later decision must supersede them rather than silently rewriting
their decision sections.

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-plugin-isolation.md) | Untrusted plugins run in a separate host process | Accepted |
| [0002](0002-go-daemon.md) | Go gateway is a per-session policy gateway | Accepted |
| [0003](0003-idl.md) | Lightweight IDL for the ten-method API | Accepted for v1 |
| [0004](0004-text-model.md) | Text model selected by benchmark | Superseded by ADR-0009 |
| [0005](0005-exec-policy.md) | No shell/pipeline; per-tool argument policy | Accepted; implemented |
| [0006](0006-upstream-dependencies.md) | Upstream dependency baseline | Accepted for Phase 0 |
| [0007](0007-jsonrpc-envelope-and-capability-token.md) | JSON-RPC envelope and capability token | Accepted; implemented |
| [0008](0008-selection-first-interaction.md) | Selection-first interaction model | Accepted |
| [0009](0009-text-model-snapshot-gate.md) | Text model snapshot gate and backend | Accepted |
| [0010](0010-cursor-and-snapshot-ownership.md) | Core owns coordinates; editor owns snapshots | Accepted; PR text benchmark gate amended by ADR-0081 |
| [0011](0011-workspace-chunked-file-io.md) | Workspace-scoped chunked file I/O | Accepted; implemented |
| [0012](0012-plugin-host-isolation.md) | Plugin-host isolation | Accepted; implemented |
| [0013](0013-kernel-distribution-boundary.md) | Rust kernel and distribution boundary | Accepted; baseline in ADR-0037 |
| [0014](0014-plugin-api-v1-freeze.md) | Plugin API v1 freeze | Accepted |
| [0015](0015-command-line-completion.md) | Command-line completion and popup | Phase 1/2 implemented; Phase 3 plugin completion pending |
| [0016](0016-render-style-layers.md) | Render style layers | Accepted |
| [0017](0017-plugin-activation-and-lifecycle.md) | Plugin activation and lifecycle | Accepted |
| [0018](0018-workspace-tree-watch.md) | Workspace tree watching | Accepted |
| [0019](0019-terminal-keyboard-enhancement.md) | Terminal keyboard enhancement | Accepted |
| [0020](0020-content-addressed-plugin-store.md) | Content-addressed plugin store | Accepted |
| [0021](0021-signed-plugin-index.md) | Signed plugin index, revocations, anti-rollback | Accepted; verifier/cache partial |
| [0022](0022-core-editing-completion.md) | Core editing completion and semantic ownership | Accepted; implemented |
| [0023](0023-internal-capability-closure.md) | Internal capability closure before public distribution | Accepted; closure audit ongoing |
| [0024](0024-tui-state-and-domain-boundaries.md) | TUI state composition, page state, and domain boundaries | Partially implemented; primitives split in ADR-0041; state/page extraction resumed by ADR-0074 |
| [0025](0025-lsp-and-language-breadth.md) | LSP surface and language breadth boundaries | Accepted; primary-root LSP clause superseded by ADR-0048 |
| [0026](0026-persistent-undo-decision.md) | Persistent undo is deferred and gated | Accepted |
| [0027](0027-distribution-composition-crate.md) | Standard distribution composition crate and two consumers | Accepted |
| [0028](0028-module-contract.md) | Trusted source-level module contract | Accepted |
| [0029](0029-git-module-extension-points.md) | Git module extension points | Accepted; implemented for 0.7.1 |
| [0030](0030-workspace-index-module.md) | Workspace index module extension points | Accepted; bounded index and module slice landed |
| [0031](0031-desktop-url-opener-module.md) | Desktop URL opener module | Accepted; initial URL-opener slice landed |
| [0032](0032-language-tooling-service.md) | Language tooling service slot | Accepted; implemented |
| [0033](0033-latex-language-provider.md) | LaTeX language provider | Accepted; provider and syntax highlighting landed |
| [0034](0034-release-signing-authority.md) | Hardware-backed public-release signing; offline YubiKey flow | Accepted; implemented 2026-12-08: internal CI signing, PIV packaging, backup YubiKey, multi-key official key set, local two-key offline ceremony, and CI-input handoff/verified publish for v0.8.0 |
| [0035](0035-plugin-wit-seams.md) | Plugin WIT contract from editor seams | Proposed |
| [0036](0036-typst-language-provider.md) | Typst language provider and feature-gated grammar | Accepted; implemented 2026-11-13 |
| [0037](0037-kernel-api-baseline.md) | Kernel API baseline during internal polish | Accepted |
| [0038](0038-project-settings-trust.md) | Project settings are trust-gated | Accepted |
| [0039](0039-plugin-event-transport.md) | Plugin event transport and interaction boundary | Proposed |
| [0040](0040-helix-keymap-compatibility.md) | Helix-compatible keymap preset and shared command contexts | Accepted; alias preset superseded |
| [0041](0041-tui-primitive-extraction.md) | TUI primitive extraction | Accepted |
| [0042](0042-selection-first-session-frontend.md) | Selection-first core, headless session, thin frontend | Accepted |
| [0043](0043-plugin-api-1-1.md) | Plugin API 1.1 capability and selection contract | Proposed |
| [0044](0044-watcher-transport.md) | Keep bounded polling watcher; record inotify comparison | Superseded by ADR-0046 |
| [0045](0045-settings-patch-layers.md) | Sparse settings layers, provenance, and a metadata registry | Accepted; implemented 2026-11-16 |
| [0046](0046-full-workspace-watch.md) | Full workspace watch coverage through the gateway | Accepted; implemented 2026-11-17; supersedes ADR-0044 transport decision |
| [0047](0047-file-tree-navigation-and-refresh.md) | File tree navigation and incremental refresh | Accepted; implemented |
| [0048](0048-per-root-language-tooling-and-lsp-workspace.md) | Per-root language tooling and LSP workspace configuration | Accepted; implemented 2026-11-16 |
| [0049](0049-editor-control-plane.md) | Editor control plane and MCP adapter boundary | Accepted; implemented 2026-11-17 |
| [0050](0050-discovery-first-language-packs.md) | Discovery-first defaults and compiled language packs | Accepted; implemented 2026-11-19 |
| [0051](0051-external-editor-reference-models.md) | External editor reference models for UX and language support | Proposed |
| [0052](0052-language-tool-setup-and-source-resolution.md) | Explicit language tool setup and per-tool source resolution | Accepted; native providers and setup profiles implemented; managed downloads deferred |
| [0053](0053-settings-scopes-and-language-overlays.md) | Explicit settings scopes, language overlays, and registry completeness | Accepted; implemented 2026-11-19; profile ownership amended by ADR-0076 |
| [0054](0054-file-picker-query-and-index-lifecycle.md) | File picker query, ranking, and index lifecycle | Accepted; implemented 2026-11-19 |
| [0055](0055-start-dashboard-actions-and-context.md) | Start dashboard actions, focus, and contextual recents | Accepted; implemented 2026-11-19 |
| [0056](0056-mcp-dual-era-protocol-and-tool-contract.md) | MCP dual-era protocol and structured tool contract | Accepted; implemented 2026-11-20; legacy floor narrowed 2026-11-24 |
| [0057](0057-tui-surface-model-and-focus-contract.md) | TUI surface model and focus contract | Accepted; core implemented 2026-11-20 |
| [0058](0058-sandbox-capability-profiles-and-trust-boundaries.md) | Sandbox capability profiles and trust boundaries | Accepted; implemented 2026-11-20 |
| [0059](0059-public-docs-boundary-and-deferred-navigation.md) | Public docs boundary, accessibility gates, and deferred navigation/search | Accepted; docs entry and checks implemented 2026-11-20 |
| [0060](0060-release-checksum-signing-authority.md) | Release checksum signing for internal candidates and the public authority boundary | Accepted; internal candidate policy 2026-11-20 |
| [0061](0061-workspace-navigation-and-root-boundary.md) | Distinguish recent session workspaces from current-session roots | Accepted; process handoff implemented 2026-11-20 |
| [0062](0062-workspace-process-handoff.md) | Switch session workspaces by replacing the process after session save | Accepted; implemented 2026-11-20 |
| [0063](0063-command-architecture-and-execution-boundary.md) | Stable command identities, shared capability policy, and bounded effects | Accepted; core implemented |
| [0064](0064-multi-root-routing-and-ownership.md) | Route file, tree, search, and Git work by owning root | Accepted; implemented |
| [0065](0065-provider-protocols-and-execution-classes.md) | UI-neutral providers with data-only, one-shot, LSP, and DAP execution classes | Accepted; implemented |
| [0066](0066-bounded-background-task-lifecycle.md) | Bounded task ownership, cancellation, and deterministic shutdown | Accepted; implemented |
| [0067](0067-settings-file-hot-reload.md) | Poll settings and language files, preserve last-good config, defer while Settings is open | Accepted; implemented 2026-11-20 |
| [0068](0068-tui-visual-language-and-markers.md) | Shared TUI glyph vocabulary, file icon routing, and panel conventions | Accepted; shared glyphs and file icons implemented 2026-11-20 |
| [0069](0069-single-yubikey-0-7-0-exception.md) | One YubiKey with separate plugin and checksum keys for 0.7.0 | Historical; the 0.7.0-only exception no longer applies; a second YubiKey is available as of 2026-12-08, and ADR-0034's two-device rule governs 0.8.0+ |
| [0070](0070-ide-extension-contributions-and-execution-trust.md) | IDE integration descriptors and extension execution trust | Accepted; descriptor and grant contract implemented |
| [0071](0071-tui-terminal-capability-and-frame-delivery.md) | TUI terminal capability and frame delivery upgrade | Accepted; terminal profile, synchronized draw, keyboard normalization, and wide-character truncation implemented |
| [0072](0072-opt-in-osc52-clipboard-fallback.md) | Opt-in OSC 52 clipboard write fallback | Accepted; implemented 2026-11-23 |
| [0073](0073-tui-motion-and-transition-boundary.md) | TUI motion and transition boundary | Accepted; overlay and alert enter fades implemented; TachyonFX deferred |
| [0074](0074-anvil-tui-state-decomposition-and-crate-boundary.md) | Anvil-TUI state decomposition, dependency direction, and conditional crate extraction | Accepted; partially implemented: command-palette page state and ThemePreviewGuard landed 2026-12-11; remaining page/domain extraction pending |
| [0075](0075-settings-environment-compatibility-surface.md) | Settings environment compatibility surface | Accepted; implemented 2026-12-09 |
| [0076](0076-built-in-lsp-profile-scope.md) | Built-in LSP profile scope | Accepted; implemented 2026-12-11: core-only built-in catalog, explicit/setup profiles, and doctor reporting landed |
| [0077](0077-benchmark-only-text-backends.md) | Benchmark-only text backends | Accepted; implemented 2026-11-24 |
| [0078](0078-gateway-authorization-scopes-and-audit.md) | Gateway authorization scopes, trust sources, and audit | Proposed; not scheduled for 0.8.0; implementation deferred to the plugin platform after the release candidate exits (ADR-0021, ADR-0034, ADR-0058, ADR-0070) |
| [0079](0079-document-view-ownership-for-tui-buffers.md) | Document and view ownership for TUI buffers | Accepted; shared document/view store implemented 2026-11-27 |
| [0080](0080-release-cadence-and-synchronization.md) | Release cadence, freeze policy, and synchronization rails | Accepted; PR benchmark gate amended by ADR-0081 |
| [0081](0081-stable-pr-benchmark-gate.md) | Stable PR text benchmark gate | Accepted; implemented 2026-11-27 |
| [0082](0082-capability-gated-lsp-actions.md) | Capability-gated LSP actions and buffer-local presentation toggles | Accepted; implemented 2026-12-08 |
| [0083](0083-settings-merge-and-local-layer.md) | Explicit settings merge and a user-local polish layer | Accepted; implemented 2026-12-11: local layer, provenance, and merge policy landed |
| [0084](0084-palette-first-visual-surface.md) | Palette-first visual surface and UI polish discipline | Accepted; partially implemented 2026-12-11: profiles/16-color/NO_COLOR/palette gate landed; polish batches pending |
| [0085](0085-tool-catalog-and-runtime-guarantees.md) | Declarative tool catalog and runtime guarantees | Accepted; partially implemented 2026-12-11: catalog/reporting/environment row landed; required-tool/version probes pending |
| [0086](0086-adr-ownership-and-review.md) | ADR ownership and review-after metadata | Accepted; implemented 2026-12-08; legacy Owner/Review-after backfill continues opportunistically until 2027-01-31 |
| [0087](0087-line-number-modes-and-document-scoped-folding.md) | Configurable line numbers and document-scoped folding | Proposed; not implemented |
| [0088](0088-tui-render-pipeline-and-visual-capability-boundary.md) | TUI render pipeline and visual capability boundary | Proposed; not implemented |
| [0089](0089-feature-maturity-targets-and-anvil-positioning.md) | Feature maturity targets and Anvil positioning | Proposed; not implemented |
| [0090](0090-rust-go-luau-placement-boundaries.md) | Rust, Go, and Luau placement boundaries | Proposed; not implemented |
| [0091](0091-luau-first-plugin-portfolio-and-api-sequencing.md) | Luau-first plugin portfolio and API sequencing | Proposed; not implemented |

## Status Tracking

The table above is the human view. The source of truth is each ADR's
`- Status:` line; keep the two in sync.

New ADRs also carry `Owner` and `Review after` from
[ADR-0086](0086-adr-ownership-and-review.md): the owner is a GitHub handle or
team, and the review date is a trigger rather than an expiry. ADRs 0001-0085
may omit both during the legacy backfill; new records default to `@GBLMX` and
`Date + 180 days`.

```bash
python3 scripts/adr-status.py          # Markdown status table
python3 scripts/adr-status.py --json   # machine-readable output
python3 scripts/adr-status.py --check  # CI drift check
```

`--check` verifies index/SUMMARY coverage, decision-class agreement,
supersession links, and owner/review-after metadata for ADR-0086+.
Implementation-state drift and overdue reviews are warnings.

## Numbering Rule

- One immutable number per accepted decision.
- A new ADR must link the ADRs it supersedes or depends on.

## External References Rule

- If an ADR's analysis used external documentation, specifications, source
  code, benchmarks, or other web material, the ADR must contain a
  `## References` section.
- Record the exact source with a full `https://` URL, not only a title, bare
  domain, search result, or local mirror.
- State briefly what each source supports when the connection is not obvious.
- Local Anvil documents may be cited alongside external references, but they do
  not replace the external URL for an external claim.
- Omit the section only when no external material informed the decision.

## Versioning Rule

ADR identity and ADR revision are separate:

- The file name (`0042-selection-first-session-frontend.md`) and number
  (`ADR-0042`) are immutable.
- New and revised ADRs carry `- Version: x.y.z`.
- ADRs without a `Version` field are legacy entries at `1.0.0`.
- A new ADR starts at `1.0.0`.

This policy applies from 2026-11-15. Earlier revisions remain `1.0.0` until
their next substantive update.

Bump rules:

| Change | Version |
|---|---|
| Initial accepted decision | `1.0.0` |
| Implementation/status/boundary update without changing the decision | `1.1.0` |
| Wording, links, or formatting | `1.1.1` |
| In-place re-acceptance of the same decision | `2.0.0`; discouraged |

Supersession never bumps the old ADR's major version. The old ADR keeps its
`1.x.y` version and becomes `Superseded by ADR-NNNN`; the replacement ADR
starts at `1.0.0`.

Version axes are independent:

| Axis | Example | Meaning |
|---|---|---|
| Product version | `0.6.0` | workspace/Cargo version |
| Plan slice | `0.6.0.1` | internal planning label, not semver |
| ADR version | `1.0.0` | one ADR document/decision revision |

`0.6.0.x` labels are not releases and not semver tags. Do not treat a four-part
planning label as a Cargo or ADR version.

## Template

- [ADR template](../templates/adr.md)
