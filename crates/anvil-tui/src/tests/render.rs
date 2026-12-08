use super::*;
use crate::mouse::Target;
use anvil_lsp_client as lsp;

#[test]
fn markdown_fenced_code_renders_a_full_width_background() {
    let mut model = Model::new(EditorState::from_text("```rust\nfn main() {}\n```\n"), None);
    model.session.path = Some(PathBuf::from("x.md"));
    for _ in 0..100 {
        model.poll_syntax();
        if model
            .syntax_cache
            .highlights
            .borrow()
            .highlights()
            .iter()
            .any(|highlight| highlight.class == anvil_syntax::SyntaxClass::CodeBlock)
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let backend = TestBackend::new(40, 8);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    let cells = buffer.content();
    let keyword = cells
        .iter()
        .position(|cell| cell.symbol() == "f")
        .expect("code text");
    assert_eq!(cells[keyword].fg, theme::syntax_keyword());
    assert_eq!(cells[keyword].bg, theme::code_block_bg());
    let row = keyword / width;
    assert!(
        cells[row * width + width - 2].bg == theme::code_block_bg(),
        "code background does not reach the right edge"
    );
}

#[test]
fn fenced_code_background_reaches_right_edge_when_hscrolled() {
    let mut model = Model::new(EditorState::from_text("```rust\nfn main() {}\n```\n"), None);
    model.session.path = Some(PathBuf::from("x.md"));
    model.view.hscroll = 1;
    for _ in 0..100 {
        model.poll_syntax();
        if model
            .syntax_cache
            .highlights
            .borrow()
            .highlights()
            .iter()
            .any(|highlight| highlight.class == anvil_syntax::SyntaxClass::CodeBlock)
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let mut lines = model.visible_lines(8, 80);
    crate::render::apply_code_block_background(&model, &mut lines, 20);
    assert_eq!(lines[1].width(), 21);
}

#[test]
fn cursorline_overlays_fenced_code_background() {
    let mut model = Model::new(EditorState::from_text("```rust\nfn main() {}\n```\n"), None);
    model.session.path = Some(PathBuf::from("x.md"));
    model.session.cursor = "```rust\n".len();
    for _ in 0..100 {
        model.poll_syntax();
        if model
            .syntax_cache
            .highlights
            .borrow()
            .highlights()
            .iter()
            .any(|highlight| highlight.class == anvil_syntax::SyntaxClass::CodeBlock)
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let backend = TestBackend::new(40, 8);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let buffer = terminal.backend().buffer();
    let keyword = buffer
        .content()
        .iter()
        .position(|cell| cell.symbol() == "f")
        .expect("code text");
    assert_eq!(buffer.content()[keyword + 1].symbol(), "n");
    assert_eq!(buffer.content()[keyword + 1].bg, theme::surface_alt());
}

#[test]
fn inline_code_gets_a_background_span() {
    let mut model = Model::new(EditorState::from_text("before `code` after"), None);
    model.session.path = Some(PathBuf::from("x.md"));
    for _ in 0..100 {
        model.poll_syntax();
        if !model
            .syntax_cache
            .highlights
            .borrow()
            .highlights()
            .is_empty()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let backend = TestBackend::new(40, 8);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let buffer = terminal.backend().buffer();
    let code = buffer
        .content()
        .iter()
        .position(|cell| cell.symbol() == "c")
        .expect("inline code");
    assert_eq!(buffer.content()[code].bg, theme::code_block_bg());
}

#[test]
fn search_background_overlays_fenced_code_background() {
    let mut model = Model::new(EditorState::from_text("```rust\nfn main() {}\n```\n"), None);
    model.session.path = Some(PathBuf::from("x.md"));
    model.session.cursor = 0;
    model.commit_search("fn".to_owned());
    model.session.cursor = 10;
    for _ in 0..100 {
        model.poll_syntax();
        if model
            .syntax_cache
            .highlights
            .borrow()
            .highlights()
            .iter()
            .any(|highlight| highlight.class == anvil_syntax::SyntaxClass::CodeBlock)
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let backend = TestBackend::new(40, 8);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let buffer = terminal.backend().buffer();
    let keyword = buffer
        .content()
        .iter()
        .position(|cell| cell.symbol() == "f")
        .expect("code text");
    assert_eq!(buffer.content()[keyword].bg, theme::selection());
}

#[test]
fn switching_theme_repaints_backgrounds() {
    let mut model = Model::new(EditorState::from_text("alpha"), None);
    model.execute_command("theme solarized-light");
    let backend = TestBackend::new(40, 8);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let expected = theme::bg();
    assert_ne!(expected, theme::Theme::ANVIL_DARK.bg);
    assert!(
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .any(|cell| cell.bg == expected)
    );
    model.execute_command("theme anvil-dark");
}

#[test]
fn mouse_hit_test_boundaries_and_cjk_snap() {
    let mut model = Model::new(EditorState::from_text("你好"), None);
    model.view.viewport_width = 20;
    model.view.viewport_height = 8;
    let _ = mouse_hit_boundary(&model, 0, 0, 20, 8);
    let _ = mouse_hit_boundary(&model, 19, 7, 20, 8);
    let _ = mouse_hit_boundary(&model, 20, 8, 20, 8);

    let press = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 7,
        row: 1,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(press));
    assert_eq!(model.session.cursor, 3);
}

#[test]
fn dragging_outside_then_keyboard_resets_pointer() {
    let mut model = Model::new(EditorState::from_text("abc"), None);
    model.view.viewport_width = 20;
    model.view.viewport_height = 8;
    let down = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 5,
        row: 1,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    let drag = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
        column: 100,
        row: 100,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(down));
    handle_event(&mut model, Event::Mouse(drag));
    assert!(matches!(
        model.view.pointer,
        crate::mouse::PointerState::Dragging(_)
    ));
    handle_event(&mut model, key(KeyCode::Char('j')));
    assert_eq!(model.view.pointer, crate::mouse::PointerState::Idle);
}

#[test]
fn clicking_outside_peek_restores_focus() {
    let mut model = Model::new(
        EditorState::from_text("one"),
        Some(PathBuf::from("diag.rs")),
    );
    model.view.viewport_width = 40;
    model.view.viewport_height = 12;
    model
        .language
        .diagnostics
        .by_path
        .insert(PathBuf::from("diag.rs"), vec![diagnostic(0, 0, "problem")]);
    model.ui.focus.split = true;
    model.jump_diagnostic(true);
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 0,
        row: 0,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(click));
    assert!(model.ui.diagnostic_peek.is_none());
    assert!(model.ui.focus.split);
}

#[test]
fn dragging_split_handle_updates_ratio() {
    let mut model = Model::new(EditorState::from_text("abc"), None);
    model.view.viewport_width = 40;
    model.view.viewport_height = 12;
    model.split_vertical();
    let down = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 20,
        row: 3,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    let drag = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
        column: 30,
        row: 3,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(down));
    handle_event(&mut model, Event::Mouse(drag));
    assert!(model.view.split_ratio > 50);
}

fn mouse_hit_boundary(
    model: &Model,
    col: u16,
    row: u16,
    width: u16,
    height: u16,
) -> crate::mouse::Target {
    crate::mouse::hit_test(model, col, row, width, height)
}

#[test]
fn location_panel_rows_are_mouse_targets() {
    let mut model = Model::new(EditorState::from_text("log"), None);
    model.start_page.welcome = false;
    model.set_pipe_locations("src/a.rs:1:1: first\nsrc/b.rs:2:2: second");
    let content = ratatui::layout::Rect {
        x: 1,
        y: 1,
        width: 78,
        height: 18,
    };
    let panel = crate::pipe_locations::panel_rect(&model, content).expect("panel");
    assert_eq!(
        mouse_hit_boundary(&model, panel.x + 1, panel.y + 2, 80, 20),
        crate::mouse::Target::Location(1)
    );
}

#[test]
fn tree_visible_drag_keeps_editor_origin() {
    let mut model = Model::new(EditorState::from_text("abc\ndef"), None);
    model.view.viewport_width = 80;
    model.view.viewport_height = 12;
    model.workspace.tree.visible = true;
    let press = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 20,
        row: 2,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    let drag = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
        column: 20,
        row: 2,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(press));
    let cursor = model.session.cursor;
    handle_event(&mut model, Event::Mouse(drag));
    assert_eq!(model.session.cursor, cursor);
}

