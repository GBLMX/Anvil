# ADR-0087: Configurable Line Numbers and Document-Scoped Folding

- Status: Proposed; not implemented
- Version: 1.0.0
- Date: 2026-12-09
- Owner: @GBLMX
- Review after: 2027-06-07
- Related: [ADR-0025](0025-lsp-and-language-breadth.md),
  [ADR-0063](0063-command-architecture-and-execution-boundary.md),
  [ADR-0074](0074-anvil-tui-state-decomposition-and-crate-boundary.md),
  [ADR-0079](0079-document-view-ownership-for-tui-buffers.md),
  [ADR-0082](0082-capability-gated-lsp-actions.md)
- Supersedes:
- Superseded by:

## Context

Anvil's gutter and folding surfaces are functional but not yet expressed as
stable UI contracts.

### Line numbers

`layout.rs` renders the current line as absolute and every other line as its
distance from the cursor:

```text
display = if current != line { current.abs_diff(line) } else { line + 1 }
```

There is no setting for absolute, relative-only, or disabled line numbers. The
gutter width is `digits + 2` with a minimum of three digits, and it combines the
number with the breakpoint, fold, and Git marker in one column. The line number
surface therefore cannot follow the modes users expect from Helix, Vim/Neovim,
or VS Code.

### Folding

`folding.rs` implements folds from `textDocument/foldingRange`:

- ranges are stored in the global `LspResultsState`, not with the document;
- `fold_revision` records only the editor revision, not the path;
- `apply_folding_response` reads `startLine` and `endLine` only, ignoring
  `kind` and `collapsedText`;
- folds are requested when LSP starts or syncs, and manually by `za`/`zM`;
  editing invalidates `fold_revision`, but no debounced refresh follows;
- commands are limited to `za`, `zM`, and `zR`;
- fold markers share the single gutter marker column with breakpoints and Git
  markers, so a fold marker can be hidden;
- fold lookup is linear over up to 4096 ranges.

`LspMethod` has no `FoldingRange` variant. `send_lsp_request` therefore cannot
gate folding through the ADR-0082 capability path, and a server without
folding support is asked for ranges anyway.

The existing response pipeline already rejects stale folding responses:
`LspRequestKind::FoldingRange` is in `tracks_edit`, and `stale_reason` compares
both the captured `edit_revision` and `edit_path` before
`apply_folding_response` runs. Staleness handling must not be duplicated in the
fold state.

Failure mode if deferred: line number presentation is not configurable; files
without a folding-capable server cannot fold; folds disappear after an edit
until manually refreshed; switching buffers can show another buffer's folds;
and the folding surface grows with ad-hoc commands and global state.

### External evidence

- Helix exposes `editor.line-number = "absolute" | "relative"` and configurable
  gutters for diagnostics, diff, line numbers, and spacing.
- VS Code/Monaco exposes `lineNumbers` modes (`off`, `on`, `relative`,
  `interval`) and folding settings such as `editor.folding`,
  `editor.foldingStrategy`, and `editor.showFoldingControls`.
- Zed's folding ranges use tree-sitter and indentation as the primary sources
  and treat language-server folding ranges as an optional supplement for
  non-syntactic ranges.
- Neovim's folding model separates `foldmethod`, `foldlevel`, `foldcolumn`, and
  commands including `zc`, `zo`, `za`, `zj`, and `zk`.
- LSP 3.17 `textDocument/foldingRange` defines `startLine`, `endLine`,
  `kind`, `collapsedText`, and the client `lineFoldingOnly` capability.

Anvil has tree-sitter grammars and highlight queries, but no folding queries.
The first implementation should not invent a tree-sitter fold query for every
language.

## Decision

### 1. Line numbers are two boolean settings

Add two global settings:

```text
editor.line_numbers      default true
editor.relative_numbers  default true
```

The combination defines four modes:

| `line_numbers` | `relative_numbers` | Display |
|---|---|---|
| true | true | current line absolute, other lines relative; preserves current behavior |
| true | false | every line absolute |
| false | true | every line relative; the current line displays `0` |
| false | false | no numbers; marker columns remain |

The settings use the existing boolean registry and schema. No environment
variable is added; the settings file and the settings UI are the configuration
surfaces. Relative display applies consistently in normal and insert modes in
this version; mode-dependent switching is deferred.

