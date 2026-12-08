//! Search, substitution, and Ex command dispatch.

use super::*;

impl Model {
    fn substitute(&mut self, whole: bool, spec: &str) {
        if self.reject_read_only() {
            return;
        }
        let mut parts = spec.splitn(3, '/');
        let (Some(old), Some(new)) = (parts.next(), parts.next()) else {
            self.status.text = "E: usage: :s/old/new/[g]".to_owned();
            self.file.dirty = true;
            return;
        };
        let flags = parts.next().unwrap_or_default();
        if old.is_empty() {
            self.status.text = "E: empty search pattern".to_owned();
            self.file.dirty = true;
            return;
        }
        if !flags.is_empty() && flags != "g" {
            self.status.text = format!("E: unknown substitute flags: {flags}");
            self.file.dirty = true;
            return;
        }
        let range = if whole {
            0..self.session.editor.text().len_bytes()
        } else {
            let Some(line) = self
                .session
                .editor
                .index()
                .offset_to_line(self.session.cursor)
            else {
                self.status.text = "E: no line".to_owned();
                self.file.dirty = true;
                return;
            };
            line.start..line.end
        };
        let search_text = self.session.editor.text().slice(range.clone());
        let (matches, truncated) = match crate::search::find_matches_limited(
            &search_text,
            old,
            self.search.state.options,
            crate::search::MAX_SEARCH_MATCHES,
        ) {
            Ok(result) => result,
            Err(error) => {
                self.status.text = format!("E: {error}");
                self.file.dirty = true;
                return;
            }
        };
        if truncated {
            self.status.text = "E: too many matches; narrow the range".to_owned();
            self.file.dirty = true;
            return;
        }
        let mut matches = matches
            .into_iter()
            .map(|found| range.start + found.start..range.start + found.end)
            .collect::<Vec<_>>();
        if !flags.contains('g') {
            matches.truncate(1);
        }
        if matches.is_empty() {
            self.status.text = "E: pattern not found".to_owned();
            self.file.dirty = true;
            return;
        }
        let first = matches[0].start;
        let count = matches.len();
        let edits = matches
            .into_iter()
            .map(|range| (range, new.to_owned()))
            .collect();
        if self.session.editor.try_apply_transaction(edits).is_err() {
            self.status.text = "E: substitution failed".to_owned();
            self.file.dirty = true;
            return;
        }
        self.session.cursor = first.min(self.session.editor.text().len_bytes());
        let _ = self
            .session
            .editor
            .try_set_selection_bytes(self.session.cursor, self.session.cursor);
        self.file.modified = true;
        self.file.dirty = true;
        self.status.text = format!("{count} replacements applied");
    }

    pub(crate) fn execute_command(&mut self, command: &str) {
        if let Some(rest) = command.strip_prefix("%s/") {
            self.substitute(true, rest);
            return;
        }
        if let Some(rest) = command.strip_prefix("s/") {
            self.substitute(false, rest);
            return;
        }
        let local_toggle = command.split_whitespace().next().is_some_and(|name| {
            matches!(
                name,
                "lsp-inlay-hints" | "lsp-semantic-tokens" | "lsp-diagnostics" | "lsp-code-lens"
            )
        });
        if anvil_control::capability_for_command(command).is_none() && !local_toggle {
            self.status.text = format!("E: unknown command: {command}");
            self.file.dirty = true;
            return;
        }
        let mut parts = command.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or_default();
        let argument = parts.next().unwrap_or_default().trim();
        self.queue_effect(Effect::ExCommand {
            name: name.to_owned(),
            argument: argument.to_owned(),
        });
        self.drain_effects();
    }

