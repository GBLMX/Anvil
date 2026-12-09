# ADR-0088: TUI Render Pipeline and Visual Capability Boundary

- Status: Proposed; not implemented
- Version: 1.0.0
- Date: 2026-12-09
- Owner: @GBLMX
- Review after: 2027-06-07
- Related: [ADR-0016](0016-render-style-layers.md),
  [ADR-0024](0024-tui-state-and-domain-boundaries.md),
  [ADR-0057](0057-tui-surface-model-and-focus-contract.md),
  [ADR-0068](0068-tui-visual-language-and-markers.md),
  [ADR-0071](0071-tui-terminal-capability-and-frame-delivery.md),
  [ADR-0073](0073-tui-motion-and-transition-boundary.md),
  [ADR-0074](0074-anvil-tui-state-decomposition-and-crate-boundary.md),
  [ADR-0079](0079-document-view-ownership-for-tui-buffers.md),
  [ADR-0082](0082-capability-gated-lsp-actions.md),
  [ADR-0084](0084-palette-first-visual-surface.md)
- Supersedes:
- Superseded by:

## Context

Anvil's terminal lifecycle is already in place: `TerminalSession` owns the
alternate screen, raw mode, focus/mouse/paste reporting, keyboard enhancement,
synchronized output, truecolor detection, and terminal restoration. The TUI
draws only when `model.file.dirty` is set, uses Ratatui 0.30.2 double buffering
and cell diff, and lays out only the visible viewport.

The remaining render work has two different axes:

1. **CPU frame construction**: build the visible frame with fewer duplicate
   layouts, per-cell widgets, allocations, and full-collection scans.
2. **Visual surface**: choose colors, glyphs, borders, contrast, motion, and
   terminal capabilities consistently across every surface.

Treating only one axis as "rendering" produces a narrow or inconsistent
upgrade: a faster frame with unreadable 16-color output is not a rendering
upgrade, and a new palette that rebuilds every visible line twice per frame is
not one either.

### Frame construction

Current evidence:

- `render/editor.rs` renders the gutter, then `visible_lines`, then calls
  `visible_rows` again for indentation guides. `visible_gutter` and
  `visible_lines` each compute their own rows, so one frame performs the
  viewport/fold/wrap/code-lens walk at least three times.
- Indentation guides, multi-cursor markers, and similar decorations are
  rendered as one-cell `Paragraph` widgets. A 40-row viewport with several
  indent levels can issue hundreds of widget renders for a few glyphs.
- `wrap_segments` is recomputed on every call; it has no cache keyed by
  document revision and width.
- `tree_rollups` walks every tree entry on every frame even though only the
  visible tree rows are painted.
- `line_in_code_block` scans the syntax highlights for each visible line.
- Search matches, diagnostics, semantic tokens, document highlights, and
  bracket ranges are filtered against every visible line on every frame.
- The event loop processes one input event and redraws; a burst can construct
  the same static frame multiple times.

The existing benchmark baseline remains the reference:

```text
100 MB single-line render, cursor at end  1 ms
100 MB first frame                        122 ms
PTY key-to-screen p99                     595 µs
PTY scroll p99                            721 µs
PTY search p99                            28.3 ms
```

The frame gates do not change: normal first frame `<= 10 ms`, 100 MB scroll
frame p99 `<= 33 ms`, and no full-document layout per frame.

### Visual surface

- `TerminalProfile` records keyboard enhancement, synchronized output, focus,
  mouse, paste, and truecolor. It does not yet expose a single
  truecolor/256/16/monochrome/dumb visual profile.
- `anvil-tui-theme` quantizes RGB to ANSI-256 when truecolor is unavailable and
  has WCAG-AA tests for several text tokens. ADR-0084 is accepted but still
  pending: nearest-16 quantization, `NO_COLOR` as a color contract,
  `TERM=dumb` static behavior, full-token contrast, palette-only enforcement,
  and the risk-batched polish plan are not implemented.
- ADR-0068's shared glyph vocabulary and border conventions are implemented;
  remaining visual work is focus-border and surface polish, not a new visual
  language.