### 2. Gutter columns are independent

Rendering separates the marker column from the number column:

- the marker column carries breakpoints, fold markers, and Git markers;
- the number column is present only when line numbers are enabled;
- when numbers are disabled, the marker column remains visible if any marker
  source is enabled; the gutter is not silently zero-width;
- the number column keeps the existing minimum of three digits so cursor
  movement does not repeatedly resize the editor;
- the current line number keeps its accent style.

Fold markers must remain visible when a breakpoint or Git marker occupies the
same line. The implementation may use separate cells or a documented priority;
it must not make the fold state invisible.

### 3. Fold state belongs to the document

Move fold state out of `LspResultsState` and into document-owned state:

```text
FoldState {
    path: PathBuf,
    revision: u64,
    source: Lsp | Indent,
    ranges: Vec<FoldRange>,
    folded: BTreeSet<usize>,
    pending_action: Option<FoldAction>,
}

FoldRange {
    start: usize,
    end: usize,
    kind: Option<String>,
    collapsed_text: Option<String>,
}
```

The document path is part of freshness. A document switch cannot reuse another
document's ranges or folded starts. Closing a document drops its fold state.
Session persistence stores folded starts per opened document/path; a legacy
single `folded` list is migrated to the active document only.

### 4. Folding uses LSP first and indentation as fallback

The folding source order is:

1. LSP folding ranges when the active server advertises
   `foldingRangeProvider` and returns a non-empty result;
2. otherwise an indentation-derived range set;
3. tree-sitter fold queries are a later extension, not part of this decision.

The indentation fallback:

- computes a fold for a line when following non-blank lines are more deeply
  indented;
- ignores blank lines and comment-only continuation lines when determining the
  block boundary;
- caps nesting depth and total ranges (4096, matching the existing cap);
- is recomputed after edits on a debounce, not on every keystroke.

The exact fold source is visible in `:lsp-status` or the fold status line so a
user can tell whether LSP or indentation produced the ranges.

### 5. Folding capability is gated at the LSP method

Add `LspMethod::FoldingRange` with capability key `foldingRangeProvider`,
`as_request()` value `textDocument/foldingRange`, and an entry in
`LspMethod::ALL`.

- The initialize request advertises `textDocument.foldingRange` with
  `lineFoldingOnly: true`.
- When the server does not advertise `foldingRangeProvider`, no LSP folding
  request is sent.
- Fold commands remain available when the indentation fallback is enabled,
  even if the server has no folding capability. Availability is therefore a
  local predicate plus an optional LSP method, not a method-only check.
- The response parser preserves `collapsedText` and `kind`; neither is required
  for a range to be valid.

### 6. Editing refreshes folds without duplicating stale checks

`handle_lsp_response` already rejects a folding response whose captured path or
revision no longer matches. `apply_folding_response` must not add a second
revision check for production routing.

After a document edit:

- indent folds are recomputed after a short debounce;
- LSP folds are requested again after the document sync debounce;
- folded starts are retained for ranges that still exist;
- a pending toggle/close-all action is associated with the document and applied
  only after the fresh response;
- if the document no longer matches, the result is discarded and the fold state
  is not marked fresh.

Freshness is the pair `(path, revision)`. With document-owned state the path is
the document key; a revision-only freshness check is insufficient across
buffer switches.

### 7. Fold commands and collapsed rows

Add the following command IDs and default bindings:

| Key | Command | Meaning |
|---|---|---|
| `zc` | `view.fold_close` | close the fold at the cursor |
| `zo` | `view.fold_open` | open the fold at the cursor |
| `za` | `view.toggle_fold` | toggle |
| `zM` | `view.close_all_folds` | close all |
| `zR` | `view.open_all_folds` | open all |
| `zj` | `view.fold_next` | move to the next fold header |
| `zk` | `view.fold_previous` | move to the previous fold header |

A folded header renders the LSP `collapsedText` when present; otherwise it
renders `… N lines`. Fold markers are clickable in the marker column. The
marker and summary are presentation only; hidden lines remain addressable by
the existing motions and are never silently edited without opening the fold.

### 8. Fold lookup is indexed