    pub(crate) fn dispatch_ex(&mut self, name: &str, argument: &str) {
        if name.starts_with("git-") && self.workspace.git_service.is_none() {
            self.status.text = "E: git module is not installed".to_owned();
            self.file.dirty = true;
            return;
        }
        if name == "open-url" && self.workspace.desktop_service.is_none() {
            self.status.text = "E: desktop module is not installed".to_owned();
            self.file.dirty = true;
            return;
        }
        match (name, argument) {
            ("w", "") => self.queue_effect(Effect::Save),
            ("conflict-recover", "") => self.recover_conflict(),
            ("conflict-discard", "") => self.discard_conflict(),
            ("git-diff", "") => self.request_git_diff(false),
            ("git-diff", "--staged") => self.request_git_diff(true),
            ("git-hunk-next", "") => self.move_git_hunk(true),
            ("git-hunk-prev", "") => self.move_git_hunk(false),
            ("git-stage-hunk", "") => self.apply_current_hunk(false),
            ("git-unstage-hunk", "") => self.apply_current_hunk(true),
            ("git-blame", "") => self.request_git_blame(),
            ("config-reload", "") => self.reload_config(),
            ("undo", "") => self.undo(),
            ("redo", "") => self.redo(),
            ("comment", "") => self.toggle_comment(),
            ("git-conflicts", "") => self.request_git_conflicts(),
            ("git-conflict-base", "") => self.request_git_conflict_stage(1),
            ("git-conflict-ours", "") => self.request_git_conflict_stage(2),
            ("git-conflict-theirs", "") => self.request_git_conflict_stage(3),
            ("search-project", query) => self.request_project_search(query),
            ("project-info", "") => self.load_project_info(),
            ("search-cancel", "") => self.cancel_project_search(),
            ("replace-project", spec) => self.preview_project_replace(spec),
            ("replace-project-apply", "") => self.apply_project_replace(),
            ("replace-project-cancel", "") => self.cancel_project_replace(),
            ("git-resolve-ours", "") => self.resolve_git_conflict(2, false),
            ("git-resolve-ours!", "") => self.resolve_git_conflict(2, true),
            ("git-resolve-theirs", "") => self.resolve_git_conflict(3, false),
            ("git-resolve-theirs!", "") => self.resolve_git_conflict(3, true),
            ("w", path) => self.queue_effect(Effect::SaveAs(path.into())),
            ("wa", "") => self.queue_effect(Effect::SaveAll),
            ("e", path) => self.queue_effect(Effect::Open(path.into())),
            ("problems" | "diagnostics", "") => self.toggle_problems(),
            ("changed-files", "") => self.open_changed_files_picker(),
            ("jumps", "") => self.open_jump_picker(),
            ("search-history", "") => self.open_search_history(),
            ("command-history", "") => self.open_command_history(),
            ("keybinds", "") => self.open_keybinds(),
            ("keymaps", "") => self.show_keymap_list(),
            ("languages", "") => self.show_languages(),
            ("replace", value) => {
                self.replace_current(value);
            }
            ("replace-all", value) => {
                self.replace_all(value);
            }
            ("bn", "") => self.switch_buffer(1),
            ("bp", "") => self.switch_buffer(-1),
            ("buffers", "") => self.open_buffer_picker(),
            ("new", "") => self.new_buffer(),
            ("bd", "") => self.close_buffer(self.buffers.active, false),
            ("bd!", "") => self.close_buffer(self.buffers.active, true),
            ("bd", index) => self.close_buffer_number(index, false),
            ("bd!", index) => self.close_buffer_number(index, true),
            ("q", "") => self.request_quit(),
            ("q!", "") => self.force_quit(),
            ("cq", "") => self.quit_with_code(1),
            ("help", "recover" | "recovery") => self.show_recovery_help(),
            ("help", "start" | "getting-started" | "onboarding") => self.show_onboarding_help(),
            ("help", "") => self.show_help(),
            ("settings", "") => self.open_settings(),
            ("settings-export", argument) => self.export_settings(argument),
            ("settings-import", argument) => self.import_settings(argument),
            ("themes", "") => {
                crate::theme_browser::apply_effect(self, crate::theme_browser::open())
            }
            ("theme", argument) => {
                if argument.is_empty() || argument == "list" {
                    self.status.text = format!(
                        "theme: {} ({:?}); available: {}",
                        theme::name(),
                        theme::choice(),
                        theme::names().join(", ")
                    );
                } else {
                    match theme::set_theme(argument) {
                        Ok(()) => {
                            self.config.settings.theme = theme::choice();
                            let status = format!("theme: {}", theme::name());
                            self.status.text = self.persist_theme_status(status);
                        }
                        Err(error) => self.status.text = format!("E: {error}"),
                    }
                }
                self.file.dirty = true;
            }
            ("theme-auto", argument) => {
                let (dark, light) = if argument.is_empty() {
                    theme::auto_mapping()
                } else {
                    let parts = argument.split_whitespace().collect::<Vec<_>>();
                    if let [dark, light] = parts.as_slice() {
                        (*dark, *light)
                    } else {
                        self.status.text = "E: usage: :theme-auto [dark] [light]".to_owned();
                        self.file.dirty = true;
                        return;
                    }
                };
                match theme::set_auto(dark, light) {
                    Ok(()) => {
                        self.config.settings.theme = theme::choice();
                        let status = format!(
                            "theme: auto (dark {}, light {})",
                            theme::auto_mapping().0,
                            theme::auto_mapping().1
                        );
                        self.status.text = self.persist_theme_status(status);
                    }
                    Err(error) => self.status.text = format!("E: {error}"),
                }
                self.file.dirty = true;
            }
            ("theme-save", "") => {
                let mut patch = self.config.user_settings.clone();
                patch.set_theme(self.config.settings.theme);
                self.status.text = match settings::save_patch(&patch) {
                    Ok(path) => {
                        self.config.user_settings = patch;
                        self.config.sources.mark_theme_saved();
                        format!("theme saved: {}", path.display())
                    }
                    Err(error) => format!("E: {error}"),
                };
                self.file.dirty = true;
            }
            ("pkg", argument) => {
                if let Some(url) = argument.strip_prefix("install ") {
                    self.start_pkg_install(url.trim());
                } else if let Some(rest) = argument.strip_prefix("install-file ") {
                    let parts = rest.split_whitespace().collect::<Vec<_>>();
                    if let [package, signature, public_key] = parts.as_slice() {
                        self.start_pkg_install_file(package, signature, public_key);
                    } else {
                        self.status.text =
                            "E: usage: :pkg install-file <package> <signature> <public-key>"
                                .to_owned();
                        self.file.dirty = true;
                    }
                } else {
                    self.status.text = "E: usage: :pkg install <url> | :pkg install-file <package> <signature> <public-key>".to_owned();
                    self.file.dirty = true;
                }
            }
            ("reconnect", "") => self.queue_effect(Effect::ReconnectGateway),
            ("lsp-start", "") => self.queue_effect(Effect::LspStart),
            ("lsp-status", "") => self.show_lsp_status(),
            ("tree", "") => self.open_tree(),
            ("watch-status", "") => self.show_watch_status(),
            ("tree-refresh", "") => self.refresh_tree_from_command(),
            ("tree-reveal", "") => {
                if let Some(path) = self.session.path.clone() {
                    self.reveal_tree_path(path);
                } else {
                    self.status.text = "E: tree-reveal requires an open file".to_owned();
                    self.file.dirty = true;
                }
            }
            ("tree-find", "") => self.start_tree_find(),
            ("lsp-stop", "") => self.queue_effect(Effect::LspStop),
            ("format", "") => self.queue_effect(Effect::LspFormat),
            ("lsp-inlay-hints", "") => {
                crate::presentation::PresentationActions(self)
                    .toggle(crate::state::PresentationFeature::InlayHints);
            }
            ("lsp-semantic-tokens", "") => {
                crate::presentation::PresentationActions(self)
                    .toggle(crate::state::PresentationFeature::SemanticTokens);
            }
            ("lsp-diagnostics", "") => {
                crate::presentation::PresentationActions(self)
                    .toggle(crate::state::PresentationFeature::Diagnostics);
            }
            ("lsp-code-lens", "") => {
                crate::presentation::PresentationActions(self)
                    .toggle(crate::state::PresentationFeature::CodeLens);
            }
            ("open-url", url) => {
                if url.is_empty() {
                    self.status.text = "E: usage: :open-url <http(s)-url>".to_owned();
                    self.file.dirty = true;
                    return;
                }
                match self
                    .workspace
                    .desktop_service
                    .as_ref()
                    .expect("desktop service checked before dispatch")
                    .open_url(url)
                {
                    Ok(()) => self.status.text = "opened external URL".to_owned(),
                    Err(error) => self.status.text = format!("E: {error}"),
                }
                self.file.dirty = true;
            }
            ("breakpoint", "") => self.toggle_breakpoint(),
            ("dap-attach", argument) => {
                let parts = argument.split_whitespace().collect::<Vec<_>>();
                let Some(program) = parts.first() else {
                    self.start_dap_auto();
                    self.file.dirty = true;
                    return;
                };
                let args = parts[1..]
                    .iter()
                    .map(|arg| (*arg).to_owned())
                    .collect::<Vec<_>>();
                self.start_dap_attach(std::path::PathBuf::from(program), args);
                self.file.dirty = true;
            }
            ("provider-query", argument) => {
                let (provider_id, query) = argument
                    .split_once(char::is_whitespace)
                    .map(|(id, query)| (id.trim(), query.trim()))
                    .unwrap_or((argument.trim(), ""));
                if provider_id.is_empty() {
                    self.status.text = "E: usage: :provider-query <provider-id> [query]".to_owned();
                } else {
                    self.query_plugin_provider(provider_id, query);
                }
                self.file.dirty = true;
            }
            ("provider-action", argument) => {
                let (provider_id, value) = argument
                    .split_once(char::is_whitespace)
                    .map(|(id, value)| (id.trim(), value.trim()))
                    .unwrap_or((argument.trim(), ""));
                if provider_id.is_empty() {
                    self.status.text =
                        "E: usage: :provider-action <provider-id> <value>".to_owned();
                } else {
                    self.provider_action(provider_id, value);
                }
                self.file.dirty = true;
            }
            ("dap-detach", "") => {
                self.detach_dap();
                self.status.text = "debug adapter detached".to_owned();
                self.file.dirty = true;
            }
            ("debug", "") => self.toggle_debug_panel(),
            ("debug-refresh", "") => self.request_debug_refresh(),
            ("debug-panel", panel) => self.set_debug_panel(panel),
            ("debug-watch", expression) => self.add_debug_watch(expression),
            ("debug-watch-clear", "") => self.clear_debug_watches(),
            ("symbols", "") => self.queue_effect(Effect::LspDocumentSymbols),
            ("project-symbols", "") => self.queue_effect(Effect::LspWorkspaceSymbols),
            ("plugin-start", "") => self.queue_effect(Effect::PluginStart),
            ("plugin-list", "") => self.queue_effect(Effect::PluginList),
            ("plugin-inventory", "") => self.show_plugin_inventory(),
            ("plugin-oom", "") => self.queue_effect(Effect::PluginOom),
            ("plugin-exec", "") => self.queue_effect(Effect::PluginExec),
            ("plugin-stop", "") => self.queue_effect(Effect::PluginStop),
            ("plugin-enable", plugin_id) => {
                self.queue_effect(Effect::PluginEnable(plugin_id.to_owned()))
            }
            ("task", command) => self.start_task(command),
            ("task-cancel", "") => self.cancel_task(),
            ("task-output", "") => self.show_task_output(),
            ("tests", command) => self.start_tests(command),
            #[cfg(unix)]
            ("terminal", shell) => self.start_terminal(shell),
            #[cfg(unix)]
            ("terminal-send", text) => self.send_terminal(text),
            #[cfg(unix)]
            ("terminal-stop", "") => self.stop_terminal(),
            #[cfg(unix)]
            ("terminal-read", "") => self.show_terminal_output(),
            #[cfg(not(unix))]
            ("terminal", _)
            | ("terminal-send", _)
            | ("terminal-stop", "")
            | ("terminal-read", "") => {
                self.status.text = "E: terminal is unsupported on this platform".to_owned();
                self.file.dirty = true;
            }
            ("workspace-add", path) => self.add_workspace_root(path),
            ("workspace-remove", path) => self.remove_workspace_root(path),
            ("workspace-trust", path) => self.trust_workspace_root(path, true),
            ("workspace-untrust", path) => self.trust_workspace_root(path, false),
            ("workspace-list", "") => self.list_workspace_roots(),
            ("recent-files", "") => self.open_recent_files(),
            ("recent-workspaces", "") => self.open_start_page_workspaces(),
            ("wq", "") => self.queue_effect(Effect::SaveAndQuit),
            ("wq", path) => self.queue_effect(Effect::SaveAsAndQuit(path.into())),
            _ => {
                self.status.text = format!("E: unknown command: {name}");
                self.file.dirty = true;
            }
        }
    }