- ADR-0073 allows only bounded transition fades. TachyonFX, shadows, gradients,
  glow, and decorative full-screen effects remain outside the default build.
- ADR-0071 keeps image protocols, OSC 8 hyperlinks, and OSC 52 clipboard writes
  outside the default editor surface. They require a separate capability,
  fallback, and security decision.

Failure mode if deferred: every frame repeats viewport work and per-cell widget
construction; cache keys drift across buffers; 16-color and `NO_COLOR` users get
an unreadable or unrequested surface; and rendering changes reopen backend,
palette, and effect questions that existing ADRs already settled.

## Decision

### 1. Keep Ratatui/Crossterm and split the renderer into two owned layers

The renderer has two layers:

- **frame construction** in `anvil-tui`: viewport layout, visible lines,
  decorations, overlays, and buffer composition;
- **visual capability**: palette and contrast in `anvil-tui-theme`; terminal
  profile and frame delivery in `anvil-tui-kit`; shared glyph and panel
  vocabulary remains in `anvil-tui` (`art.rs`, `render.rs`) under ADR-0068.

The Crossterm backend and Ratatui terminal remain. No custom backend, terminal
damage tracker, or image protocol is introduced by this ADR. ADR-0071 remains
the owner of terminal capabilities and frame delivery; ADR-0084 remains the
owner of palette/color capability. This ADR constrains how the renderer
consumes them.

### 2. Compute one viewport layout per frame

`anvil-tui` computes one `FrameLayout` per draw from document/view state:

- visible `DisplayRow`s;
- source-row map for gutter and cursor placement;
- current line;
- gutter digits/width;
- wrap segments;
- fold/code-lens visibility relevant to the visible viewport.

The gutter, text lines, indentation guides, and decorations consume that
layout. They do not call `visible_rows`, `wrap_segments`, or `current_line`
again for the same frame.

The layout remains viewport-only. A full-document layout or a full-document
style pass stays forbidden by the existing frame gates.

### 3. Decorations write the buffer directly

Indentation guides, selection markers, multi-cursor markers, fold affordances,
and similar single-cell decorations write cells with `Buffer` APIs such as
`set_string`/`cell_mut` instead of constructing a widget per cell.

Rules:

- text content and syntax composition still follow ADR-0016's style layering;
- decoration styles come from `anvil-tui-theme` roles, never local color
  fallbacks;
- direct writes must preserve wide-cell and grapheme boundaries;
- headless snapshot tests compare the resulting cells, not widget call counts;
- a decoration that needs layout interaction remains a widget only when a
  direct write would duplicate clipping or wrapping logic.

### 4. Cache only derived display data, with explicit keys

Allowed caches in the first implementation:

- wrap segments;
- tree rollups and rendered tree rows;
- gutter digits/current-line values;
- per-line indexes for search, diagnostics, semantic tokens, document
  highlights, and bracket ranges;
- code-block line intervals;
- optionally, base syntax/tab-expanded spans, separate from ephemeral
  selection/search/diagnostic overlays.

Every cache declares its key and ownership:

```text
(document id/path, editor revision, viewport width/height, hscroll,
 wrap width, fold state, syntax revision, LSP presentation toggles,
 theme revision, visual profile)
```

Rules:

- no full-frame cache;
- no cache may retain editor text borrowed across a revision;
- no cross-buffer cache without the document path/identity in the key;
- visual profile, theme, high-contrast, `NO_COLOR`, and reduced-motion changes
  invalidate visual caches;
- cache memory is bounded by the viewport and the active document, not an
  unbounded global history;
- every cache addition includes an invalidation test and a stale-render test;
- if a cache cannot state a complete key, it is not added.

Caches are implemented only after the render profile shows the corresponding
cost. Speculative line caching is not part of the first slice.

### 5. Resolve one read-only visual profile at startup

Renderers consume one read-only visual profile resolved at startup from
terminal/environment state:

| Profile | Behavior |
|---|---|
| truecolor | exact palette colors |
| ansi256 | nearest indexed palette color |
| ansi16 | nearest basic ANSI color |
| monochrome (`NO_COLOR`) | no color escapes; preserve layout, markers, focus, selection, and diagnostics |
| dumb (`TERM=dumb`) | static, no-color surface; no motion or color-dependent affordance |