#[test]
fn tree_visible_split_resize_uses_editor_width() {
    let mut model = Model::new(EditorState::from_text("abc"), None);
    model.view.viewport_width = 80;
    model.view.viewport_height = 12;
    model.workspace.tree.visible = true;
    model.split_vertical();
    let press = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 49,
        row: 3,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    let drag = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left),
        column: 54,
        row: 3,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(press));
    handle_event(&mut model, Event::Mouse(drag));
    assert_eq!(model.view.split_ratio, 58);
}

#[test]
fn clicking_outside_command_palette_closes_it() {
    let mut model = Model::new(EditorState::from_text("one"), None);
    model.open_command_palette();
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 0,
        row: 0,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(click));
    assert!(model.overlays.command_palette.is_none());
}

#[test]
fn clicking_document_symbol_row_selects_it() {
    let mut model = Model::new(EditorState::from_text("one"), None);
    model.view.viewport_width = 100;
    model.view.viewport_height = 30;
    model.overlays.lsp_results.document_symbols = Some(SymbolState {
        items: vec![
            SymbolItem {
                name: "first".to_owned(),
                detail: None,
                line: 0,
                character: 0,
                depth: 0,
            },
            SymbolItem {
                name: "second".to_owned(),
                detail: None,
                line: 1,
                character: 0,
                depth: 0,
            },
        ],
        selected: 0,
    });
    let popup = crate::render::document_symbols_rect(ratatui::layout::Rect::new(0, 0, 100, 30), 2);
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: popup.x + 2,
        row: popup.y + 2,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(click));
    assert_eq!(
        model
            .overlays
            .lsp_results
            .document_symbols
            .as_ref()
            .expect("symbols")
            .selected,
        1
    );
}