    pub(crate) fn queue_effect(&mut self, effect: Effect) {
        if self.config.effects.push(effect).is_err() {
            self.status.text = "E: effect queue full".to_owned();
            self.file.dirty = true;
        }
    }

    pub(crate) fn drain_effects(&mut self) {
        while let Some(queued) = self.config.effects.pop() {
            if let Some(method) = crate::lsp_availability::effect_method(&queued.effect) {
                let (target, external_format, cached_workspace) =
                    crate::lsp_runtime::lsp_target(self, method);
                if !self.language.lsp.method_available(
                    target.as_ref(),
                    method,
                    external_format,
                    cached_workspace,
                ) {
                    self.status.text =
                        format!("E: LSP action unavailable: {}", method.as_request());
                    self.file.dirty = true;
                    continue;
                }
            }
            match queued.effect {
                Effect::ExCommand { name, argument } => {
                    self.dispatch_ex(&name, &argument);
                }
                Effect::Save => {
                    self.save();
                }
                Effect::SaveAs(path) => {
                    let path = path.to_string_lossy().into_owned();
                    self.save_as(&path);
                }
                Effect::SaveAll => {
                    self.save_all();
                }
                Effect::Open(path) => {
                    let path = path.to_string_lossy().into_owned();
                    self.open_file(&path);
                }
                Effect::LspCompletion => self.request_completion(),
                Effect::LspSignatureHelp(trigger) => {
                    self.request_signature_help(Some(trigger.to_string()))
                }
                Effect::LspDefinition => self.request_definition(),
                Effect::LspDeclaration => self.request_declaration(),
                Effect::LspTypeDefinition => self.request_type_definition(),
                Effect::LspImplementation => self.request_implementation(),
                Effect::LspReferences => self.request_references(),
                Effect::LspDocumentHighlights => self.request_document_highlights(),
                Effect::LspIncomingCalls => {
                    self.request_call_hierarchy(CallHierarchyDirection::Incoming);
                }
                Effect::LspOutgoingCalls => {
                    self.request_call_hierarchy(CallHierarchyDirection::Outgoing);
                }
                Effect::LspHover => self.request_hover(),
                Effect::LspCodeActions => self.request_code_actions(),
                Effect::LspDocumentSymbols => self.request_document_symbols(),
                Effect::LspWorkspaceSymbols => self.request_workspace_symbols(),
                Effect::LspRename(name) => self.request_rename(&name),
                Effect::LspFormat => {
                    let _ = self.request_format();
                }
                Effect::TreeCreate {
                    directory,
                    name,
                    kind,
                } => self.finish_tree_create(directory, name, kind),
                Effect::TreeRename { path, name } => self.finish_tree_rename(path, name),
                Effect::TreeTransfer {
                    path,
                    copy,
                    directory,
                } => self.finish_tree_transfer(path, copy, directory),
                Effect::TreeDelete(path) => self.finish_tree_delete(path),
                Effect::SaveBuffer { index, close } => {
                    if self.save_buffer(index) && close {
                        self.ui.input_mode = InputMode::Normal;
                        self.close_buffer(index, true);
                    }
                }
                Effect::SaveAndQuit => {
                    if self.save() {
                        self.finish_save_quit();
                    }
                }
                Effect::SaveAsAndQuit(path) => {
                    let path = path.to_string_lossy().into_owned();
                    if self.save_as(&path) {
                        self.finish_save_quit();
                    }
                }
                Effect::Reload(path) => {
                    if let Err(error) = self.reload_external(&path) {
                        self.status.text = format!("E: {error}");
                        self.file.dirty = true;
                    }
                }
                Effect::ReconnectGateway => self.reconnect_gateway(),
                Effect::LspStart => self.start_lsp(),
                Effect::LspStop => self.stop_lsp(),
                Effect::PluginStart => self.start_host(),
                Effect::PluginList => self.list_plugins(),
                Effect::PluginOom => self.start_oom_host(),
                Effect::PluginExec => self.exec_host(),
                Effect::PluginStop => self.stop_host(),
                Effect::PluginEnable(plugin_id) => self.enable_plugin(&plugin_id),
            }
        }
    }