The concrete quantization and contrast rules are ADR-0084's decision. This ADR
requires:

- one profile owner and one resolution point, not per-widget detection;
- render code reads semantic `Theme` roles, never raw `Color::Rgb`/ANSI values;
- direct-buffer decorations use the same roles and contrast rules;
- no color-only signal for focus, selection, error, or progress;
- `doctor` reports the active profile and the reason for degradation;
- profile changes do not mutate persisted settings.

### 6. Motion, effects, images, and OSC remain bounded

- Motion uses ADR-0073's post-render, bounded, event-driven transition layer.
  Closing remains immediate; no ambient animation; no default TachyonFX.
- Shadows, gradients, glow, and decorative transparency are not part of this
  renderer.
- Image protocols (Kitty/Sixel/iTerm2), OSC 8 hyperlinks, and OSC 52 clipboard
  writes remain outside the default surface. A future capability requires a
  separate ADR covering detection, tmux/SSH fallback, escape safety, and tests.
- A render optimization may not bypass the visual profile. Direct cell writes
  still honor contrast, monochrome, and ASCII fallback.

### 7. Batch only already-queued input, and measure every frame layer

- The event loop remains the only loop. It does not add a fixed 60 FPS timer or
  idle redraw.
- After one input event, the loop may drain input events that are already
  queued before drawing. It must not sleep to manufacture a batch; a single
  key's key-to-screen latency cannot regress.
- Motion keeps its bounded 16 ms poll deadline only while a transition is
  active.
- `ANVIL_RENDER_PROFILE=1` records per-section timings: layout, gutter, visible
  lines, decorations, tree, overlays, view construction, terminal draw, and
  flush. The records include p50/p99 and row/widget/span counts.
- A render benchmark measures view construction separately from
  `TerminalSession::draw` using a 120x40 `TestBackend`, plus a PTY smoke for
  synchronized output. It covers small files, a 100 MB single-line file,
  soft-wrap, folds, search, diagnostics, and the tree.
- The existing first-frame and scroll gates remain unchanged. Profiling and
  benchmarks precede each cache/optimization slice.

### 8. Visual polish follows one surface plan

Visual changes that are not frame-construction work use ADR-0084's
risk-batched plan and ADR-0068's shared primitives:

- fix the shared theme role or panel primitive before patching individual
  widgets;
- one scrollbar source and one notification surface per context;
- focus borders use the shared focused-panel primitive;
- confirm/prompt behavior is never blocked by a decorative surface;
- every batch has a headless snapshot and a real TUI/tmux check;
- `scripts/tui-metrics.sh --check` remains a gate.

## Consequences

Positive:

- Viewport layout, fold lookup, and wrap work happen once per frame instead of
  several times.
- Per-cell decorations stop paying widget construction costs.
- Caches have explicit ownership and invalidation, reducing stale cross-buffer
  rendering.
- CPU and visual upgrades share one contract instead of drifting apart.
- Existing backend, palette, motion, and image decisions remain intact.

Negative:

- Cache invalidation adds state and tests.
- Direct buffer writes are less self-documenting than widgets and need
  snapshot coverage.
- Frame coalescing adds an event-queue policy that must preserve input latency.
- Visual capability work depends on ADR-0084 implementation; this ADR cannot
  deliver the 16-color/monochrome surface by itself.
- The renderer remains viewport-immediate; it does not gain terminal-level
  partial painting or image support.

## Alternatives considered

### Replace Crossterm with a custom/partial renderer (rejected)

Ratatui already performs cell-level double-buffer diff. A custom backend adds
terminal coverage, cleanup, synchronized-output, and wide-cell risk for little
gain; ADR-0071 explicitly keeps Crossterm.

### Cache the entire frame (rejected)

Theme, profile, revision, folds, selection, search, diagnostics, overlays, and
viewport all invalidate a frame. A full-frame cache would either be stale or
have a larger key than the work it saves.

### Cache visible lines across documents (rejected)

Line content and style depend on document identity, revision, width, folds,
syntax, diagnostics, and presentation toggles. Cross-buffer reuse without the
full key caused the folding review to reject the same pattern.

