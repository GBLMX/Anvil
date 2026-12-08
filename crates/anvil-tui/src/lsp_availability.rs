//! Runtime availability descriptors for LSP-backed TUI actions.

use anvil_lsp_client::LspMethod;
use anvil_session::command;
use anvil_session::effect::Effect;

/// Methods required by an explicit LSP effect. Automatic requests (completion,
/// signature help) are gated at their request sites instead.
pub(crate) fn effect_method(effect: &Effect) -> Option<LspMethod> {
    Some(match effect {
        Effect::LspDefinition => LspMethod::Definition,
        Effect::LspDeclaration => LspMethod::Declaration,
        Effect::LspTypeDefinition => LspMethod::TypeDefinition,
        Effect::LspImplementation => LspMethod::Implementation,
        Effect::LspReferences => LspMethod::References,
        Effect::LspDocumentHighlights => LspMethod::DocumentHighlight,
        Effect::LspIncomingCalls | Effect::LspOutgoingCalls => LspMethod::CallHierarchy,
        Effect::LspHover => LspMethod::Hover,
        Effect::LspCodeActions => LspMethod::CodeAction,
        Effect::LspDocumentSymbols => LspMethod::DocumentSymbol,
        Effect::LspWorkspaceSymbols => LspMethod::WorkspaceSymbol,
        Effect::LspRename(_) => LspMethod::Rename,
        Effect::LspFormat => LspMethod::Formatting,
        _ => return None,
    })
}

/// Methods required by a command id. Used by the palette and rename entry.
pub(crate) fn command_method(id: &str) -> Option<LspMethod> {
    if id == command::DEFINITION.as_str() {
        Some(LspMethod::Definition)
    } else if id == command::DECLARATION.as_str() {
        Some(LspMethod::Declaration)
    } else if id == command::TYPE_DEFINITION.as_str() {
        Some(LspMethod::TypeDefinition)
    } else if id == command::IMPLEMENTATION.as_str() {
        Some(LspMethod::Implementation)
    } else if id == command::REFERENCES.as_str() {
        Some(LspMethod::References)
    } else if id == command::DOCUMENT_HIGHLIGHT.as_str() {
        Some(LspMethod::DocumentHighlight)
    } else if id == command::INCOMING_CALLS.as_str() || id == command::OUTGOING_CALLS.as_str() {
        Some(LspMethod::CallHierarchy)
    } else if id == command::HOVER.as_str() {
        Some(LspMethod::Hover)
    } else if id == command::CODE_ACTION.as_str() {
        Some(LspMethod::CodeAction)
    } else if id == command::DOCUMENT_SYMBOLS.as_str() {
        Some(LspMethod::DocumentSymbol)
    } else if id == command::WORKSPACE_SYMBOLS.as_str() {
        Some(LspMethod::WorkspaceSymbol)
    } else if id == command::RENAME_SYMBOL.as_str() {
        Some(LspMethod::Rename)
    } else if id == command::FORMAT.as_str() {
        Some(LspMethod::Formatting)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_and_effect_mappings_cover_lsp_actions() {
        assert_eq!(
            command_method("lsp.definition"),
            Some(LspMethod::Definition)
        );
        assert_eq!(
            command_method("editor.rename_symbol"),
            Some(LspMethod::Rename)
        );
        assert_eq!(command_method("lsp.format"), Some(LspMethod::Formatting));
        assert_eq!(effect_method(&Effect::LspHover), Some(LspMethod::Hover));
        assert_eq!(
            effect_method(&Effect::LspWorkspaceSymbols),
            Some(LspMethod::WorkspaceSymbol)
        );
        assert_eq!(effect_method(&Effect::Save), None);
    }
}
