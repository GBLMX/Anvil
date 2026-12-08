//! Session-only buffer presentation toggles.

use crate::state::PresentationFeature;
use crate::{LspRequestKind, Model};

pub(crate) struct PresentationActions<'a>(pub(crate) &'a mut Model);

impl PresentationActions<'_> {
    pub(crate) fn toggle(&mut self, feature: PresentationFeature) {
        let enabled = !self.0.presentation_enabled(feature);
        if let Some(document) = self.0.buffers.document_mut(self.0.buffers.active_id) {
            match feature {
                PresentationFeature::InlayHints => {
                    document.presentation.inlay_hints = Some(enabled)
                }
                PresentationFeature::SemanticTokens => {
                    document.presentation.semantic_tokens = Some(enabled)
                }
                PresentationFeature::Diagnostics => {
                    document.presentation.diagnostics = Some(enabled)
                }
                PresentationFeature::CodeLens => document.presentation.code_lens = Some(enabled),
            }
        }
        match feature {
            PresentationFeature::InlayHints => {
                if enabled {
                    self.0.language.inlay_hints.checked = None;
                    self.0.language.inlay_hints.pending = None;
                } else {
                    self.0
                        .language
                        .lsp_requests
                        .cancel(|kind| kind == LspRequestKind::InlayHint);
                    self.0.language.inlay_hints.hints.clear();
                    self.0.language.inlay_hints.pending = None;
                    self.0.language.inlay_hints.checked = None;
                }
            }
            PresentationFeature::SemanticTokens => {
                self.0.clear_semantic_tokens();
                if enabled {
                    self.0.request_semantic_tokens();
                }
            }
            PresentationFeature::Diagnostics => {}
            PresentationFeature::CodeLens => {
                if enabled {
                    self.0.request_code_lens();
                } else {
                    self.0
                        .language
                        .lsp_requests
                        .cancel(|kind| kind == LspRequestKind::CodeLens);
                    self.0.language.code_lens = None;
                }
            }
        }
        self.0.status.text = format!(
            "{}: {}",
            feature.label(),
            if enabled { "on" } else { "off" }
        );
        self.0.file.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditorState;
    use crate::code_lens::CodeLensState;
    use crate::state::{InlayHint, SemanticToken};

    #[test]
    fn toggles_are_document_local() {
        let mut model = Model::new(EditorState::from_text(""), None);
        let first = model.buffers.active_id;
        model.execute_command("lsp-inlay-hints");
        assert_eq!(model.presentation_toggles().inlay_hints, Some(false));
        assert!(
            model
                .buffers
                .document(first)
                .is_some_and(|document| document.presentation.inlay_hints == Some(false))
        );
        assert_eq!(
            model.active_document_state().presentation.inlay_hints,
            Some(false)
        );
        model.new_buffer();
        assert_ne!(model.buffers.active_id, first);
        assert_eq!(model.presentation_toggles().inlay_hints, None);
        assert!(
            model
                .buffers
                .document(first)
                .is_some_and(|document| document.presentation.inlay_hints == Some(false))
        );
    }

    #[test]
    fn split_views_share_document_presentation() {
        let mut model = Model::new(EditorState::from_text(""), None);
        let document = model.buffers.active_id;
        model.split_vertical();
        assert_eq!(
            model
                .buffers
                .split
                .as_ref()
                .map(|pane| pane.buffer.document),
            Some(document)
        );
        model.execute_command("lsp-code-lens");
        assert_eq!(
            model
                .buffers
                .document(document)
                .expect("document")
                .presentation
                .code_lens,
            Some(false)
        );
    }

    #[test]
    fn toggles_clear_cached_presentation() {
        let mut model = Model::new(EditorState::from_text(""), None);
        model.language.inlay_hints.hints.push(InlayHint {
            line: 0,
            character: 0,
            label: "hint".to_owned(),
        });
        model.language.semantic_tokens.tokens.push(SemanticToken {
            start: 0,
            end: 1,
            type_index: 0,
        });
        model.language.code_lens = Some(CodeLensState {
            revision: 0,
            items: Vec::new(),
        });
        model.execute_command("lsp-inlay-hints");
        model.execute_command("lsp-semantic-tokens");
        model.execute_command("lsp-code-lens");
        assert!(model.language.inlay_hints.hints.is_empty());
        assert!(model.language.semantic_tokens.tokens.is_empty());
        assert!(model.language.code_lens.is_none());
    }

    #[test]
    fn diagnostics_toggle_hides_rendering_without_dropping_data() {
        use anvil_lsp_client::{Diagnostic, Position, Range};

        let mut model = Model::new(EditorState::from_text(""), None);
        let path = std::path::PathBuf::from("/tmp/diagnostics.rs");
        model.session.path = Some(path.clone());
        model.language.diagnostics.by_path.insert(
            path,
            vec![Diagnostic {
                range: Range {
                    start: Position {
                        line: 0,
                        character: 0,
                    },
                    end: Position {
                        line: 0,
                        character: 1,
                    },
                },
                severity: Some(1),
                message: "boom".to_owned(),
                source: None,
                extra: serde_json::Map::new(),
            }],
        );
        assert_eq!(model.diagnostic_lines(), vec![0]);
        model.execute_command("lsp-diagnostics");
        assert!(model.diagnostic_lines().is_empty());
        assert_eq!(model.language.diagnostics.by_path.len(), 1);
        model.execute_command("lsp-diagnostics");
        assert_eq!(model.diagnostic_lines(), vec![0]);
    }

    #[test]
    fn toggle_commands_are_registered_and_direct() {
        use crate::keymap::PendingCommand;
        use anvil_session::command;

        let cases = [
            (
                command::TOGGLE_INLAY_HINTS,
                PendingCommand::ToggleInlayHints,
            ),
            (
                command::TOGGLE_SEMANTIC_TOKENS,
                PendingCommand::ToggleSemanticTokens,
            ),
            (
                command::TOGGLE_DIAGNOSTICS,
                PendingCommand::ToggleDiagnostics,
            ),
            (command::TOGGLE_CODE_LENS, PendingCommand::ToggleCodeLens),
        ];
        for (id, expected) in cases {
            assert!(
                command::COMMANDS
                    .iter()
                    .any(|spec| spec.id.as_str() == id.as_str())
            );
            assert_eq!(PendingCommand::from_id(id.as_str()), Some(expected));
            assert!(expected.is_direct());
        }
    }
}