#[test]
fn clicking_command_palette_row_selects_it() {
    let mut model = Model::new(EditorState::from_text("one"), None);
    model.open_command_palette();
    model.view.viewport_width = 100;
    model.view.viewport_height = 30;
    let popup = crate::render::command_palette_rect(ratatui::layout::Rect::new(0, 0, 100, 30));
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: popup.x + 2,
        row: popup.y + 3,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(click));
    let palette = model.overlays.command_palette.as_ref().expect("palette");
    assert_eq!(palette.table.selected_index(), 1);
}

#[test]
fn clicking_outside_fuzzy_closes_it() {
    let mut model = Model::new(EditorState::from_text("one"), None);
    model.overlays.fuzzy = Some(FuzzyState {
        generation: 0,
        query: String::new(),
        entries: vec!["src/main.rs".to_owned()],
        filtered: vec![0],
        selected: 0,
        truncated: false,
    });
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 0,
        row: 0,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    handle_event(&mut model, Event::Mouse(click));
    assert!(model.overlays.fuzzy.is_none());
}

#[test]
#[ignore = "manual long-line render boundary"]
fn long_line_render_stays_bounded() {
    let megabytes = std::env::var("ANVIL_LONG_LINE_MB")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(10);
    let text = "x".repeat(megabytes * 1024 * 1024);
    let model = Model::new(EditorState::from_text(&text), None);
    let mut terminal = Terminal::new(TestBackend::new(120, 40)).expect("terminal");
    let start = std::time::Instant::now();
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let elapsed = start.elapsed();
    println!("long-line-{megabytes}MB-render-ms={}", elapsed.as_millis());
    assert!(
        elapsed < std::time::Duration::from_millis(10),
        "long-line render took {elapsed:?}"
    );
}

#[test]
fn hit_test_extreme_dimensions_do_not_overflow() {
    let mut model = Model::new(EditorState::from_text("abc"), None);
    model.start_page.welcome = false;
    model.workspace.tree.visible = true;
    model.split_vertical();
    for (width, height) in [(0, 0), (1, 1), (2, 2)] {
        assert_eq!(
            mouse_hit_boundary(&model, 0, 0, width, height),
            Target::Outside
        );
        assert_eq!(
            mouse_hit_boundary(
                &model,
                width.saturating_sub(1),
                height.saturating_sub(1),
                width,
                height
            ),
            Target::Outside
        );
    }
    let target = mouse_hit_boundary(&model, 0, 0, u16::MAX, u16::MAX);
    assert!(matches!(
        target,
        Target::Outside
            | Target::Tabs(_)
            | Target::Tree(_)
            | Target::Status
            | Target::SplitHandle
            | Target::Editor { .. }
    ));
}

#[test]
fn dense_substitution_is_rejected() {
    let text = "a".repeat(1024 * 1024);
    let mut model = Model::new(EditorState::from_text(&text), None);
    model.execute_command("%s/a/b/g");
    assert!(model.status.text.contains("too many matches"));
    assert_eq!(model.session.editor.text().len_bytes(), text.len());
}

#[test]
fn line_substitution_ignores_dense_prefix() {
    let text = "a\n".repeat(10_050);
    let mut model = Model::new(EditorState::from_text(&text), None);
    model.session.cursor = text.len() - 2;
    model.execute_command("s/a/b/");
    assert!(model.status.text.contains("1 replacements"));
    assert_eq!(
        model
            .session
            .editor
            .text()
            .slice(text.len() - 2..text.len()),
        "b\n"
    );
}

