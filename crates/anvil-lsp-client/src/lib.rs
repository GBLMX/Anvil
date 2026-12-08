//! LSP discovery, transport, diagnostics, and supervised worker.

mod lsp;
mod settings;
mod worker;

pub use lsp::{
    Diagnostic, LspConnection, LspError, Position, Range, publish_diagnostics, uri_to_path,
};
pub use settings::{
    LspSettings, ToolSource, find_tool_path, lsp_settings, lsp_settings_with_service,
    server_initialization_options,
};
pub use worker::{
    LspCapabilities, LspCommand, LspConfig, LspEvent, LspMethod, LspWorker, file_uri,
};
