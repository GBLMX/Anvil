//! Workspace file reading, writing, opening, and saving.

use super::*;
use std::io;
use std::time::Instant;

impl Model {
    pub fn open_path(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        let timing = std::env::var_os("ANVIL_OPEN_TIMING").is_some();
        let start = Instant::now();
        let absolute = self.workspace.absolute_path(path.as_ref())?;
        if absolute.is_dir() {
            let error = format!("is a directory: {}", absolute.display());
            self.status.text = format!("E: {error}");
            self.file.dirty = true;
            return Err(error);
        }
        let recent_path = absolute.clone();
        if self.session.path.as_ref() == Some(&absolute) {
            return Ok(());
        }
        if self.session.path.is_none() && self.file.modified {
            self.status.text =
                "E: save or discard the unnamed buffer before opening another file".to_owned();
            self.file.dirty = true;
            return Err("unnamed buffer is modified".to_owned());
        }
        let existing = self.buffers.entries.iter().position(|view| {
            self.buffers
                .document(view.document)
                .is_some_and(|document| document.path.as_ref() == Some(&absolute))
        });
        if existing.is_none() {
            self.ensure_buffer_capacity()?;
        }
        if !self.auto_save_before_focus_change() {
            let error = self
                .status
                .text
                .strip_prefix("E: ")
                .unwrap_or("auto-save failed")
                .to_owned();
            return Err(error);
        }
        if let Some(index) = existing {
            if self.session.path.is_some() {
                self.sync_active();
            }
            self.load_buffer(index);
            self.record_recent_file(&absolute);
            return Ok(());
        }
        if let Some(document) = self.buffers.background.remove(&absolute) {
            if self.session.path.is_some() {
                self.ensure_current_buffer();
            }
            if let Some(document) = self.buffers.document_mut(document) {
                document.syntax = Default::default();
            }
            self.buffers.entries.push(View {
                id: ViewId::next(),
                document,
                cursor: 0,
                selections: vec![(0, 0)],
                scroll: 0,
                hscroll: 0,
                visual_anchor: None,
                visual_line: false,
                search_query: String::new(),
            });
            let index = self.buffers.entries.len() - 1;
            self.load_buffer(index);
            self.sync_watch_paths();
            self.record_recent_file(&absolute);
            self.file.stdin_buffer = false;
            self.file.dirty = true;
            return Ok(());
        }
        let text = self.read_file(&absolute)?;
        let read_done = start.elapsed();
        if self.session.path.is_some() {
            self.sync_active();
            if self.buffers.entries.is_empty() {
                let document = self.active_document_state();
                self.buffers.documents.insert(document.id, document);
                self.buffers.entries.push(self.active_view_state());
                self.buffers.active = 0;
            }
            let document = DocumentId::next();
            self.buffers.documents.insert(
                document,
                Document {
                    id: document,
                    session: EditorState::from_text(&text).into(),
                    path: Some(absolute),
                    modified: false,
                    missing: false,
                    syntax: Default::default(),
                    presentation: PresentationToggles::default(),
                },
            );
            self.buffers.entries.push(View {
                id: ViewId::next(),
                document,
                cursor: 0,
                selections: vec![(0, 0)],
                scroll: 0,
                hscroll: 0,
                visual_anchor: None,
                visual_line: false,
                search_query: String::new(),
            });
            let index = self.buffers.entries.len() - 1;
            self.load_buffer(index);
        } else {
            self.session.editor = EditorState::from_text(&text).into();
            self.session.path = Some(absolute);
            self.session.cursor = 0;
            self.view.scroll = 0;
            self.view.hscroll = 0;
            self.file.modified = false;
            self.file.missing = false;
            self.syntax_cache
                .highlights
                .borrow_mut()
                .switch_path(self.session.path.as_deref(), true);
            self.sync_lsp_active();
            self.request_document_symbols_silent_if_runtime();
        }
        if timing {
            eprintln!("open_path read={read_done:?} index={:?}", start.elapsed());
        }
        self.start_page.welcome = false;
        self.file.stdin_buffer = false;
        self.start_page.welcome_back = false;
        self.sync_lsp_active();
        self.sync_watch_paths();
        self.record_recent_file(&recent_path);
        self.file.dirty = true;
        Ok(())
    }