    fn finish_save_quit(&mut self) {
        if self.any_modified() {
            self.status.text = "E: other buffers have unsaved changes".to_owned();
            self.file.dirty = true;
        } else {
            self.file.quit = true;
        }
    }
    fn close_buffer_number(&mut self, argument: &str, force: bool) {
        let Ok(number) = argument.parse::<usize>() else {
            self.status.text = "E: invalid buffer index".to_owned();
            self.file.dirty = true;
            return;
        };
        if number == 0 {
            self.status.text = "E: buffer indexes start at 1".to_owned();
            self.file.dirty = true;
            return;
        }
        self.close_buffer(number - 1, force);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anvil_module::desktop::{DesktopError, DesktopService};
    use std::sync::{Arc, Mutex};

    struct FakeDesktop(Arc<Mutex<Vec<String>>>);

    impl DesktopService for FakeDesktop {
        fn open_url(&self, url: &str) -> Result<(), DesktopError> {
            self.0.lock().expect("urls").push(url.to_owned());
            Ok(())
        }
    }

    #[test]
    fn open_url_requires_the_desktop_module() {
        let mut model = Model::new(EditorState::from_text(""), None);
        model.execute_command("open-url https://example.com");
        assert_eq!(model.status.text, "E: desktop module is not installed");
    }

    #[test]
    fn open_url_forwards_the_url_to_the_service() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let mut model = Model::new(EditorState::from_text(""), None);
        model.workspace.desktop_service = Some(Arc::new(FakeDesktop(Arc::clone(&urls))));
        model.execute_command("open-url https://example.com/a?x=1");
        assert_eq!(
            urls.lock().expect("urls").as_slice(),
            ["https://example.com/a?x=1"]
        );
        assert_eq!(model.status.text, "opened external URL");
    }