#[test]
#[ignore = "manual 100MB cursor-at-end boundary"]
fn long_line_cursor_at_end_render_stays_bounded() {
    let megabytes = std::env::var("ANVIL_LONG_LINE_MB")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(100);
    let text = "x".repeat(megabytes * 1024 * 1024);
    let mut model = Model::new(EditorState::from_text(&text), None);
    model.session.cursor = text.len();
    model.view.hscroll = text.len().saturating_sub(100);
    let mut terminal = Terminal::new(TestBackend::new(120, 40)).expect("terminal");
    let start = std::time::Instant::now();
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let elapsed = start.elapsed();
    println!(
        "long-line-{megabytes}MB-cursor-end-render-ms={}",
        elapsed.as_millis()
    );
    assert!(
        elapsed < std::time::Duration::from_millis(10),
        "cursor-at-end render took {elapsed:?}"
    );
}

#[test]
fn diagnostics_follow_horizontal_window() {
    let mut model = Model::new(
        EditorState::from_text("abcdefghij"),
        Some(PathBuf::from("diag.rs")),
    );
    model.view.hscroll = 5;
    model.language.diagnostics.by_path.insert(
        PathBuf::from("diag.rs"),
        vec![lsp::Diagnostic {
            range: lsp::Range {
                start: lsp::Position {
                    line: 0,
                    character: 6,
                },
                end: lsp::Position {
                    line: 0,
                    character: 8,
                },
            },
            severity: Some(1),
            message: "error".to_owned(),
            source: Some("test".to_owned()),
            extra: serde_json::Map::new(),
        }],
    );
    let mut terminal = Terminal::new(TestBackend::new(80, 8)).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let cells = terminal.backend().buffer().content();
    let underlined = |symbol: &str| {
        cells.iter().any(|cell| {
            cell.symbol() == symbol && cell.modifier.contains(ratatui::style::Modifier::UNDERLINED)
        })
    };
    assert!(!underlined("f"));
    assert!(underlined("g"));
}

#[test]
fn inlay_hints_follow_horizontal_window() {
    let mut model = Model::new(EditorState::from_text("abcdefghij"), None);
    model.view.hscroll = 5;
    model.language.inlay_hints.hints = vec![
        InlayHint {
            line: 0,
            character: 7,
            label: ":visible".to_owned(),
        },
        InlayHint {
            line: 0,
            character: 1,
            label: ":hidden".to_owned(),
        },
    ];
    let mut terminal = Terminal::new(TestBackend::new(80, 8)).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let rendered = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(rendered.contains(":visible"));
    assert!(!rendered.contains(":hidden"));
}

#[test]
fn stale_syntax_boundaries_are_clamped_to_char_boundaries() {
    let mut spans = Vec::new();
    crate::render::push_syntax_spans(
        &mut spans,
        "👩",
        0,
        &[anvil_syntax::Highlight {
            start: 2,
            end: 4,
            class: anvil_syntax::SyntaxClass::Keyword,
        }],
    );
    let rendered = spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect::<String>();
    assert_eq!(rendered, "👩");
}

#[test]
fn wheel_scrolls_the_pane_under_the_pointer() {
    let mut model = Model::new(
        EditorState::from_text("0\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11"),
        None,
    );
    model.split_vertical();
    let scroll = |column| crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::ScrollDown,
        column,
        row: 6,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    assert!(crate::mouse::handle_mouse(&mut model, scroll(60), 80, 24));
    assert_eq!(model.view.scroll, 0);
    assert_eq!(
        model.buffers.split.as_ref().expect("split").buffer.scroll,
        1
    );

    model.focus_split(true);
    assert_eq!(model.view.scroll, 1);
    assert!(crate::mouse::handle_mouse(&mut model, scroll(5), 80, 24));
    assert_eq!(model.view.scroll, 1);
    assert_eq!(
        model.buffers.split.as_ref().expect("split").buffer.scroll,
        1
    );
}

#[test]
fn message_band_reserves_space_and_blocks_editor_hits() {
    let mut model = Model::new(EditorState::from_text("x"), None);
    model.start_page.welcome = false;
    model.notify(
        anvil_session::ui::NotificationSeverity::Info,
        "test",
        "hello",
    );
    assert_eq!(model.editor_text_height(20), 17);
    assert_eq!(
        crate::mouse::hit_test(&model, 2, 18, 80, 20),
        crate::mouse::Target::Outside
    );
    assert!(matches!(
        crate::mouse::hit_test(&model, 2, 17, 80, 20),
        crate::mouse::Target::Editor { .. }
    ));
}

