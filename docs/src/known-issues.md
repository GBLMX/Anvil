# Known Issues and Resolved Bugs

Status: BUG-001 through BUG-011 are resolved. This file is the regression
ledger plus current cross-cutting limitations; active implementation work is
in the plans linked below.

## Current limitations

| Area | Limitation | Tracking |
|---|---|---|
| Plugin sandbox | `LANDLOCK_SCOPE_SIGNAL` is enabled when Landlock ABI >= 6; older kernels still rely on seccomp as the primary signal control. `anvil doctor --json` now exposes ABI/signal-scope and degraded plugin/exec status | [threat model T9/T10](threat-model.md), [Linux L1b](plans/active/linux-platform-plan.md), [ADR-0058](adr/0058-sandbox-capability-profiles-and-trust-boundaries.md) |
| Plugin API | v1 is frozen with complete DTOs and a production editor RPC proxy; manifest commands and dynamic `editor.register_command` both dispatch, and `event.subscribe` delivers `diagnostics.changed` through `host.event` | [0.6.0](history/plans/0.6.x-plan.md), [ADR-0003](adr/0003-idl.md), [ADR-0039](adr/0039-plugin-event-transport.md) |
| Plugin commands | Manifest `onCommand` events and dynamic commands registered through `editor.register_command` dispatch from the command palette | [0.4.x](history/plans/0.4.x-plan.md), [0.5.x](history/plans/0.5.x-plan.md) |
| Distribution | Signed install, bounded download queue, content-addressed store, `pkg.installed`, the enable/disable/uninstall/rollback manager, typed installer `sys.fetch`, official-only release layout/installer, signed index/revocation verifier-cache, anti-rollback state, and signed release artifacts exist; marketplace UI/indexed install/consent/provenance surfaces remain missing | [0.6.x](history/plans/0.6.x-plan.md) |
| Performance | i7-12700H reference baseline is recorded; no replacement-host dependency remains | [performance](performance.md) |
| Persistence | Session/tab restore, crash recovery, and dirty-swap recovery landed; persistent undo is deliberately rejected for this phase | [0.5.6](history/plans/0.5.x-plan.md) |
| Save metadata | Saves use temp-file + `fsync` + rename, but the replacement inode does not preserve owner, group, ACLs, xattrs, or hard links | [ADR-0023](adr/0023-internal-capability-closure.md) |
| Project replace | Preview hashes every file; apply re-reads and hash-checks before sequential writes. A write failure rolls back in reverse order, but rollback failure is reported and cross-file atomicity is not guaranteed | [search.rs](https://github.com/GBLMX/Anvil/blob/main/crates/anvil-workspace/src/search.rs) |
| Configuration | Settings and language files hot-reload under ADR-0067 with last-good fallback; keymap reload remains explicit via `:config-reload`, custom theme files keep their own reload, and gateway-polled file watching covers open buffers, the visible tree, and Git metadata | [ADR-0067](adr/0067-settings-file-hot-reload.md), [ADR-0018](adr/0018-workspace-tree-watch.md) |
| LSP | Language servers are not bundled; discovery, restart, and lifecycle are managed by the editor | [INSTALL](INSTALL.md) |
| Formatting | External formatters are stdin-to-stdout only (`rustfmt`, `gofmt`); in-place and temp-file modes are unsupported, and format-on-save still uses LSP | [0.6.0.x provider plan](history/plans/0.6.0.x-provider-protocol-plan.md) |
| DAP | Debug adapters are a trusted direct-spawn exception; runtime plugin DAP providers are rejected and there is no generic process/stdio broker | [ADR-0037](adr/0037-kernel-api-baseline.md), [0.6.0.x provider plan](history/plans/0.6.0.x-provider-protocol-plan.md) |
| Plugin providers | Runtime plugins may provide picker/completion only; formatter/DAP providers are not allowed and results remain data-only. Cancellation removes queued calls and late results, but cannot abort an already-sent synchronous host call | [0.6.0.x provider plan](history/plans/0.6.0.x-provider-protocol-plan.md) |
| Release | Signed release workflow, SHA256SUMS, SPDX SBOM, and provenance attestation landed; production signing keys remain external release secrets | [0.6.1](history/plans/0.6.x-plan.md), [RELEASE](RELEASE.md) |

### File lifecycle state matrix

| State | Mutation | Manual save | Auto-save |
|---|---|---|---|
| Clean | allowed | atomic replacement | no-op |
| Modified | allowed | atomic replacement | focus-change policy only |
| Missing | allowed | recreates the path unless read-only | skipped |
| Read-only | rejected | rejected | skipped |
| External conflict | allowed | blocked until `:conflict-recover` or `:conflict-discard` | skipped |
| Stale after project replace | allowed | blocked until reload | aborts the focus change with an error |


## Recently fixed bug

### BUG-011: Dirty close cannot save after the gateway connection idles

- Area: TUI close confirmation and gateway connection lifetime
- Priority: High
- Status: Fixed 2026-12-09. The fix was stranded on `save/ci-side-work`
  (`17ae7b3`) and 0.8.0 shipped without it; this landing restores it and
  bounds only pre-handshake connections.
- Reproduction:
  1. Open a modified buffer.
  2. Run `:bd`, then wait more than five seconds at
     `Save ... before closing? [Y/n/c]`.
  3. Press `y` or `Y`.
- Actual: the prompt stays and the buffer is not written. The hidden status is
  `E: gateway frame failed: frame I/O failed (BrokenPipe)`. Any `:w` or `:wq`
  after the same idle period fails the same way.
- Cause: `go/internal/gateway/rpc.go` read each request under a five-second
  deadline, so the gateway closed the idle connection; the TUI's next write
  hit EPIPE.
- Fix:
  - `readFrameWhileIdle` waits without a deadline for the first frame byte,
    then applies the frame timeout to the rest of that frame.
  - A handshake timer closes connections that do not complete `session.hello`.
  - `ConfirmClose` renders a save error next to the prompt.
- Acceptance: `y` saves after an idle pause, `:w` writes after an idle pause,
  and a client stalled mid-frame is still disconnected.
- Verification:
  - `go test -race ./go/internal/gateway` passes.
  - `cargo test -p anvil-tui` passes the close-prompt and render tests.

### BUG-010: Background tabs lose syntax highlighting after idle

- Area: TUI buffer switching and Tree-sitter syntax cache
- Priority: High
- Status: Fixed 2026-11-11. `Buffer` now retains its own `SyntaxCache`, and
  `load_buffer` restores it even when the global path cache has been evicted.
  Deterministic cache-pressure and stale-fallback tests replace the long wait.
- Reproduction:
  1. Open five or six source files in separate tabs.
  2. Leave most tabs in the background for several minutes.
  3. Switch back through the tabs.
- Actual: a background tab can return as plain text with no syntax colors.
- Expected: every open buffer restores its last highlights immediately; no
  blank/plain-text frame while a background parse is pending.
- Current evidence:
  - `SyntaxCacheStore` is keyed by `PathBuf`, not by buffer identity, with
    `CACHE_LIMIT = 32` (`crates/anvil-tui/src/syntax.rs`). Five or six tabs are
    below that limit, so LRU capacity alone does not explain the reported loss;
    another invalidation/race path must be tested.
  - `Buffer` stores editor/cursor/search state but no syntax spans
    (`crates/anvil-tui/src/lib.rs`, `Buffer`). `load_buffer` only calls
    `switch_path` (`crates/anvil-tui/src/buffer.rs`).
  - `SyntaxState` keeps one active `cache` plus the path-keyed store; parse
    results are applied only when `result.path` still matches the active path
    (`crates/anvil-tui/src/syntax.rs`). A discarded result alone is not enough
    to explain permanent loss: the next active `poll` re-requests after
    `DEBOUNCE` unless `cache.matches(revision, path)` already returns true.
  - Hypothesis checked 2026-11-11: a switch-before-parse-result test
    (`switching_back_after_a_discarded_result_reparses`) currently passes, so a
    discarded parse result does not by itself cause permanent loss. The empty
    revision-0 cache path may still exist through `switch_path(..., false)`,
    but it is not reproduced by the current test.
  - `poll_syntax` runs only for the active buffer, and there is no background
    syntax refresh queue for inactive tabs.
  - `reload_external` calls `invalidate()` only when the reloaded path is the
    active path. It updates background buffer text without invalidating that
    buffer's syntax cache; save does not invalidate syntax at all. This is not
    a confirmed loss path and may instead leave stale spans, so it must not be
    cited as the cause without a repro.
- Proposed fix:
  1. First add a deterministic switch-before-parse-result test. If the cache
     reparses correctly after switching back, do not change cache ownership;
     investigate long-idle/LRU behavior instead.
  2. Only if the test reproduces permanent loss, decide ownership: per-buffer
     `SyntaxCache` state, or a path-keyed store with buffer identity plus a
     “never evict open buffers” policy.
  3. Retain the last good spans for every open buffer; an inactive tab must not
     lose them merely because it is not active or because a new parse is
     pending.
  4. On `load_buffer`, reuse the retained spans; if missing or stale, request a
     parse immediately and keep the previous spans (or a neutral placeholder)
     until the worker returns. No blank/plain-text flash.
  5. For external-file or configuration changes, mark inactive buffers stale
     and either queue a bounded background refresh or refresh lazily on
     activation while retaining old spans. The memory/queue bound must be
     explicit.
- Acceptance:
  - Open 5–6 source files, leave them backgrounded for five minutes, then
    switch repeatedly; every tab restores highlights without a plain-text
    flash.
  - A parse that completes after a buffer switch is applied to that buffer, not
    discarded and not applied to the wrong buffer/path.
  - Reopening/activating a buffer with no cache triggers a parse request; the
    frame is not blank while it runs.
  - External reload of a background buffer must not leave it permanently
  unhighlighted or silently stale; saving one buffer must not clear another
  buffer's spans.
  - Tests cover LRU pressure, switch-before-parse-result, stale-cache
    invalidation, and retained-span rendering.
- Verification:
  - `switching_back_after_a_discarded_result_reparses` passes.
  - `six_buffers_restore_cached_syntax_while_switching` passes with six Rust
    buffers; each buffer restores cached spans immediately on switch.
  - `open_buffer_spans_survive_global_cache_pressure` passes after filling the
    global cache beyond `CACHE_LIMIT`; both open buffers keep their spans.
  - `buffer_fallback_survives_global_lru_eviction` and
    `stale_fallback_keeps_spans_while_reparsing` pass.
  - Real six-tab TUI smoke: six Rust buffers opened, left idle for five
    minutes (300.0s), then switched through three cycles; all six restored
    `fn` with the keyword color and no plain-text frame.

## Resolved bug ledger

### BUG-001: File tree and fuzzy picker do not scroll with the selection

- Area: TUI, `Space e` file tree and `Space f` fuzzy file picker
- Status: Fixed 2026-11-01; tree and fuzzy viewports follow the selected row.
- Severity: usability
- Repro:
  1. Open a workspace with more tree entries or fuzzy results than fit in the
     panel.
  2. Open the file tree with `Space e` or the fuzzy picker with `Space f`.
  3. Move the selection down past the visible rows.
- Actual: the selection moves, but the visible window stays anchored at the
  start of the list. The selected row can disappear below the panel.
- Expected: the list should scroll to keep the selected row visible, including
  when moving up from the bottom and when the list is filtered.
- Original evidence (fixed):
  - Tree rendering iterates the full `model.tree` and renders a `Paragraph`
    without a scroll offset (`crates/anvil-tui/src/render.rs`, tree block).
  - Fuzzy rendering uses `filtered.iter().take(height - 3)` from index zero and
    has no selected-item offset (`crates/anvil-tui/src/render.rs`, fuzzy block).
  - Selection movement only changes `tree_selected` / `fuzzy.selected`
    (`crates/anvil-tui/src/file_tree_ui.rs`).
- Verification:
  - Both panels keep the selected row visible at the top and bottom edges.
  - Regression tests select the last row in a 20-entry tree and fuzzy list.
  - Existing selection and filtering behavior remains unchanged.

### BUG-002: Syntax highlighting does not cover Anvil project file formats

- Area: TUI syntax highlighting
- Status: Fixed 2026-11-01 in `0.4.2`.
- Target: `0.4.2`
- Severity: feature coverage / usability
- Coverage:
  - Rust (`.rs`), TOML (`.toml`), Go (`.go`), Bash (`.sh`/`.bash`),
    Python (`.py`), YAML (`.yml`/`.yaml`), JSON/JSONC (`.json`/`.jsonc`),
    Makefile, Dockerfile, and `go.mod`.
  - Markdown remains intentionally separate in BUG-003/`0.4.3`.
- Resolution:
  - `language_for` uses a static compiled-query registry keyed by file name
    and extension; `go.mod` uses a bounded directive/comment/string scanner.
  - Grammar queries are compiled once, not once per parse request.
  - Rust keyword walking is limited to Rust; other grammars use their
    Tree-sitter highlight queries.
- Acceptance/verification:
  - Tests cover file-name and extension detection, class output for every
    baseline format, JSONC comments, and the `go.mod` fallback.
  - Unsupported files still render safely as plain text.
  - Highlighting remains bounded by `MAX_HIGHLIGHT_BYTES`.

### BUG-003: Markdown highlighting needs a deliberate grammar and query

- Area: TUI syntax highlighting, Markdown
- Status: Fixed 2026-11-01 in `0.4.3`.
- Target: `0.4.3`
- Severity: feature quality
- Resolution:
  - `tree-sitter-md` block and inline grammars, used without its optional
    second tree-sitter runtime.
  - Heading, link, code, emphasis, list, quote, table, and frontmatter classes.
  - Inline trees are parsed per `inline`/`pipe_table_cell` range and offset
    back into the document.
  - Fenced code uses the nested language grammar when available; unknown fences
    keep a code class.
- Acceptance/verification:
  - Tests cover headings, links, inline code, fenced code, emphasis, lists,
    quotes, tables, frontmatter, and a broken fence.
  - Malformed input does not panic or shift text.
  - Highlighting remains bounded by `MAX_HIGHLIGHT_BYTES`.

### BUG-004: File tree cannot create files or directories

- Area: TUI `Space e` file tree; gateway filesystem API
- Priority: Urgent
- Status: Fixed 2026-11-01; `a`/`A` create entries through confined gateway
  operations.
- Original behavior:
  - Tree navigation, expand/collapse, and open only.
  - The gateway had no directory creation API.
  - `:w path` could create a file only when its parent existed.
- Implemented resolution:
  - `a` creates a file and `A` creates a directory in the selected directory,
    or in the selected file's parent.
  - Inline prompt; `Enter` creates, `Esc` cancels.
  - A created file opens; a created directory is selected after refresh.
  - Names are single components; empty, `.`/`..`, separators, control
    characters, and existing targets are rejected without overwrite.
  - `sys.create_dir`, `sys.rename`, and `sys.remove` use the workspace root
    dirfd and require `fs.write`; empty files use `sys.write_file`.
  - Tree refresh keeps the new entry selected.
- Verification:
  - TUI tests cover create/rename/delete and open-buffer delete guards.
  - Go fsroot tests cover confined create/rename/delete and no-replace.
- Acceptance:
  - File and directory creation work in the tree without direct `std::fs`
    access.
  - Outside-workspace and symlink escapes are denied.
  - Existing entries are never silently overwritten.

### BUG-005: File tree cannot rename, delete, or move entries

- Area: TUI file tree; gateway filesystem API
- Priority: Urgent
- Status: Fixed 2026-11-01; move, copy, recursive delete, and open-path
  remapping are implemented.
- Resolution:
  - `r` renames the selected entry in place.
  - `m` moves and `c` copies the selected file into a destination directory.
  - `d` recursively deletes a file, symlink, or directory tree.
  - Operations run through the Go gateway in the background `FileWorker`; the
    status bar shows a spinner while a transfer or delete is in flight.
  - Open buffer paths are remapped after a move.
  - Gateway additions: `sys.rename` (move), `sys.copy`, and `sys.remove_all`.
  - `sys.copy` streams exactly the size observed at stat time; recursive delete
    walks with descriptor-relative no-follow opens, rejects trees deeper than
    128 levels, and reclaims stale `.anvil-write-*` files on workspace open;
    source and destination symlinks are rejected or removed without following.
  - TUI tests cover move/copy/recursive delete and outside-workspace rejection;
    Go tests cover copy, no-overwrite, symlink escape, and recursive delete.
- Acceptance:
  - A file can move to another workspace directory; open paths follow it.
  - A regular file can copy without replacing an existing target.
  - A non-empty directory can be deleted recursively while a symlink target
    outside the workspace survives.
  - `..`, absolute paths, symlink-parent escapes, and outside-workspace targets
    are denied.
- Verification:
  - `cargo test --workspace --no-fail-fast`: 230 passed, 1 ignored.
  - `go test ./go/...` and `go vet ./go/...` pass.
  - Workspace clippy, fmt, and `git diff --check` pass.

### BUG-006: No new-buffer or close-buffer lifecycle

- Area: TUI buffer management
- Priority: High
- Status: Fixed 2026-11-01; new, indexed close, dirty-save prompt, force
  discard, split cleanup, and last-buffer reset are implemented.
- Resolution:
  - `:new` creates an unnamed empty buffer.
  - `:bd` closes the active buffer; `:bd N` closes a 1-based index; `:bd!`
    skips the dirty guard.
  - Dirty close enters `Save before closing? [Y/n/c]`; `y` saves then closes,
    `n` discards, `c`/Esc cancels.
  - Closing a buffer clears a split pane showing the same path only when that
    pane is clean; a dirty split is refused rather than discarded.
  - Closing the last buffer resets to one clean unnamed buffer instead of
    leaving a stale editor state.
  - The removed `Buffer` and its `EditorState`/`LineIndex`/`PieceTable`
    handles are dropped after removal.
- Acceptance:
  - New, close, indexed close, save-before-close, and force-discard work with
    modified and unmodified buffers.
  - No stale split pane points at a removed buffer.
  - The active buffer and buffer count remain valid after every close.

- Verification:
  - `cargo test --workspace --no-fail-fast`: 230 passed, 1 ignored.
  - `cargo test -p anvil-tui buffer`: 13 passed.
  - Workspace clippy, fmt, and `git diff --check` pass.

### BUG-007: LSP does not auto-start for supported files

- Area: LSP lifecycle
- Priority: High (policy/UX gap)
- Status: Fixed 2026-11-01; supported files start their language server on
  open, and each `(tool, language_id)` keeps its own worker.
- Original behavior:
  - Opening a supported file only synced an already-running worker.
  - A single worker was replaced when switching languages, so Rust ↔ Go
    switching restarted the server and dropped the previous session.
- Resolution:
  - `sync_lsp_active` starts a missing worker for the current file.
  - Workers are keyed by `(tool, language_id)` and reused while active.
  - Switching to a different language stops the previous gateway-supervised
    process before starting the replacement; diagnostics stay keyed by path.
  - Cancellation sends `lsp.stop`; the process exits even when the server does
    not terminate on stdin close.
  - Crash restart is bounded per language.
- Acceptance:
  - Buffer switches do not spawn duplicate workers for the same language.
  - Switching languages leaves exactly one active language-server process.
  - A crashed server follows the existing bounded restart policy.

### BUG-008: External file changes are not watched

- Area: Workspace/file lifecycle
- Priority: High; resolved for the 0.4.0 open-buffer and 0.4.1 tree scopes
- Status: Resolved 2026-11-01. Tree watching is tracked in
  [#9](https://github.com/GBLMX/Anvil/issues/9).
- Resolution:
  - `sys.stat` now returns regular-file size and `modified_ns`.
  - `FileWorker::Watch` polls registered open-buffer paths through the gateway
    every 100 ms and emits only after 500 ms of unchanged metadata; the
    baseline is then updated, so one burst produces one notification.
  - Clean buffers reload from disk; dirty buffers enter
    `File changed on disk: <path> [y/N]` and never reload unless confirmed.
  - Watch paths are refreshed after open, save, new/close, split changes, and
    buffer moves.
  - `sys.read_dir_signature` polls directory-entry metadata through the gateway
    with `fs.read` and the existing `openat2` boundary.
  - `FileWorker::WatchDirs` watches the root and expanded directories, debounces
    bursts into one `TreeChanged`, and caps the set at 256 directories.
  - Tree watching skips `.git` and `target`; open buffers remain watched even in
  generated directories. Git-enabled distributions watch `.git/HEAD` and
  `.git/index` explicitly so checkout/pull refreshes Git status without
  scanning the workspace; distributions without a Git service install neither
  those watches nor status refreshes.
  - `editor.file_watching` /
    `ANVIL_EDITOR_FILE_WATCHING` disables polling and clears the worker watch
    sets. The setting is exposed in `:settings`.
  - External deletion closes the LSP document with `textDocument/didClose` and
    marks the buffer missing; active clean buffers resync with `didOpen`/
    `didChange` after a reload.
  - Tree snapshots are generation-scoped and preserve selected/expanded state;
    background refreshes do not steal focus. Missing watcher support marks the
    tree stale. See
    [ADR-0018](adr/0018-workspace-tree-watch.md).
  - `sys.read_dir` entries include an inode; tree snapshots match the selected
    entry by exact path, then inode, then nearest parent after an external
    rename.
  - Worker and model tests cover debounce, unavailable gateways, selection,
    expansion, create, rename, and delete fallback.
- Acceptance:
  - External change to a clean open buffer is reloaded.
  - External change to a dirty buffer prompts and never discards local edits.
  - External create/delete/rename refreshes the tree while preserving valid
    selection and expansion.
- Verification:
  - `cargo test --workspace --no-fail-fast`: 244 passed, 1 ignored.
  - `cargo test -p anvil-tui`: 133 passed.
  - `go test ./...`, `go vet ./...`, and `govulncheck ./...` pass.
  - Workspace clippy, fmt, and `git diff --check` pass.

### BUG-009: Search mode drops Tree-sitter foreground colors

- Area: TUI search rendering
- Priority: High
- Status: Fixed 2026-11-01; search overlays preserve syntax foregrounds.
- Reproduction:
  1. Open a Rust file with active Tree-sitter highlighting.
  2. Press `/` and type a character, for example `e`.
  3. Observe the viewport.
- Actual:
  - Search matches show a background highlight.
  - All syntax foreground colors disappear; the rest of the viewport renders as
    plain white/gray.
- Expected:
  - Syntax foreground colors remain intact.
  - Search only adds a background color/underline to matched ranges.
  - The active match can use a brighter background while retaining syntax fg.
- Original evidence:
  - `crates/anvil-tui/src/lib.rs` `visible_lines` only obtains the syntax cache
    when `needle.is_empty()`.
  - When a search query is non-empty, the branch emits `Span::raw` for
    non-matches and search-only styles for matches, bypassing
    `push_syntax_spans`.
  - Search styles are built from fresh `Style::default()` layers rather than
    patching the existing syntax span style.
- Resolution:
  - `visible_lines` always builds syntax spans, regardless of input mode.
  - `apply_search_highlights` splits existing spans at match boundaries and
    patches only background/modifier styles.
  - Normal and active matches use dedicated background styles; active matches
    are selected by start offset.
  - Search rendering reuses the chunk-safe `find_matches_in` matcher.
  - `search_preserves_syntax_and_adds_background` covers keyword fg + active bg.
  - The layer contract is recorded in
    `docs/src/adr/0016-render-style-layers.md`.
- Proposed layer order:
  1. syntax foreground
  2. search match background
  3. active search match background + bold
  4. selection background
  5. cursorline background
  6. LSP diagnostic underline/modifier
- Acceptance:
  - A search over a Rust keyword keeps its syntax fg and gains search bg.
  - Non-matching spans retain syntax colors.
  - Active match is distinguishable without replacing fg.
  - Diagnostics underlines still compose with search backgrounds.
  - Add a `TestBackend` regression test for fg+bg composition without requiring
    snapshot infrastructure.
- Verification:
  - Focused TUI test passes.
  - `cargo test -p anvil-tui`: 124 passed.
  - `cargo test --workspace --no-fail-fast`: 230 passed, 1 ignored.
  - Workspace clippy, fmt, and `git diff --check` pass.