### Optimize CPU without changing the visual surface (rejected as complete scope)

Frame latency can improve while 16-color and `NO_COLOR` terminals remain
unreadable. This ADR treats visual capability as part of rendering, not a
separate cosmetic track.

### Ship palette/effects changes without a frame plan (rejected)

A new palette or per-widget decoration can rebuild or restyle every frame. The
visual and CPU layers must be reviewed together.

### TachyonFX, shadows, or image protocols by default (rejected)

ADR-0073 defers the effect engine; ADR-0071 keeps images and OSC integrations
outside the default editor surface. Each needs its own dependency, security,
fallback, and performance decision.

### Fixed 60 FPS render loop (rejected)

The current dirty-frame loop has zero idle redraw and sub-millisecond input
latency. A fixed tick would repaint an unchanged surface and increase power
use.

## Verification

### Frame construction

- `ANVIL_RENDER_PROFILE=1` reports the named sections for at least 100 frames.
- A 120x40 `TestBackend` benchmark measures view construction and terminal draw
  separately for the fixture matrix above.
- The first-frame and 100 MB scroll p99 gates in `docs/src/performance.md` do
  not regress.
- A viewport-layout test asserts `visible_rows`/wrap/fold work is not repeated
  for gutter, text, and decorations in one frame.
- Direct-buffer decoration snapshots cover indent guides, multi-cursor
  markers, selection markers, wide characters, and clipping.
- Cache tests cover document switch, edit, scroll, soft-wrap width change,
  theme/high-contrast change, `NO_COLOR`, fold refresh, and LSP presentation
  toggles.
- Event-batch tests assert one frame for an already-queued burst and unchanged
  key-to-screen latency for a single key.
- No full-document layout on the render path.

### Visual surface

- Headless snapshots cover truecolor, ANSI-256, ANSI-16, monochrome, and
  `TERM=dumb`.
- `NO_COLOR` emits no color escape and preserves layout, focus, selection,
  markers, and diagnostics.
- Text, muted/dim, selection, status, border, and diagnostic tokens pass
  WCAG-AA in light and high-contrast modes.
- Raw color literals outside the theme/tests fail the static check.
- ASCII icon fallback and high-contrast rendering pass on every surface.
- `anvil doctor` reports the active profile and degradation reason.

### Real surface

- PTY smoke covers synchronized output enabled/disabled, startup, resize, quit,
  drop, and panic cleanup.
- tmux smoke covers palette, borders, `NO_COLOR`, and one motion transition.
- Reduced motion produces no extra idle frame and no tinted-cell residue.
- Image protocols and OSC 8/52 remain absent from the default surface.

### Repository checks

- `cargo test --workspace --no-fail-fast`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt --all -- --check`
- `scripts/architecture-check.sh`
- `scripts/tui-metrics.sh --check`
- `python3 scripts/docs-check.py`
- `git diff --check`

## References

- [Ratatui rendering under the hood](https://ratatui.rs/concepts/rendering/under-the-hood/)
  — immediate-mode buffer construction, double-buffer diff, and backend flush.
- [Ratatui 0.30.2 release highlights](https://ratatui.rs/highlights/v0302/)
  — current patch-level buffer diff, wide-cell cleanup, and backend primitives.
- [Turborepo Ratatui 0.30.2 allocation change](https://github.com/vercel/turborepo/pull/14317)
  — buffer diff iterator avoids a temporary Vec per frame; the current lock
  already includes this version.
- [Terminal rendering best practices](https://github.com/vinhnx/VTCode/blob/c70e7f3703e51eae87014817f2daa86fd68828ed/docs/guides/terminal-rendering-best-practices.md)
  — single draw per frame, viewport windowing, reflow caches, and batching.
- [NO_COLOR](https://no-color.org/) — color is optional; layout and
  affordances must remain usable.
- [WCAG 2.2 contrast minimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)
  — contrast target for text and critical UI tokens.
- [Kitty graphics protocol](https://sw.kovidgoyal.net/kitty/graphics-protocol/)
  — example image-protocol surface; explicitly outside the default editor.