The implementation must not scan every fold for every visible row and motion.
Use a sorted index (`BTreeMap` by start line or an equivalent binary-searched
structure) for:

- the fold containing a line;
- the next/previous fold header;
- the next visible line after a closed fold.

The existing 4096-range cap remains. Gutter formatting is skipped entirely
when line numbers are disabled.

## Consequences

Positive:

- line number presentation is configurable without changing the default;
- files without LSP folding remain foldable;
- folds survive document switches and session restore;
- capability gating is correct and local fallback is not hidden by LSP absence;
- stale response behavior stays in one place;
- folding commands match the expected Vim/Helix vocabulary.

Negative:

- fold state becomes document state and needs migration/session versioning;
- indentation folds are heuristic and differ from syntax-aware folds;
- tree-sitter and Markdown fenced-code folding remain deferred;
- insert/unfocused absolute-number behavior is deferred;
- two boolean settings have four states rather than one readable enum value.

## Alternatives considered

### Keep the current hybrid line numbers only

Rejected. It cannot express absolute-only or disabled numbers and forces one
presentation on every user.

### Add one enum-valued setting

Deferred. The current settings registry supports booleans, integers, and the
theme choice; adding a general enum kind would touch parsing, schema, settings
UI, and tests. Two booleans map directly to Vim/Neovim semantics and preserve
the current default. A future settings-model change can add a compatibility
alias.

### Pure LSP folding

Rejected. Servers that do not implement folding provide no folds, and an LSP
request is the wrong dependency for a local editing surface.

### Tree-sitter folding first

Rejected for this version. Anvil has highlight queries but no fold queries;
maintaining a fold query for every bundled grammar is a separate, larger
decision. Indentation fallback covers the common case without grammar churn.

### Keep folds in `LspResultsState`

Rejected. It violates ADR-0079 document ownership, leaks folded starts across
buffer switches, and makes session persistence ambiguous.

### Recheck folding response staleness in `apply_folding_response`

Rejected as redundant. The response pipeline already checks path and revision
before dispatch. Duplicating that check would create two sources of truth.

### Show absolute numbers in insert mode and when unfocused

Deferred. It is Helix behavior, but it requires a stable focus contract and
changes the current relative behavior. It can be added without changing the
two-setting model.

## Verification

Focused tests:

- all four `line_numbers`/`relative_numbers` combinations render the expected
  number column and gutter width;
- disabling both numbers keeps marker columns visible;
- current line styling is preserved;
- fold state is per path and survives buffer switches;
- a folding response for path A cannot alter document B;
- an edited-revision folding response is ignored before `apply_folding_response`;
- indent fallback produces nested folds and respects depth/range caps;
- `collapsedText` and `… N lines` render on a folded header;
- `zc`/`zo`/`zj`/`zk` and existing `za`/`zM`/`zR` dispatch through command IDs;
- `LspMethod::FoldingRange` is rejected when the server does not advertise it
  and local fallback still works;
- session restore keeps per-path folded starts and migrates the legacy list.

Performance checks:

- 100k-line file with 4096 indent folds: visible-row, fold lookup, and motion
  benchmarks stay within the existing TUI benchmark budget;
- no full-file indent rescan per keystroke;
- line numbers disabled avoids gutter number formatting.

Real surface smoke:

- rust-analyzer folding round trip through the gateway;
- Markdown file with no LSP folding falls back to indentation;
- buffer switch between two documents with different folds;
- `anvil doctor --profile installed` and a PTY startup smoke.

## References

- [LSP 3.17 Folding Range](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_foldingRange)
  — defines `startLine`, `endLine`, `kind`, `collapsedText`, and
  `lineFoldingOnly`.
- [Helix editor configuration](https://docs.helix-editor.com/editor.html)
  — `line-number`, relative display, and configurable gutters.
- [Zed settings: LSP folding ranges](https://zed.dev/docs/reference/all-settings.md)
  — tree-sitter/indent folding with optional LSP ranges.
- [Neovim folding](https://neovim.io/doc/user/fold/)
  — fold methods, fold levels, fold column, and `zc`/`zo`/`za`/`zj`/`zk`.
- [Monaco editor options](https://microsoft.github.io/monaco-editor/typedoc/interfaces/editor_editor_api.editor.IEditorOptions.html)
  — line number and folding option vocabulary.