    pub fn open_with_gateway(
        path: impl AsRef<Path>,
        gateway: GatewayClient,
        workspace: PathBuf,
    ) -> Result<Self, String> {
        let mut model = Self::with_gateway(gateway, workspace);
        model.open_path(path)?;
        Ok(model)
    }

    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let text = fs::read_to_string(&path)?;
        let path = path.canonicalize().unwrap_or(path);
        Ok(Self::new(EditorState::from_text(&text), Some(path)))
    }

    pub(crate) fn read_file(&mut self, path: &Path) -> Result<String, String> {
        if !self.workspace.require_gateway {
            let data = fs::read(path).map_err(|error| error.to_string())?;
            return String::from_utf8(data)
                .map_err(|_| format!("{}: invalid UTF-8", path.display()));
        }
        let (root, relative) = self.workspace.root_relative(path)?;
        let gateway = self.workspace.gateway_for_root(&root)?;
        let size = gateway
            .file_size(&relative)
            .map_err(|error| error.to_string())?;
        let window = std::env::var("ANVIL_TUI_READ_WINDOW")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|window| *window > 0)
            .unwrap_or(4);
        let data = gateway
            .read_all_binary_pipelined(&relative, size, MAX_OPEN_BYTES, window)
            .map_err(|error| error.to_string())?;
        String::from_utf8(data).map_err(|_| format!("{relative}: invalid UTF-8"))
    }

    pub(crate) fn write_file(&mut self, path: &Path, text: &str) -> Result<(), String> {
        if !self.workspace.require_gateway {
            return fs::write(path, text).map_err(|error| error.to_string());
        }
        let (root, relative) = self.workspace.root_relative(path)?;
        let gateway = self.workspace.gateway_for_root(&root)?;
        gateway
            .write_all_binary(&relative, text.as_bytes())
            .map_err(|error| error.to_string())
    }

    pub(crate) fn create_dir(&mut self, path: &Path) -> Result<(), String> {
        if !self.workspace.require_gateway {
            return fs::create_dir(path).map_err(|error| error.to_string());
        }
        let (root, relative) = self.workspace.root_relative(path)?;
        let gateway = self.workspace.gateway_for_root(&root)?;
        gateway
            .create_dir(&relative)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn rename_path(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        if !self.workspace.require_gateway {
            self.workspace.reject_cross_root(from, to)?;
            return fs::rename(from, to).map_err(|error| error.to_string());
        }
        let (root, from_relative, to_relative) = self.workspace.mutation_relatives(from, to)?;
        let gateway = self.workspace.gateway_for_root(&root)?;
        gateway
            .rename(&from_relative, &to_relative)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn remove_path(&mut self, path: &Path) -> Result<(), String> {
        if !self.workspace.require_gateway {
            let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
            return if metadata.is_dir() {
                fs::remove_dir_all(path).map_err(|error| error.to_string())
            } else {
                fs::remove_file(path).map_err(|error| error.to_string())
            };
        }
        let (root, relative) = self.workspace.root_relative(path)?;
        let gateway = self.workspace.gateway_for_root(&root)?;
        gateway
            .remove_all(&relative)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn copy_path(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        if !self.workspace.require_gateway {
            self.workspace.reject_cross_root(from, to)?;
            fs::copy(from, to)
                .map(|_| ())
                .map_err(|error| error.to_string())
        } else {
            let (root, from_relative, to_relative) = self.workspace.mutation_relatives(from, to)?;
            let gateway = self.workspace.gateway_for_root(&root)?;
            gateway
                .copy(&from_relative, &to_relative)
                .map_err(|error| error.to_string())
        }
    }

    pub(crate) fn sync_watch_paths(&mut self) {
        if !self.config.settings.editor.file_watching {
            return;
        }
        if !self.ensure_file_worker() {
            return;
        }
        let mut open_paths = Vec::new();
        if let Some(path) = &self.session.path {
            open_paths.push(path.clone());
        }
        for view in &self.buffers.entries {
            if let Some(path) = self
                .buffers
                .document(view.document)
                .and_then(|document| document.path.as_ref())
            {
                open_paths.push(path.clone());
            }
        }
        for id in self.buffers.background.values() {
            if let Some(path) = self
                .buffers
                .document(*id)
                .and_then(|document| document.path.as_ref())
            {
                open_paths.push(path.clone());
            }
        }
        if let Some(pane) = &self.buffers.split
            && let Some(path) = self
                .buffers
                .document(pane.buffer.document)
                .and_then(|document| document.path.as_ref())
        {
            open_paths.push(path.clone());
        }
        open_paths.sort();
        open_paths.dedup();

        let mut primary = open_paths
            .iter()
            .filter(|path| path.starts_with(&self.workspace.path))
            .cloned()
            .collect::<Vec<_>>();
        if self.workspace.git_service.is_some() {
            primary.extend(Self::git_metadata_paths(&self.workspace.path));
        }
        primary.sort();
        primary.dedup();
        if let Some(worker) = self.workspace.file_worker.as_ref() {
            let _ = worker.request(anvil_workspace::FileRequest::Watch(primary));
        }

        for (root, worker) in &self.workspace.root_file_workers {
            let mut paths = open_paths
                .iter()
                .filter(|path| path.starts_with(root))
                .cloned()
                .collect::<Vec<_>>();
            if self.workspace.git_service.is_some() {
                paths.extend(Self::git_metadata_paths(root));
            }
            paths.sort();
            paths.dedup();
            let _ = worker.request(anvil_workspace::FileRequest::Watch(paths));
        }
    }

    fn is_git_metadata(path: &Path) -> bool {
        matches!(
            path.file_name().and_then(|name| name.to_str()),
            Some("HEAD" | "index")
        ) && path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == ".git")
    }

    fn git_metadata_paths(root: &Path) -> Vec<PathBuf> {
        let git = root.join(".git");
        if !git.is_dir() {
            return Vec::new();
        }
        ["HEAD", "index"]
            .into_iter()
            .map(|name| git.join(name))
            .filter(|path| path.is_file())
            .collect()
    }

    pub(crate) fn handle_external_change(&mut self, path: PathBuf) {
        if Self::is_git_metadata(&path) {
            if self.workspace.git_service.is_some() {
                self.request_git_status();
            }
            return;
        }
        self.schedule_git_status_refresh();
        if let Some(mtime) = crate::session::source_mtime_ns(&path)
            && self.workspace.last_writes.get(&path).copied() == Some(mtime)
        {
            return;
        }
        let modified = self.path_is_dirty(&path);
        if modified {
            if matches!(
                &self.ui.input_mode,
                InputMode::ConfirmReload { path: pending } if pending.as_path() == path
            ) {
                return;
            }
            self.ui.input_mode = InputMode::ConfirmReload { path: path.clone() };
            self.status.text = format!("File changed on disk: {} [y/N]", path.display());
            self.file.dirty = true;
        } else if let Err(error) = self.reload_external(&path) {
            self.status.text = format!("E: {error}");
            self.file.dirty = true;
        }
    }
    pub(crate) fn mark_missing(&mut self, path: &Path) {
        let affected = |candidate: &Path| candidate == path || candidate.starts_with(path);
        if self.session.path.as_deref().is_some_and(affected) {
            self.file.missing = true;
        }
        for document in self.buffers.documents.values_mut() {
            if document.path.as_deref().is_some_and(affected) {
                document.missing = true;
            }
        }
        self.file.dirty = true;
    }

    pub(crate) fn reload_external(&mut self, path: &Path) -> Result<(), String> {
        self.close_lsp_document(path);
        let text = match self.read_file(path) {
            Ok(text) => text,
            Err(error) => {
                self.mark_missing(path);
                if !path.exists() {
                    self.forget_symbols_for_path(path);
                }
                return Err(error);
            }
        };
        let cursor = self.session.cursor.min(text.len());
        let active = self.session.path.as_deref() == Some(path);
        if active {
            self.session.editor = EditorState::from_text(&text).into();
            self.session.cursor = cursor;
            self.file.modified = false;
            self.file.missing = false;
            self.syntax_cache.highlights.borrow_mut().invalidate();
        }
        let ids = self
            .buffers
            .documents
            .values()
            .filter(|document| document.path.as_deref() == Some(path))
            .map(|document| document.id)
            .collect::<Vec<_>>();
        for id in ids {
            if let Some(document) = self.buffers.document_mut(id) {
                document.session = EditorState::from_text(&text).into();
                document.syntax = Default::default();
                document.modified = false;
                document.missing = false;
            }
        }
        for view in &mut self.buffers.entries {
            view.clamp_offsets(text.len(), |at| text.is_char_boundary(at));
        }
        if let Some(pane) = self.buffers.split.as_mut() {
            pane.buffer
                .clamp_offsets(text.len(), |at| text.is_char_boundary(at));
        }
        self.sync_active();
        if active {
            self.request_document_symbols_silent_if_runtime();
        }
        self.sync_watch_paths();
        self.workspace.stale_paths.remove(path);
        self.status.text = format!("reloaded {}", path.display());
        self.file.dirty = true;
        Ok(())
    }

    pub(crate) fn save_to(&mut self, path: PathBuf) -> bool {
        if self.reject_read_only() {
            return false;
        }
        let path = match self.workspace.absolute_path(&path) {
            Ok(path) => path,
            Err(error) => {
                if self.file.editor_mode {
                    self.file.exit_code = 1;
                }
                self.status.text = format!("E: {error}");
                self.file.dirty = true;
                return false;
            }
        };
        if self.workspace.stale_paths.contains(&path) {
            self.status.text =
                "E: file changed by project replace; reload before saving".to_owned();
            self.file.dirty = true;
            return false;
        }
        let current_conflict = self
            .session
            .path
            .as_ref()
            .filter(|current| self.workspace.conflict_swaps.contains_key(*current))
            .cloned();
        if let Some(conflict) = &current_conflict {
            if path != *conflict {
                self.status.text =
                    "E: resolve the current swap conflict before saving elsewhere".to_owned();
                self.file.dirty = true;
                return false;
            }
            if !self.file.modified {
                self.status.text =
                    "E: swap conflict; :conflict-recover or :conflict-discard".to_owned();
                self.file.dirty = true;
                return false;
            }
        }
        let target_conflict = self.workspace.conflict_swaps.contains_key(&path);
        if target_conflict && current_conflict.is_none() {
            self.status.text = "E: destination has an unresolved swap conflict".to_owned();
            self.file.dirty = true;
            return false;
        }
        let conflict_path = if target_conflict {
            Some(path.clone())
        } else {
            None
        };
        let text = self
            .session
            .editor
            .text()
            .slice(0..self.session.editor.text().len_bytes());
        let display = path.display().to_string();
        match self.write_file(&path, &text) {
            Ok(()) => {
                if self.file.editor_mode {
                    self.file.exit_code = 0;
                }
                self.session.path = Some(path.clone());
                if let Some(conflict) = conflict_path {
                    self.clear_conflict(&conflict);
                }
                self.file.stdin_buffer = false;
                self.file.modified = false;
                self.file.missing = false;
                if let Some(document) = self.buffers.active_document_mut() {
                    document.session = self.session.editor.clone();
                    document.path = self.session.path.clone();
                    document.modified = false;
                    document.missing = false;
                }
                self.mark_self_write(&path);
                self.workspace.git.diff_checked = None;
                self.workspace.git.diff_due = Some(Instant::now());
                self.sync_lsp_active();
                self.notify_lsp_save(&path, &text);
                self.request_document_symbols_silent_if_runtime();
                self.sync_watch_paths();
                self.status.text = format!("\"{display}\" written");
                self.request_format_after_save();
                self.file.dirty = true;
                true
            }
            Err(error) => {
                if self.file.editor_mode {
                    self.file.exit_code = 1;
                }
                self.status.text = format!("E: {error}");
                self.file.dirty = true;
                false
            }
        }
    }

    /// Saves the active buffer when focus-change auto-save is enabled and safe.
    ///
    /// Returns false only when a save was attempted and failed; callers should
    /// abort the focus change so the user sees the error and the buffer stays
    /// dirty.
    pub(crate) fn auto_save_before_focus_change(&mut self) -> bool {
        if !self.config.settings.editor.auto_save
            || !self.file.modified
            || self.session.path.is_none()
            || self.file.read_only
            || self.file.stdin_buffer
            || self.file.missing
            || self.pager.back.is_some()
            || self.overlays.settings_overlay.is_some()
            || self.overlays.command_palette.is_some()
            || self.overlays.fuzzy.is_some()
            || self.edit.modal_layer.is_some()
            || matches!(
                self.ui.input_mode,
                InputMode::ConfirmClose { .. }
                    | InputMode::ConfirmReload { .. }
                    | InputMode::ConfirmDelete { .. }
            )
        {
            return true;
        }
        if let Some(path) = self.session.path.as_ref()
            && self.workspace.conflict_swaps.contains_key(path)
        {
            return true;
        }
        if self.save() {
            true
        } else {
            if let Some(error) = self.status.text.strip_prefix("E: ") {
                self.status.text = format!("E: auto-save: {error}");
            }
            false
        }
    }

    fn mark_self_write(&mut self, path: &Path) {
        if let Some(mtime) = crate::session::source_mtime_ns(path) {
            self.workspace.last_writes.insert(path.to_path_buf(), mtime);
        }
    }

    pub(crate) fn save(&mut self) -> bool {
        if self.reject_read_only() {
            return false;
        }
        let Some(path) = self.session.path.clone() else {
            if self.file.editor_mode {
                self.file.exit_code = 1;
            }
            self.status.text = "E: no file name".to_owned();
            self.file.dirty = true;
            return false;
        };
        self.save_to(path)
    }

    pub(crate) fn save_all(&mut self) -> bool {
        if self.reject_read_only() {
            return false;
        }
        self.sync_active();
        let active_path = self.session.path.clone();
        let mut failed = false;
        if self.file.modified && !self.save() {
            failed = true;
        }
        let mut writes = Vec::new();
        for view in &self.buffers.entries {
            let Some(document) = self.buffers.document(view.document) else {
                continue;
            };
            if !document.modified || document.path == active_path {
                continue;
            }
            let Some(path) = &document.path else {
                self.status.text = "E: modified buffer has no file name".to_owned();
                failed = true;
                continue;
            };
            let text = document
                .session
                .text()
                .slice(0..document.session.text().len_bytes());
            writes.push((document.id, path.clone(), text));
        }
        let mut background_writes = Vec::new();
        for id in self.buffers.background.values() {
            let Some(document) = self.buffers.document(*id) else {
                continue;
            };
            let Some(path) = &document.path else {
                continue;
            };
            if !document.modified || Some(path) == active_path.as_ref() {
                continue;
            }
            let text = document
                .session
                .text()
                .slice(0..document.session.text().len_bytes());
            background_writes.push((document.id, path.clone(), text));
        }
        for (id, path, text) in writes {
            match self.write_file(&path, &text) {
                Ok(()) => {
                    if let Some(document) = self.buffers.document_mut(id) {
                        document.modified = false;
                        document.missing = false;
                    }
                    self.mark_self_write(&path);
                    self.clear_conflict(&path);
                }
                Err(error) => {
                    self.status.text = format!("E: {}: {error}", path.display());
                    failed = true;
                }
            }
        }
        for (id, path, text) in background_writes {
            match self.write_file(&path, &text) {
                Ok(()) => {
                    if let Some(document) = self.buffers.document_mut(id) {
                        document.modified = false;
                        document.missing = false;
                    }
                    self.mark_self_write(&path);
                    self.clear_conflict(&path);
                }
                Err(error) => {
                    self.status.text = format!("E: {}: {error}", path.display());
                    failed = true;
                }
            }
        }
        self.sync_active();
        if !failed {
            self.status.text = "all files written".to_owned();
        }
        self.file.dirty = true;
        !failed
    }

    pub(crate) fn save_as(&mut self, path: &str) -> bool {
        self.save_to(PathBuf::from(path))
    }
}

impl WorkspaceState {
    pub(crate) fn absolute_path(&self, path: &Path) -> Result<PathBuf, String> {
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.path.join(path)
        };
        Ok(joined.canonicalize().unwrap_or(joined))
    }

    pub(crate) fn relative_path(&self, path: &Path) -> Result<String, String> {
        let relative = path
            .strip_prefix(&self.path)
            .map_err(|_| format!("path is outside workspace {}", self.path.display()))?;
        let relative = relative
            .to_str()
            .filter(|relative| !relative.is_empty() && *relative != ".")
            .ok_or_else(|| "invalid file path".to_owned())?;
        Ok(relative.to_owned())
    }

    fn root_relative(&self, path: &Path) -> Result<(PathBuf, String), String> {
        let root_path = if let Some(root) = self.roots.owning_root(path) {
            root.path.clone()
        } else if path.starts_with(&self.path) {
            self.path.clone()
        } else {
            return Err(format!(
                "path is outside workspace roots: {}",
                path.display()
            ));
        };
        let relative = path
            .strip_prefix(&root_path)
            .map_err(|_| format!("path is outside workspace root {}", root_path.display()))?;
        let relative = relative
            .to_str()
            .filter(|relative| !relative.is_empty() && *relative != ".")
            .ok_or_else(|| "invalid file path".to_owned())?;
        Ok((root_path, relative.to_owned()))
    }

    fn gateway_for_root(&mut self, root: &Path) -> Result<&mut GatewayClient, String> {
        if root == self.path {
            return self
                .gateway
                .as_mut()
                .ok_or_else(|| "gateway unavailable".to_owned());
        }
        self.root_gateways
            .get_mut(root)
            .map(|(_, gateway)| gateway)
            .ok_or_else(|| format!("root gateway unavailable or untrusted: {}", root.display()))
    }

    fn mutation_relatives(
        &self,
        from: &Path,
        to: &Path,
    ) -> Result<(PathBuf, String, String), String> {
        let (from_root, from_relative) = self.root_relative(from)?;
        let (to_root, to_relative) = self.root_relative(to)?;
        if from_root != to_root {
            return Err(format!(
                "cannot mutate across workspace roots: {} -> {}",
                from_root.display(),
                to_root.display()
            ));
        }
        Ok((from_root, from_relative, to_relative))
    }

    fn reject_cross_root(&self, from: &Path, to: &Path) -> Result<(), String> {
        let from_root = self.roots.owning_root(from).map(|root| &root.path);
        let to_root = self.roots.owning_root(to).map(|root| &root.path);
        if let (Some(from_root), Some(to_root)) = (from_root, to_root)
            && from_root != to_root
        {
            return Err(format!(
                "cannot mutate across workspace roots: {} -> {}",
                from_root.display(),
                to_root.display()
            ));
        }
        Ok(())
    }
}