    #[test]
    fn open_url_requires_an_argument() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let mut model = Model::new(EditorState::from_text(""), None);
        model.workspace.desktop_service = Some(Arc::new(FakeDesktop(Arc::clone(&urls))));
        model.execute_command("open-url");
        assert!(urls.lock().expect("urls").is_empty());
        assert_eq!(model.status.text, "E: usage: :open-url <http(s)-url>");
    }

    #[test]
    fn recent_workspaces_opens_start_page_focused_on_workspaces() {
        let mut model = Model::new(EditorState::from_text(""), None);
        model.execute_command("recent-workspaces");
        assert!(model.start_page.welcome);
        assert_eq!(
            model.start_page.focus,
            crate::state::StartPageFocus::Workspaces
        );
    }

    #[cfg(unix)]
    #[test]
    fn workspace_switch_stages_clean_available_workspace() {
        let mut model = Model::new(EditorState::from_text(""), None);
        let target = tempfile::tempdir().expect("workspace");
        model
            .workspace
            .recent
            .workspaces
            .push(target.path().to_path_buf());
        model.open_start_page_workspaces();
        model.activate_start_workspace(0);
        let expected = target.path().canonicalize().expect("canonical workspace");
        assert_eq!(
            model.workspace.pending_switch.as_deref(),
            Some(expected.as_path())
        );
        assert!(!model.start_page.welcome);
    }

    #[cfg(unix)]
    #[test]
    fn workspace_switch_refuses_modified_buffers() {
        let mut model = Model::new(EditorState::from_text(""), None);
        model.file.modified = true;
        let target = tempfile::tempdir().expect("workspace");
        model
            .workspace
            .recent
            .workspaces
            .push(target.path().to_path_buf());
        model.open_start_page_workspaces();
        model.activate_start_workspace(0);
        assert!(model.workspace.pending_switch.is_none());
        assert!(model.status.text.contains("save or discard"));
    }

    #[cfg(unix)]
    #[test]
    fn workspace_switch_refuses_editor_mode() {
        let mut model = Model::new(EditorState::from_text(""), None);
        model.file.editor_mode = true;
        let target = tempfile::tempdir().expect("workspace");
        model.request_workspace_switch(target.path());
        assert!(model.workspace.pending_switch.is_none());
        assert!(model.status.text.contains("editor or stdin mode"));
    }

    #[test]
    fn opening_a_file_preserves_installed_recent_workspaces() {
        let mut model = Model::new(EditorState::from_text(""), None);
        let installed = tempfile::tempdir().expect("installed workspace");
        let files = tempfile::tempdir().expect("files");
        let path = files.path().join("a.txt");
        std::fs::write(&path, "one\n").expect("file");
        model.install_recents(crate::recents::Recents {
            version: 1,
            workspaces: vec![installed.path().to_path_buf()],
            files: Vec::new(),
        });
        model.open_path(&path).expect("open");
        assert_eq!(
            model.workspace.recent.workspaces,
            vec![installed.path().to_path_buf()]
        );
    }

    #[test]
    fn settings_reload_preserves_last_good_and_defers_while_overlay_is_open() {
        let _guard = crate::settings::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let directory = tempfile::tempdir().expect("settings");
        let path = directory.path().join("settings.toml");
        std::fs::write(&path, "[editor]\nscroll_margin = 4\n").expect("valid settings");
        let previous = std::env::var_os("ANVIL_SETTINGS");
        unsafe { std::env::set_var("ANVIL_SETTINGS", &path) };
        let mut model = Model::new(EditorState::from_text(""), None);
        let mut watch = crate::settings::SettingsWatch::new(crate::settings::watch_paths(
            &model.workspace.path,
            true,
        ));
        let mut pending = false;
        model.reload_settings_from_files().expect("initial reload");
        assert_eq!(model.config.settings.editor.scroll_margin, 4);

        std::fs::write(&path, "[editor]\nscroll_margin = \"bad\"\n").expect("invalid settings");
        model.poll_settings_watch(&mut watch, &mut pending);
        assert!(model.status.text.contains("invalid settings TOML"));
        assert_eq!(model.config.settings.editor.scroll_margin, 4);

        std::fs::write(&path, "[editor]\nscroll_margin = 5\n").expect("valid settings");
        model.open_settings();
        model.poll_settings_watch(&mut watch, &mut pending);
        assert!(pending);
        assert_eq!(model.config.settings.editor.scroll_margin, 4);
        model.cancel_settings();

        model.poll_settings_watch(&mut watch, &mut pending);
        assert!(!pending);
        assert_eq!(model.config.settings.editor.scroll_margin, 5);

        match previous {
            Some(value) => unsafe { std::env::set_var("ANVIL_SETTINGS", value) },
            None => unsafe { std::env::remove_var("ANVIL_SETTINGS") },
        }
    }

    #[test]
    fn settings_watch_paths_follow_project_trust() {
        let _guard = crate::settings::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let workspace = tempfile::tempdir().expect("workspace");
        let config = tempfile::tempdir().expect("config");
        let previous_settings = std::env::var_os("ANVIL_SETTINGS");
        let previous_config = std::env::var_os("XDG_CONFIG_HOME");
        unsafe {
            std::env::remove_var("ANVIL_SETTINGS");
            std::env::set_var("XDG_CONFIG_HOME", config.path());
        }

        let untrusted = crate::settings::watch_paths(workspace.path(), false);
        assert!(untrusted.contains(&config.path().join("anvil/settings.toml")));
        assert!(untrusted.contains(&config.path().join("anvil/languages.toml")));
        assert!(!untrusted.contains(&workspace.path().join(".anvil.toml")));

        let trusted = crate::settings::watch_paths(workspace.path(), true);
        assert!(trusted.contains(&workspace.path().join(".anvil.toml")));
        assert!(trusted.contains(&workspace.path().join(".anvil/languages.toml")));

        match previous_settings {
            Some(value) => unsafe { std::env::set_var("ANVIL_SETTINGS", value) },
            None => unsafe { std::env::remove_var("ANVIL_SETTINGS") },
        }
        match previous_config {
            Some(value) => unsafe { std::env::set_var("XDG_CONFIG_HOME", value) },
            None => unsafe { std::env::remove_var("XDG_CONFIG_HOME") },
        }
    }
}