#[test]
fn buffer_tab_hits_follow_icons_markers_and_wide_names() {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = ["first.rs", "测试.rs", "wide_name.rs"];
    std::fs::write(dir.path().join(paths[0]), "text").expect("write");
    let mut model = Model::open(dir.path().join(paths[0])).expect("open");
    for name in &paths[1..] {
        let path = dir.path().join(name);
        std::fs::write(&path, "text").expect("write");
        model.open_path(&path).expect("open buffer");
    }
    let second_id = model.buffers.entries[1].document;
    let third_id = model.buffers.entries[2].document;
    model
        .buffers
        .document_mut(second_id)
        .expect("second")
        .modified = true;
    model.buffers.document_mut(third_id).expect("third").missing = true;
    let hits = crate::render::buffer_tab_hits(&model, 200);
    assert_eq!(hits.len(), paths.len());
    for (index, hit) in hits.iter().enumerate() {
        assert_eq!(hit.buffer, Some(index));
        assert_eq!(
            crate::render::buffer_tab_at(&model, 200, hit.range.start),
            Some(index)
        );
        assert_eq!(
            crate::render::buffer_tab_at(&model, 200, hit.range.end - 1),
            Some(index)
        );
    }
    for pair in hits.windows(2) {
        if pair[0].range.end < pair[1].range.start {
            assert_eq!(
                crate::render::buffer_tab_at(&model, 200, pair[0].range.end),
                None
            );
        }
    }
}

#[test]
fn buffer_tab_hits_do_not_map_the_pager_tab_to_a_buffer() {
    let mut model = Model::new(EditorState::from_text("text\n"), None);
    model.show_help();
    let hits = crate::render::buffer_tab_hits(&model, 32);
    let pager = hits
        .iter()
        .find(|hit| hit.buffer.is_none())
        .expect("pager tab range");
    assert_eq!(
        crate::render::buffer_tab_at(&model, 32, pager.range.start),
        None
    );
}

#[test]
fn fuzzy_row_click_selects_the_row() {
    let mut model = Model::new(EditorState::from_text(""), None);
    model.overlays.fuzzy = Some(FuzzyState {
        generation: 0,
        query: String::new(),
        entries: (0..20).map(|index| format!("f{index:02}.rs")).collect(),
        filtered: (0..20).collect(),
        selected: 0,
        truncated: false,
    });
    let area = ratatui::layout::Rect {
        x: 0,
        y: 0,
        width: 120,
        height: 40,
    };
    let hits = (0..area.height)
        .filter_map(|row| {
            crate::render::fuzzy_row_at(&model, area, 20, row).map(|index| (row, index))
        })
        .collect::<Vec<_>>();
    assert!(hits.len() >= 2);
    let (row, index) = hits[1];
    let click = crossterm::event::MouseEvent {
        kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
        column: 20,
        row,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    assert!(crate::mouse::handle_mouse(
        &mut model,
        click,
        area.width,
        area.height
    ));
    assert_eq!(
        model.overlays.fuzzy.as_ref().expect("fuzzy").selected,
        index
    );
}

#[test]
fn completion_markdown_styles_code_and_headings() {
    let lines =
        crate::render::markdown_lines("# Heading\nUse `code` here\n```\nfn example() {}\n```");
    let text = lines
        .iter()
        .flat_map(|line| line.spans.iter())
        .map(|span| span.content.as_ref())
        .collect::<String>();
    assert!(text.contains("Heading"), "{text}");
    assert!(text.contains("code"), "{text}");
    assert!(text.contains("fn example()"), "{text}");
    let code = lines
        .iter()
        .flat_map(|line| line.spans.iter())
        .find(|span| span.content == "code")
        .expect("inline code span");
    assert_eq!(code.style.bg, Some(theme::surface()));
}

#[test]
fn close_prompt_shows_save_error() {
    let mut model = Model::new(EditorState::from_text("dirty"), None);
    model.start_page.welcome = false;
    model.ui.input_mode = InputMode::ConfirmClose { index: 0 };
    model.status.text = "E: gateway frame failed: frame I/O failed (BrokenPipe)".to_owned();
    let backend = TestBackend::new(120, 10);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|frame| view(&model, frame)).expect("draw");
    let rendered = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(rendered.contains("before closing?"), "{rendered}");
    assert!(rendered.contains("BrokenPipe"), "{rendered}");
}
