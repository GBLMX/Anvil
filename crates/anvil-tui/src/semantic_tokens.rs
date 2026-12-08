//! LSP semantic tokens and theme mapping.

use super::*;
use crate::theme;
use anvil_lsp_client::file_uri;

impl Model {
    pub(crate) fn request_semantic_tokens(&mut self) {
        if !self.presentation_enabled(PresentationFeature::SemanticTokens) {
            return;
        }
        if self.language.semantic_tokens.legend.is_empty() {
            return;
        }
        self.language
            .lsp_requests
            .cancel(|kind| kind == LspRequestKind::SemanticTokens);
        let Some(path) = self.session.path.clone() else {
            return;
        };
        let params = serde_json::json!({
            "textDocument": {"uri": file_uri(&path)}
        });
        if self.send_lsp_request(
            LspRequestKind::SemanticTokens,
            "textDocument/semanticTokens/full",
            params,
        ) {
            self.status.text = "semantic tokens".to_owned();
            self.file.dirty = true;
        }
    }

    pub(crate) fn apply_semantic_tokens_response(&mut self, result: &serde_json::Value) {
        if !self.presentation_enabled(PresentationFeature::SemanticTokens) {
            self.language.semantic_tokens.tokens.clear();
            self.language.semantic_tokens.revision = None;
            return;
        }
        let Some(data) = result.get("data").and_then(serde_json::Value::as_array) else {
            self.language.semantic_tokens.tokens.clear();
            self.language.semantic_tokens.revision = None;
            self.status.text = "lsp: no semantic tokens".to_owned();
            return;
        };
        let mut tokens = Vec::new();
        let mut line = 0usize;
        let mut start = 0usize;
        for chunk in data.chunks(5) {
            if tokens.len() >= 4096 {
                break;
            }
            let [delta_line, delta_start, length, type_index, _modifiers] = chunk else {
                break;
            };
            let Some(delta_line) = delta_line.as_u64() else {
                continue;
            };
            let Some(delta_start) = delta_start.as_u64() else {
                continue;
            };
            let Some(length) = length.as_u64() else {
                continue;
            };
            let Some(type_index) = type_index.as_u64() else {
                continue;
            };
            if delta_line > 0 {
                line += delta_line as usize;
                start = delta_start as usize;
            } else {
                start += delta_start as usize;
            }
            let start_offset = self.offset_at_utf16(line, start);
            let end_offset = self.offset_at_utf16(line, start + length as usize);
            if end_offset > start_offset {
                tokens.push(SemanticToken {
                    start: start_offset,
                    end: end_offset,
                    type_index: type_index as usize,
                });
            }
        }
        self.language.semantic_tokens.tokens = tokens;
        self.language.semantic_tokens.revision = if self.language.semantic_tokens.tokens.is_empty()
        {
            None
        } else {
            Some(self.session.editor.revision())
        };
        self.status.text = format!(
            "semantic tokens: {}",
            self.language.semantic_tokens.tokens.len()
        );
        self.file.dirty = true;
    }

    pub(crate) fn clear_semantic_tokens(&mut self) {
        self.language
            .lsp_requests
            .cancel(|kind| kind == LspRequestKind::SemanticTokens);
        self.language.semantic_tokens.tokens.clear();
        self.language.semantic_tokens.revision = None;
    }

    pub(crate) fn semantic_ranges(
        &self,
        line_start: usize,
        line_end: usize,
    ) -> Vec<(usize, usize, Style)> {
        if !self.presentation_enabled(PresentationFeature::SemanticTokens) {
            return Vec::new();
        }
        if self.language.semantic_tokens.revision != Some(self.session.editor.revision()) {
            return Vec::new();
        }
        self.language
            .semantic_tokens
            .tokens
            .iter()
            .filter_map(|token| {
                if token.end <= line_start || token.start >= line_end {
                    return None;
                }
                let style = self.semantic_style(token.type_index)?;
                Some((token.start.max(line_start), token.end.min(line_end), style))
            })
            .collect()
    }

    fn semantic_style(&self, type_index: usize) -> Option<Style> {
        let name = self
            .language
            .semantic_tokens
            .legend
            .get(type_index)?
            .to_ascii_lowercase();
        let color = match name.as_str() {
            "keyword" => theme::syntax_keyword(),
            "string" => theme::syntax_string(),
            "number" => theme::syntax_number(),
            "comment" => theme::syntax_comment(),
            "function" | "method" | "macro" => theme::syntax_function(),
            "type" | "class" | "struct" | "enum" | "interface" | "trait" | "namespace"
            | "typeparameter" => theme::syntax_type(),
            "property" | "field" | "parameter" | "variable" => theme::syntax_property(),
            "operator" | "punctuation" => theme::muted(),
            "decorator" | "attribute" => theme::syntax_emphasis(),
            _ => return None,
        };
        Some(Style::default().fg(color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_maps_semantic_tokens() {
        let mut model = crate::Model::new(crate::EditorState::from_text("fn main() {}"), None);
        model.language.semantic_tokens.legend = vec!["keyword".to_owned(), "function".to_owned()];
        model.apply_semantic_tokens_response(&serde_json::json!({
            "data": [
                0, 0, 2, 0, 0,
                0, 3, 4, 1, 0
            ]
        }));
        let ranges = model.semantic_ranges(0, 12);
        assert_eq!(ranges.len(), 2);
        assert_eq!((ranges[0].0, ranges[0].1), (0, 2));
        assert_eq!((ranges[1].0, ranges[1].1), (3, 7));
        assert_eq!(ranges[0].2.fg, Some(theme::syntax_keyword()));
    }

    #[test]
    fn empty_or_stale_tokens_are_not_rendered() {
        let mut model = crate::Model::new(crate::EditorState::from_text("x"), None);
        model.language.semantic_tokens.legend = vec!["keyword".to_owned()];
        model.apply_semantic_tokens_response(&serde_json::json!({"data": []}));
        assert!(model.language.semantic_tokens.revision.is_none());
        assert!(model.semantic_ranges(0, 1).is_empty());
        model.insert_text("y");
        assert!(model.semantic_ranges(0, 2).is_empty());
    }
}
