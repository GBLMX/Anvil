//! Stable command identifiers and their input contexts.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommandId(&'static str);

impl CommandId {
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandContext {
    Normal,
    Pending,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub id: CommandId,
    pub contexts: &'static [CommandContext],
}

const NORMAL: &[CommandContext] = &[CommandContext::Normal];
const NORMAL_PENDING: &[CommandContext] = &[CommandContext::Normal, CommandContext::Pending];
const PENDING: &[CommandContext] = &[CommandContext::Pending];

pub const COLLAPSE_SELECTIONS: CommandId = CommandId::new("editor.collapse_selections");
pub const HOVER: CommandId = CommandId::new("lsp.hover");
pub const MACRO_RECORD: CommandId = CommandId::new("macro.record");
pub const MACRO_REPLAY: CommandId = CommandId::new("macro.replay");
pub const SPLIT_LINES: CommandId = CommandId::new("selection.split_lines");
pub const WORD_OCCURRENCES: CommandId = CommandId::new("selection.word_occurrences");
pub const EXTEND_UP: CommandId = CommandId::new("selection.extend_up");
pub const EXTEND_DOWN: CommandId = CommandId::new("selection.extend_down");
pub const INSERT_HERE: CommandId = CommandId::new("editor.insert_here");
pub const COMMAND_LINE: CommandId = CommandId::new("command_line.open");
pub const SEARCH_OPEN: CommandId = CommandId::new("search.open");
pub const APPEND: CommandId = CommandId::new("editor.append");
pub const APPEND_LINE_END: CommandId = CommandId::new("editor.append_line_end");
pub const OPEN_BELOW: CommandId = CommandId::new("editor.open_below");
pub const OPEN_ABOVE: CommandId = CommandId::new("editor.open_above");
pub const SEARCH_NEXT: CommandId = CommandId::new("search.next");
pub const SEARCH_PREVIOUS: CommandId = CommandId::new("search.previous");
pub const DELETE_FORWARD: CommandId = CommandId::new("editor.delete_forward");
pub const PUT: CommandId = CommandId::new("editor.put");
pub const UNDO: CommandId = CommandId::new("editor.undo");
pub const REDO: CommandId = CommandId::new("editor.redo");
pub const REPEAT_CHANGE: CommandId = CommandId::new("editor.repeat_change");
pub const TOGGLE_COMMENT: CommandId = CommandId::new("editor.toggle_comment");
pub const MATCH_BRACKET: CommandId = CommandId::new("navigation.match_bracket");
pub const JUMP_BACK: CommandId = CommandId::new("navigation.jump_back");
pub const JUMP_FORWARD: CommandId = CommandId::new("navigation.jump_forward");
pub const LINE_START: CommandId = CommandId::new("cursor.line_start");
pub const LINE_END: CommandId = CommandId::new("cursor.line_end");
pub const WORD_NEXT: CommandId = CommandId::new("cursor.word_next");
pub const WORD_PREVIOUS: CommandId = CommandId::new("cursor.word_previous");
pub const WORD_END: CommandId = CommandId::new("cursor.word_end");
pub const CURSOR_LEFT: CommandId = CommandId::new("cursor.left");
pub const CURSOR_RIGHT: CommandId = CommandId::new("cursor.right");
pub const CURSOR_DOWN: CommandId = CommandId::new("cursor.down");
pub const CURSOR_UP: CommandId = CommandId::new("cursor.up");
pub const CURSOR_FILE_END: CommandId = CommandId::new("cursor.file_end");

pub const CHANGE_INNER_WORD: CommandId = CommandId::new("editor.change_inner_word");
pub const CHANGE_INNER_QUOTE: CommandId = CommandId::new("editor.change_inner_quote");
pub const DEFINITION: CommandId = CommandId::new("lsp.definition");
pub const DECLARATION: CommandId = CommandId::new("lsp.declaration");
pub const TYPE_DEFINITION: CommandId = CommandId::new("lsp.type_definition");
pub const IMPLEMENTATION: CommandId = CommandId::new("lsp.implementation");
pub const REFERENCES: CommandId = CommandId::new("lsp.references");
pub const DOCUMENT_HIGHLIGHT: CommandId = CommandId::new("lsp.document_highlight");
pub const INCOMING_CALLS: CommandId = CommandId::new("lsp.incoming_calls");
pub const OUTGOING_CALLS: CommandId = CommandId::new("lsp.outgoing_calls");
pub const DIAGNOSTICS_NEXT: CommandId = CommandId::new("diagnostics.next");
pub const DIAGNOSTICS_PREVIOUS: CommandId = CommandId::new("diagnostics.previous");
pub const SPLIT_VERTICAL: CommandId = CommandId::new("view.split_vertical");
pub const SPLIT_HORIZONTAL: CommandId = CommandId::new("view.split_horizontal");
pub const FOCUS_LEFT: CommandId = CommandId::new("view.focus_left");
pub const FOCUS_EDITOR: CommandId = CommandId::new("view.focus_editor");
pub const FOCUS_RIGHT: CommandId = CommandId::new("view.focus_right");
pub const CLOSE_SPLIT: CommandId = CommandId::new("view.close_split");
pub const TOGGLE_FOLD: CommandId = CommandId::new("view.toggle_fold");
pub const CLOSE_ALL_FOLDS: CommandId = CommandId::new("view.close_all_folds");
pub const OPEN_ALL_FOLDS: CommandId = CommandId::new("view.open_all_folds");
pub const TREE_OPEN: CommandId = CommandId::new("tree.open");
pub const FUZZY: CommandId = CommandId::new("picker.fuzzy");
pub const COMMAND_PALETTE: CommandId = CommandId::new("command_palette.open");
pub const RENAME_SYMBOL: CommandId = CommandId::new("editor.rename_symbol");
pub const CODE_ACTION: CommandId = CommandId::new("lsp.code_action");
pub const DOCUMENT_SYMBOLS: CommandId = CommandId::new("lsp.document_symbols");
pub const WORKSPACE_SYMBOLS: CommandId = CommandId::new("lsp.workspace_symbols");
pub const FORMAT: CommandId = CommandId::new("lsp.format");
pub const TOGGLE_INLAY_HINTS: CommandId = CommandId::new("lsp.toggle_inlay_hints");
pub const TOGGLE_SEMANTIC_TOKENS: CommandId = CommandId::new("lsp.toggle_semantic_tokens");
pub const TOGGLE_DIAGNOSTICS: CommandId = CommandId::new("lsp.toggle_diagnostics");
pub const TOGGLE_CODE_LENS: CommandId = CommandId::new("lsp.toggle_code_lens");
pub const CHANGE_BACK: CommandId = CommandId::new("navigation.change_back");
pub const CHANGE_FORWARD: CommandId = CommandId::new("navigation.change_forward");
pub const CHANGE_WORD_NEXT: CommandId = CommandId::new("editor.change_word_next");
pub const CHANGE_WORD_END: CommandId = CommandId::new("editor.change_word_end");
pub const CHANGE_WORD_PREVIOUS: CommandId = CommandId::new("editor.change_word_previous");
pub const DELETE_LINES: CommandId = CommandId::new("editor.delete_lines");
pub const YANK_LINES: CommandId = CommandId::new("editor.yank_lines");
pub const DELETE_WORDS_NEXT: CommandId = CommandId::new("editor.delete_words_next");
pub const DELETE_WORDS_END: CommandId = CommandId::new("editor.delete_words_end");
pub const DELETE_WORDS_PREVIOUS: CommandId = CommandId::new("editor.delete_words_previous");
pub const YANK_WORDS_NEXT: CommandId = CommandId::new("editor.yank_words_next");
pub const YANK_WORDS_END: CommandId = CommandId::new("editor.yank_words_end");
pub const YANK_WORDS_PREVIOUS: CommandId = CommandId::new("editor.yank_words_previous");
pub const INDENT_LINES: CommandId = CommandId::new("editor.indent_lines");
pub const OUTDENT_LINES: CommandId = CommandId::new("editor.outdent_lines");
pub const JOIN_LINES: CommandId = CommandId::new("editor.join_lines");

pub const COMMANDS: &[CommandSpec] = &[
    spec(COLLAPSE_SELECTIONS, NORMAL),
    spec(HOVER, NORMAL_PENDING),
    spec(MACRO_RECORD, NORMAL),
    spec(MACRO_REPLAY, NORMAL),
    spec(SPLIT_LINES, NORMAL),
    spec(WORD_OCCURRENCES, NORMAL),
    spec(EXTEND_UP, NORMAL),
    spec(EXTEND_DOWN, NORMAL),
    spec(INSERT_HERE, NORMAL),
    spec(COMMAND_LINE, NORMAL),
    spec(SEARCH_OPEN, NORMAL),
    spec(APPEND, NORMAL),
    spec(APPEND_LINE_END, NORMAL),
    spec(OPEN_BELOW, NORMAL),
    spec(OPEN_ABOVE, NORMAL),
    spec(SEARCH_NEXT, NORMAL),
    spec(SEARCH_PREVIOUS, NORMAL),
    spec(DELETE_FORWARD, NORMAL),
    spec(PUT, NORMAL),
    spec(UNDO, NORMAL),
    spec(REDO, NORMAL),
    spec(REPEAT_CHANGE, NORMAL),
    spec(TOGGLE_COMMENT, NORMAL_PENDING),
    spec(MATCH_BRACKET, NORMAL),
    spec(LINE_START, NORMAL),
    spec(JUMP_BACK, NORMAL),
    spec(JUMP_FORWARD, NORMAL),
    spec(LINE_END, NORMAL),
    spec(WORD_NEXT, NORMAL),
    spec(WORD_PREVIOUS, NORMAL),
    spec(WORD_END, NORMAL),
    spec(CURSOR_LEFT, NORMAL),
    spec(CURSOR_RIGHT, NORMAL),
    spec(CURSOR_DOWN, NORMAL),
    spec(CURSOR_UP, NORMAL),
    spec(CURSOR_FILE_END, NORMAL),
    spec(CHANGE_INNER_WORD, PENDING),
    spec(CHANGE_INNER_QUOTE, PENDING),
    spec(DEFINITION, PENDING),
    spec(DECLARATION, PENDING),
    spec(TYPE_DEFINITION, PENDING),
    spec(IMPLEMENTATION, PENDING),
    spec(REFERENCES, PENDING),
    spec(DOCUMENT_HIGHLIGHT, PENDING),
    spec(INCOMING_CALLS, PENDING),
    spec(OUTGOING_CALLS, PENDING),
    spec(DIAGNOSTICS_NEXT, PENDING),
    spec(DIAGNOSTICS_PREVIOUS, PENDING),
    spec(SPLIT_VERTICAL, PENDING),
    spec(SPLIT_HORIZONTAL, PENDING),
    spec(FOCUS_LEFT, PENDING),
    spec(FOCUS_RIGHT, PENDING),
    spec(FOCUS_EDITOR, PENDING),
    spec(CLOSE_SPLIT, PENDING),
    spec(TOGGLE_FOLD, PENDING),
    spec(CLOSE_ALL_FOLDS, PENDING),
    spec(OPEN_ALL_FOLDS, PENDING),
    spec(TREE_OPEN, PENDING),
    spec(FUZZY, PENDING),
    spec(COMMAND_PALETTE, PENDING),
    spec(RENAME_SYMBOL, PENDING),
    spec(CODE_ACTION, PENDING),
    spec(DOCUMENT_SYMBOLS, PENDING),
    spec(WORKSPACE_SYMBOLS, PENDING),
    spec(FORMAT, PENDING),
    spec(TOGGLE_INLAY_HINTS, PENDING),
    spec(TOGGLE_SEMANTIC_TOKENS, PENDING),
    spec(TOGGLE_DIAGNOSTICS, PENDING),
    spec(TOGGLE_CODE_LENS, PENDING),
    spec(CHANGE_BACK, PENDING),
    spec(CHANGE_FORWARD, PENDING),
    spec(CHANGE_WORD_NEXT, PENDING),
    spec(CHANGE_WORD_END, PENDING),
    spec(CHANGE_WORD_PREVIOUS, PENDING),
    spec(DELETE_LINES, PENDING),
    spec(YANK_LINES, PENDING),
    spec(DELETE_WORDS_NEXT, PENDING),
    spec(DELETE_WORDS_END, PENDING),
    spec(DELETE_WORDS_PREVIOUS, PENDING),
    spec(YANK_WORDS_NEXT, PENDING),
    spec(YANK_WORDS_END, PENDING),
    spec(YANK_WORDS_PREVIOUS, PENDING),
    spec(INDENT_LINES, NORMAL),
    spec(OUTDENT_LINES, NORMAL),
    spec(JOIN_LINES, NORMAL),
];

const fn spec(id: CommandId, contexts: &'static [CommandContext]) -> CommandSpec {
    CommandSpec { id, contexts }
}

pub fn is_registered(id: CommandId, context: CommandContext) -> bool {
    debug_assert!(!id.as_str().is_empty());
    COMMANDS
        .iter()
        .any(|spec| spec.id == id && spec.contexts.contains(&context))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_ids_are_unique() {
        let mut ids = std::collections::HashSet::new();
        for spec in COMMANDS {
            assert!(
                ids.insert(spec.id),
                "duplicate command id: {}",
                spec.id.as_str()
            );
        }
    }

    #[test]
    fn command_ids_are_namespaced() {
        for spec in COMMANDS {
            assert!(
                spec.id.as_str().contains('.'),
                "command id is not namespaced: {}",
                spec.id.as_str()
            );
        }
    }

    #[test]
    fn hover_and_comment_are_registered_for_pending() {
        assert!(is_registered(HOVER, CommandContext::Pending));
        assert!(is_registered(TOGGLE_COMMENT, CommandContext::Pending));
    }
}
