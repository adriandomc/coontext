//! Application layer — state, messages, theme, subscriptions, update/view.

pub mod message;
pub mod state;
pub mod subscription;
pub mod theme;

use std::sync::Arc;

use iced::Element;
use iced::Task;

pub use message::{CaptureMode, Message};
pub use state::{Coontext, View};

use crate::app::state::{Modal, Toast, ToastKind};
use crate::core::config::Config;
use crate::core::markdown;
use crate::core::project::Project;
use crate::core::recent::RecentProjects;
use crate::core::screenshot::{self, CaptureSettings, NamingPattern as CapNaming, ScreenCapture};
use crate::views;
use crate::widgets::markdown_editor::{CursorMove, EditorAction, Position};

impl Coontext {
    pub fn new() -> Self {
        let mut state = Self::default();
        // Load config
        if let Ok(cfg) = Config::load() {
            state.theme = cfg.theme;
            state.language = cfg.language;
            state.locale = cfg.language.resolve();
            state.preview_visible = cfg.preview_visible;
            state.sidebar_width = cfg.sidebar_width;
            state.editor.show_line_numbers = cfg.show_line_numbers;
            state.editor.word_wrap = cfg.word_wrap;
            state.editor.font_size = cfg.editor_font_size;
            state.editor.indent_spaces = cfg.indent_spaces.clamp(1, 16);
        }
        // Load recent projects from disk
        if let Ok(recent) = RecentProjects::load() {
            state.recent_projects = recent
                .entries
                .into_iter()
                .map(|e| state::RecentProject {
                    name: e.name,
                    path: e.path,
                    last_opened: e.last_opened,
                })
                .collect();
        }
        state
    }

    fn save_config(&self) {
        let cfg = Config {
            theme: self.theme,
            language: self.language,
            last_project: self.project.as_ref().map(|p| p.path.clone()),
            preview_visible: self.preview_visible,
            sidebar_width: self.sidebar_width_or_default(),
            show_line_numbers: self.editor.show_line_numbers,
            show_inline_images: true,
            word_wrap: self.editor.word_wrap,
            editor_font_size: self.editor.font_size,
            ui_font_size: 14.0,
            indent_spaces: self.editor.indent_spaces,
        };
        if let Err(e) = cfg.save() {
            tracing::warn!("config save: {e}");
        }
    }

    pub fn title(&self) -> String {
        let s = self.strings();
        match (&self.project, &self.current_file_id) {
            (Some(p), Some(fid)) => {
                let name = p
                    .files
                    .iter()
                    .find(|f| &f.id == fid)
                    .map(|f| f.name.as_str())
                    .unwrap_or("");
                s.title_project_file(&p.name, name, self.is_dirty)
            }
            (Some(p), None) => s.title_project(&p.name),
            _ => s.app_name.to_string(),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NavigateTo(view) => {
                self.view = view;
                Task::none()
            }
            Message::RequestCreateProject => {
                let dialog_title = self.strings().dialog_pick_folder_for_new_project;
                // `dialog_default_project_name` is `&'static str` so it can be
                // captured by reference inside the `Fn` closure that
                // `Task::perform` requires (we can't move a `String` into an
                // `Fn` since that needs `FnOnce`).
                let default_name: &'static str = self.strings().dialog_default_project_name;
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title(dialog_title)
                            .pick_folder()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    move |maybe_path| {
                        if let Some(path) = maybe_path {
                            let name = path
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| default_name.to_string());
                            Message::ProjectCreated(
                                Project::create(&path, &name).map_err(|e| Arc::new(e.to_string())),
                            )
                        } else {
                            Message::None
                        }
                    },
                )
            }
            Message::RequestOpenProject => {
                let dialog_title = self.strings().dialog_open_project_folder;
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title(dialog_title)
                            .pick_folder()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    |maybe_path| {
                        if let Some(path) = maybe_path {
                            Message::ProjectOpened(
                                Project::open(&path).map_err(|e| Arc::new(e.to_string())),
                            )
                        } else {
                            Message::None
                        }
                    },
                )
            }
            Message::OpenRecentProject(path) => match Project::open(&path) {
                Ok(p) => self.on_project_loaded(p),
                Err(e) => {
                    let s = self.strings();
                    self.show_error(s.error_with(s.error_open, e));
                    Task::none()
                }
            },
            Message::ProjectCreated(result) => match result {
                Ok(p) => self.on_project_loaded(p),
                Err(e) => {
                    let s = self.strings();
                    self.show_error(s.error_with(s.error_create_project, e));
                    Task::none()
                }
            },
            Message::ProjectOpened(result) => match result {
                Ok(p) => self.on_project_loaded(p),
                Err(e) => {
                    let s = self.strings();
                    self.show_error(s.error_with(s.error_open_project, e));
                    Task::none()
                }
            },
            Message::CloseProject => {
                self.project = None;
                self.current_file_id = None;
                self.editor = Default::default();
                self.view = View::Welcome;
                Task::none()
            }
            Message::RequestNewFile => {
                self.modal = Some(Modal::NewFile {
                    name: String::new(),
                });
                iced::widget::text_input::focus(iced::widget::text_input::Id::new("modal-input"))
            }
            Message::CreateFile(name) => {
                if let Some(project) = self.project.as_mut() {
                    match project.create_file(&name) {
                        Ok(file) => {
                            let id = file.id.clone();
                            self.current_file_id = Some(id.clone());
                            self.editor = Default::default();
                            self.editor.focused = true;
                            self.editor.set_project_path(project.path.clone());
                            self.is_dirty = false;
                            return Task::done(Message::OpenFile(id));
                        }
                        Err(e) => {
                            let s = self.strings();
                            self.show_error(s.error_with(s.error_create_file, e));
                        }
                    }
                }
                Task::none()
            }
            Message::OpenFile(file_id) => {
                if let Some(project) = self.project.as_mut() {
                    let _ = project.set_active_file(&file_id);
                    let path = project
                        .files
                        .iter()
                        .find(|f| f.id == file_id)
                        .map(|f| project.file_path(&f.name));
                    if let Some(p) = path {
                        let load_id = file_id.clone();
                        return Task::perform(
                            async move {
                                tokio::fs::read_to_string(&p)
                                    .await
                                    .map(|s| (load_id, s))
                                    .map_err(|e| Arc::new(e.to_string()))
                            },
                            Message::FileLoaded,
                        );
                    }
                }
                Task::none()
            }
            Message::FileLoaded(Ok((file_id, content))) => {
                self.current_file_id = Some(file_id);
                self.editor.load(&content);
                self.editor.focused = true;
                self.is_dirty = false;
                // Reset the editor scroll to the top of the freshly-loaded
                // file. Without this it would inherit whatever scroll offset
                // was set by the previously-active file.
                iced::widget::scrollable::scroll_to(
                    crate::views::editor::EDITOR_SCROLL_ID.clone(),
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                )
            }
            Message::FileLoaded(Err(e)) => {
                let s = self.strings();
                self.show_error(s.error_with(s.error_load_file, e));
                Task::none()
            }
            Message::SaveFile => self.save_current_file(),
            Message::FileSaved(Ok(_)) => {
                self.is_dirty = false;
                self.show_toast(self.strings().toast_saved, ToastKind::Success);
                Task::none()
            }
            Message::FileSaved(Err(e)) => {
                let s = self.strings();
                self.show_error(s.error_with(s.error_save, e));
                Task::none()
            }
            Message::DeleteFile(file_id) => {
                if let Some(project) = self.project.as_mut() {
                    if let Err(e) = project.delete_file(&file_id) {
                        let s = self.locale.strings();
                        self.show_error(s.error_with(s.error_delete, e));
                    }
                    if self.current_file_id.as_deref() == Some(file_id.as_str()) {
                        self.current_file_id = None;
                        self.editor = Default::default();
                    }
                }
                Task::none()
            }
            Message::RenameFile { file_id, new_name } => {
                if let Some(project) = self.project.as_mut() {
                    if let Err(e) = project.rename_file(&file_id, &new_name) {
                        let s = self.locale.strings();
                        self.show_error(s.error_with(s.error_rename, e));
                    }
                }
                Task::none()
            }
            Message::Editor(action) => {
                let cursor_changed = action_changes_cursor(&action);
                let modified = self.editor.apply(action);
                if modified {
                    self.is_dirty = true;
                }
                if cursor_changed || modified {
                    self.ensure_cursor_visible()
                } else {
                    Task::none()
                }
            }
            Message::ContentChanged => {
                self.is_dirty = true;
                Task::none()
            }
            Message::TriggerCapture(mode) => {
                tracing::info!("Message::TriggerCapture received: {:?}", mode);
                self.trigger_capture(mode)
            }
            Message::CaptureCompleted(Ok(result)) => self.on_capture_completed(result),
            Message::CaptureCompleted(Err(e)) => {
                if e.as_str() == "user cancelled capture" {
                    // Silent
                } else {
                    let s = self.strings();
                    self.show_error(s.error_with(s.error_capture, e));
                }
                Task::none()
            }
            Message::TogglePreview => {
                self.preview_visible = !self.preview_visible;
                self.save_config();
                Task::none()
            }
            Message::ToggleSidebar => {
                if self.sidebar_width > 0.0 {
                    self.sidebar_width = 0.0;
                } else {
                    self.sidebar_width = 220.0;
                }
                self.save_config();
                Task::none()
            }
            Message::ResizeSidebar(w) => {
                self.sidebar_width = w.max(0.0);
                self.save_config();
                Task::none()
            }
            Message::SetTheme(t) => {
                self.theme = t;
                self.save_config();
                Task::none()
            }
            Message::SetLanguage(lang) => {
                self.language = lang;
                self.locale = lang.resolve();
                self.save_config();
                Task::none()
            }
            Message::SetIndentSpaces(n) => {
                self.editor.indent_spaces = n.clamp(1, 16);
                self.save_config();
                Task::none()
            }
            Message::ToggleWordWrap => {
                self.editor.word_wrap = !self.editor.word_wrap;
                self.save_config();
                Task::none()
            }
            Message::EditorScrolled(viewport) => {
                let offset = viewport.absolute_offset();
                self.editor_scroll_y = offset.y;
                self.editor_viewport_h = viewport.bounds().height;
                Task::none()
            }
            Message::ShowEditorContextMenu(point) => {
                self.context_menu = Some(point);
                Task::none()
            }
            Message::CloseEditorContextMenu => {
                self.context_menu = None;
                Task::none()
            }
            Message::EditorMenuCopy => {
                self.context_menu = None;
                if let Some(text) = self.editor_selected_text() {
                    iced::clipboard::write(text)
                } else {
                    Task::none()
                }
            }
            Message::EditorMenuCut => {
                self.context_menu = None;
                if let Some(text) = self.editor_selected_text() {
                    self.editor.apply(EditorAction::Cut);
                    self.is_dirty = true;
                    Task::batch([iced::clipboard::write(text), self.ensure_cursor_visible()])
                } else {
                    Task::none()
                }
            }
            Message::EditorMenuPaste => {
                self.context_menu = None;
                iced::clipboard::read().map(Message::EditorMenuPasteText)
            }
            Message::EditorMenuPasteText(maybe_text) => {
                if let Some(text) = maybe_text {
                    if !text.is_empty() {
                        self.editor.apply(EditorAction::Insert(text));
                        self.is_dirty = true;
                        return self.ensure_cursor_visible();
                    }
                }
                Task::none()
            }
            Message::EditorMenuSelectAll => {
                self.context_menu = None;
                self.editor.apply(EditorAction::SelectAll);
                Task::none()
            }
            Message::Escape => {
                if self.context_menu.is_some() {
                    self.context_menu = None;
                } else if self.modal.is_some() {
                    self.modal = None;
                }
                Task::none()
            }
            Message::InstallMenuBar => {
                crate::services::menubar::install_for_nsapp();
                Task::none()
            }
            Message::ShowModal(m) => {
                self.modal = Some(m);
                iced::widget::text_input::focus(iced::widget::text_input::Id::new("modal-input"))
            }
            Message::UpdateModal(m) => {
                self.modal = Some(m);
                Task::none()
            }
            Message::UpdateModalText(new_text) => {
                if let Some(m) = &self.modal {
                    self.modal = Some(m.with_text(new_text));
                }
                Task::none()
            }
            Message::OpenRenameModal(file_id) => {
                if let Some(project) = self.project.as_ref() {
                    if let Some(file) = project.files.iter().find(|f| f.id == file_id) {
                        // Strip .md so the user only edits the base name
                        let name_no_ext = file
                            .name
                            .strip_suffix(".md")
                            .unwrap_or(&file.name)
                            .to_string();
                        self.modal = Some(Modal::RenameFile {
                            file_id,
                            name: name_no_ext,
                        });
                        return iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                            "modal-input",
                        ));
                    }
                }
                Task::none()
            }
            Message::ConfirmModal => {
                let modal = self.modal.take();
                match modal {
                    Some(Modal::NewFile { name }) => {
                        let trimmed = name.trim();
                        if trimmed.is_empty() {
                            return Task::none();
                        }
                        Task::done(Message::CreateFile(trimmed.to_string()))
                    }
                    Some(Modal::RenameFile { file_id, name }) => {
                        let trimmed = name.trim().to_string();
                        if trimmed.is_empty() {
                            return Task::none();
                        }
                        if let Some(project) = self.project.as_mut() {
                            match project.rename_file(&file_id, &trimmed) {
                                Ok(()) => {
                                    self.show_toast(
                                        self.locale.strings().toast_renamed,
                                        ToastKind::Success,
                                    );
                                    // If the active file was renamed, reload its content
                                    // so the editor shows the rewritten image refs.
                                    if self.current_file_id.as_ref() == Some(&file_id) {
                                        return Task::done(Message::OpenFile(file_id));
                                    }
                                }
                                Err(e) => {
                                    let s = self.locale.strings();
                                    self.show_error(s.error_with(s.error_rename, e));
                                }
                            }
                        }
                        Task::none()
                    }
                    Some(other) => {
                        self.modal = Some(other);
                        Task::none()
                    }
                    None => Task::none(),
                }
            }
            Message::CloseModal => {
                self.modal = None;
                Task::none()
            }
            Message::ShowToast(t) => {
                self.toast = Some(t);
                Task::none()
            }
            Message::DismissToast => {
                self.toast = None;
                Task::none()
            }
            Message::Shortcut(s) => match s {
                crate::services::Shortcut::CaptureRegion => {
                    self.update(Message::TriggerCapture(CaptureMode::Region))
                }
                crate::services::Shortcut::CaptureFullScreen => {
                    self.update(Message::TriggerCapture(CaptureMode::FullScreen))
                }
                crate::services::Shortcut::CaptureWindow => {
                    self.update(Message::TriggerCapture(CaptureMode::Window))
                }
                crate::services::Shortcut::ToggleApp => Task::none(),
                crate::services::Shortcut::QuickNote => Task::done(Message::RequestNewFile),
            },
            Message::TrayOpen => Task::none(),
            Message::Menu(action) => self.handle_menu_action(action),
            Message::TrayQuit => iced::exit(),
            Message::FileChangedExternally(_) => Task::none(),
            Message::WindowFocused => Task::none(),
            Message::WindowUnfocused => Task::none(),
            Message::Tick => {
                // Auto-dismiss toast after 2.5s
                let mut tasks: Vec<Task<Message>> = Vec::new();
                if let Some(t) = &self.toast {
                    if t.shown_at.elapsed() > std::time::Duration::from_millis(2500) {
                        self.toast = None;
                    }
                }
                // Auto-save every ~5 seconds if dirty
                if self.is_dirty
                    && self.project.is_some()
                    && self.current_file_id.is_some()
                    && self.last_autosave.elapsed() > std::time::Duration::from_secs(5)
                {
                    self.last_autosave = std::time::Instant::now();
                    tasks.push(self.save_current_file());
                }
                // Cursor blink
                self.editor.cursor.update_blink();
                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }
            Message::None => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let base: Element<Message> = match self.view {
            View::Welcome => views::welcome::view(self),
            View::Editor => views::editor::view(self),
            View::Settings => views::settings::view(self),
        };

        // Always wrap in a stack — even with no overlays — so that toggling a
        // toast, modal, or context menu only adds/removes children at later
        // positions instead of changing the root widget tag. Iced's tree
        // differ pairs children by position, so the base view (and its
        // scrollable scroll state) is preserved across overlay show/hide.
        let mut layers: Vec<Element<Message>> = Vec::with_capacity(4);
        layers.push(base);
        if let Some(point) = self.context_menu {
            let has_selection = !self.editor.cursor.selection.is_empty();
            layers.push(crate::widgets::context_menu::view(
                point,
                has_selection,
                self.strings(),
            ));
        }
        if let Some(m) = &self.modal {
            layers.push(crate::widgets::modal::view(m, self.strings()));
        }
        if let Some(t) = &self.toast {
            layers.push(crate::widgets::toast::view(t));
        }
        iced::widget::stack(layers).into()
    }

    pub fn theme(&self) -> iced::Theme {
        self.theme.to_iced()
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        subscription::global(self)
    }

    // -- helpers ----------------------------------------------------------------

    fn on_project_loaded(&mut self, project: Project) -> Task<Message> {
        // Persist to recent
        let mut recent = RecentProjects::load().unwrap_or_default();
        recent.touch(&project.name, &project.path);
        let _ = recent.save();
        self.recent_projects = recent
            .entries
            .iter()
            .map(|e| state::RecentProject {
                name: e.name.clone(),
                path: e.path.clone(),
                last_opened: e.last_opened,
            })
            .collect();

        let active_file_id = project.active_file().map(|f| f.id.clone());
        self.editor = Default::default();
        self.editor.set_project_path(project.path.clone());
        self.editor.focused = true;

        // Start file watcher for the project directory
        crate::services::watch_project(project.path.clone());

        self.project = Some(project);
        self.view = View::Editor;
        self.is_dirty = false;

        if let Some(id) = active_file_id {
            Task::done(Message::OpenFile(id))
        } else {
            // Empty project — auto-create a first file
            Task::done(Message::RequestNewFile)
        }
    }

    fn save_current_file(&mut self) -> Task<Message> {
        let Some(project) = self.project.as_ref() else {
            return Task::none();
        };
        let Some(file_id) = self.current_file_id.clone() else {
            return Task::none();
        };
        let Some(name) = project
            .files
            .iter()
            .find(|f| f.id == file_id)
            .map(|f| f.name.clone())
        else {
            return Task::none();
        };
        let path = project.file_path(&name);
        let content = self.editor.content();
        Task::perform(
            async move {
                tokio::fs::write(&path, content)
                    .await
                    .map(|_| file_id)
                    .map_err(|e| Arc::new(e.to_string()))
            },
            Message::FileSaved,
        )
    }

    fn trigger_capture(&mut self, mode: CaptureMode) -> Task<Message> {
        tracing::info!("trigger_capture: mode={:?}", mode);

        // Ensure a file is active so we know where to store the image
        if self.project.is_none() {
            tracing::warn!("trigger_capture: no project open");
            self.show_error(self.strings().toast_open_project_before_capture.to_string());
            return Task::none();
        }
        if self.current_file_id.is_none() {
            tracing::warn!("trigger_capture: no active file");
            self.show_error(self.strings().toast_select_file_before_capture.to_string());
            return Task::none();
        }

        let project = self.project.clone().unwrap();
        let file_id = self.current_file_id.clone().unwrap();
        let active_file = match project.files.iter().find(|f| f.id == file_id).cloned() {
            Some(f) => f,
            None => {
                tracing::error!(
                    "trigger_capture: current_file_id {} not found in project",
                    file_id
                );
                self.show_error(self.strings().toast_active_file_missing.to_string());
                return Task::none();
            }
        };
        let images_dir = project.images_path(&active_file.name);
        let file_name = active_file.name.clone();
        let sequence = active_file.screenshot_count + 1;
        tracing::info!(
            "trigger_capture: project={:?} file={} images_dir={} sequence={}",
            project.path,
            file_name,
            images_dir.display(),
            sequence
        );

        let settings = CaptureSettings {
            format: image::ImageFormat::Png,
            quality: project.settings.image_quality,
            max_width: project.settings.image_max_width,
            naming_pattern: match project.settings.screenshot_naming {
                crate::core::project::NamingPattern::Sequential => CapNaming::Sequential,
                crate::core::project::NamingPattern::Timestamp => CapNaming::Timestamp,
                crate::core::project::NamingPattern::Both => CapNaming::Both,
            },
        };

        // Give immediate feedback so the user knows the button registered.
        self.show_toast(self.strings().toast_waiting_capture, ToastKind::Info);

        Task::perform(
            async move {
                tracing::info!("capture task running...");
                let temp_path = match mode {
                    CaptureMode::Region => screenshot::trigger_native_region_capture().await?,
                    CaptureMode::FullScreen | CaptureMode::AllScreens => {
                        screenshot::trigger_native_fullscreen_capture().await?
                    }
                    CaptureMode::Window => screenshot::trigger_native_window_capture().await?,
                };
                tracing::info!("capture task: got temp file {}", temp_path.display());

                let img = image::open(&temp_path).map_err(|e| {
                    tracing::error!("image::open failed for {}: {}", temp_path.display(), e);
                    screenshot::CaptureError::EncodeFailed(e.to_string())
                })?;
                tracing::info!(
                    "capture task: loaded image {}x{}",
                    img.width(),
                    img.height()
                );

                let cap = ScreenCapture::new(settings);
                let result = cap.save(img, &images_dir, sequence, String::new())?;
                // Overwrite markdown_ref with the correct relative path computed
                // against the saved filename.
                let result = screenshot::CaptureResult {
                    markdown_ref: project.relative_image_ref(&file_name, &result.filename),
                    ..result
                };
                tracing::info!(
                    "capture task: saved to {} (markdown ref: {})",
                    result.path.display(),
                    result.markdown_ref
                );

                let _ = tokio::fs::remove_file(&temp_path).await;
                Ok::<_, screenshot::CaptureError>(result)
            },
            |res| match res {
                Ok(r) => Message::CaptureCompleted(Ok(r)),
                Err(e) => {
                    tracing::error!("capture task failed: {:?}", e);
                    Message::CaptureCompleted(Err(Arc::new(e.to_string())))
                }
            },
        )
    }

    fn on_capture_completed(
        &mut self,
        result: crate::core::screenshot::CaptureResult,
    ) -> Task<Message> {
        tracing::info!(
            "on_capture_completed: file={} md_ref={}",
            result.filename,
            result.markdown_ref
        );

        let snippet = markdown::image_reference_snippet(&result.markdown_ref, "Screenshot");
        // Insert snippet and place cursor at the blank line after the image
        self.editor.apply(EditorAction::Insert(snippet));
        self.editor.apply(EditorAction::Move(CursorMove::Up, false));
        // Update counter
        if let (Some(project), Some(file_id)) =
            (self.project.as_mut(), self.current_file_id.as_ref())
        {
            match project.increment_screenshot_count(file_id) {
                Ok(n) => tracing::info!("screenshot_count incremented to {}", n),
                Err(e) => tracing::warn!("failed to increment screenshot_count: {}", e),
            }
        }
        self.is_dirty = true;
        self.show_toast(
            self.strings().capture_success(&result.filename),
            ToastKind::Success,
        );
        // Auto-save after capture
        self.save_current_file()
    }

    fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            shown_at: std::time::Instant::now(),
        });
    }

    fn show_error(&mut self, message: String) {
        tracing::error!("{}", &message);
        self.last_error = Some(Arc::new(message.clone()));
        self.show_toast(message, ToastKind::Error);
    }

    /// Return the currently-selected text in the active editor, or `None` if
    /// no selection is active. This is the canonical "what would Cmd+C copy"
    /// for menu-driven actions, since the widget's own helper isn't reachable
    /// from the application update loop.
    fn editor_selected_text(&self) -> Option<String> {
        self.editor.selected_text()
    }

    /// Handle a click on a macOS menu-bar item by dispatching it to the
    /// appropriate existing behavior. Most items are equivalent to a
    /// toolbar button, a keyboard shortcut, or a context-menu entry, so we
    /// simply reuse the handlers that already exist.
    fn handle_menu_action(&mut self, action: crate::services::MenuAction) -> Task<Message> {
        use crate::services::MenuAction as A;
        match action {
            // File
            A::NewProject => Task::done(Message::RequestCreateProject),
            A::OpenProject => Task::done(Message::RequestOpenProject),
            A::NewFile => {
                if self.project.is_some() {
                    Task::done(Message::RequestNewFile)
                } else {
                    self.show_toast(
                        self.strings().toast_open_project_first,
                        crate::app::state::ToastKind::Warning,
                    );
                    Task::none()
                }
            }
            A::SaveFile => Task::done(Message::SaveFile),
            A::CloseProject => Task::done(Message::CloseProject),

            // Edit
            A::Undo => {
                let modified = self
                    .editor
                    .apply(crate::widgets::markdown_editor::EditorAction::Undo);
                if modified {
                    self.is_dirty = true;
                }
                self.ensure_cursor_visible()
            }
            A::Redo => {
                let modified = self
                    .editor
                    .apply(crate::widgets::markdown_editor::EditorAction::Redo);
                if modified {
                    self.is_dirty = true;
                }
                self.ensure_cursor_visible()
            }
            A::Cut => Task::done(Message::EditorMenuCut),
            A::Copy => Task::done(Message::EditorMenuCopy),
            A::Paste => Task::done(Message::EditorMenuPaste),
            A::SelectAll => Task::done(Message::EditorMenuSelectAll),

            // View
            A::TogglePreview => Task::done(Message::TogglePreview),
            A::ToggleSidebar => Task::done(Message::ToggleSidebar),
            A::ToggleWordWrap => Task::done(Message::ToggleWordWrap),

            // Capture
            A::CaptureRegion => Task::done(Message::TriggerCapture(CaptureMode::Region)),
            A::CaptureFullScreen => Task::done(Message::TriggerCapture(CaptureMode::FullScreen)),
            A::CaptureWindow => Task::done(Message::TriggerCapture(CaptureMode::Window)),

            // App
            A::Preferences => Task::done(Message::NavigateTo(View::Settings)),
            A::Quit => iced::exit(),
        }
    }

    /// If the cursor is currently outside the visible viewport of the editor
    /// scrollable, return a `Task` that scrolls just enough to bring it back
    /// into view (with a small margin). Otherwise return `Task::none()`.
    ///
    /// We use the EditorState's logical-line index multiplied by the editor's
    /// line height as an estimate for the cursor's content-space Y. That's
    /// exact when word wrap is off, and a slight underestimate when wrap is on
    /// (because wrapped paragraphs span multiple visual rows). For typical
    /// editing the underestimate is harmless — we just may need an extra
    /// scroll a few keystrokes later.
    fn ensure_cursor_visible(&self) -> Task<Message> {
        // Editor isn't visible at all → nothing to do.
        if self.view != View::Editor || self.editor_viewport_h <= 0.0 {
            return Task::none();
        }
        let line_h = (self.editor.font_size * 1.4).round();
        if line_h <= 0.0 {
            return Task::none();
        }
        let cursor_line = self.editor.cursor.position().line as f32;
        let cursor_top = cursor_line * line_h;
        let cursor_bottom = cursor_top + line_h;

        let visible_top = self.editor_scroll_y;
        let visible_bottom = visible_top + self.editor_viewport_h;
        // Keep a one-line margin so the cursor doesn't sit flush against the
        // edge of the viewport.
        let margin = line_h;

        let target_y = if cursor_top < visible_top + margin {
            // Cursor is above the visible area: scroll so the cursor sits one
            // line below the top edge.
            (cursor_top - margin).max(0.0)
        } else if cursor_bottom > visible_bottom - margin {
            // Cursor is below: scroll so the cursor sits one line above the
            // bottom edge.
            (cursor_bottom + margin - self.editor_viewport_h).max(0.0)
        } else {
            return Task::none();
        };

        // Avoid emitting no-op scroll commands which would still queue work.
        if (target_y - self.editor_scroll_y).abs() < 0.5 {
            return Task::none();
        }

        iced::widget::scrollable::scroll_to(
            crate::views::editor::EDITOR_SCROLL_ID.clone(),
            iced::widget::scrollable::AbsoluteOffset {
                x: 0.0,
                y: target_y,
            },
        )
    }
}

/// Whether an `EditorAction` can move the cursor (and therefore warrants an
/// ensure_cursor_visible call). Insertions/deletions also move the cursor.
fn action_changes_cursor(action: &crate::widgets::markdown_editor::EditorAction) -> bool {
    use crate::widgets::markdown_editor::EditorAction as A;
    matches!(
        action,
        A::Insert(_)
            | A::Backspace
            | A::Delete
            | A::DeleteWordBackward
            | A::DeleteWordForward
            | A::DeleteToLineStart
            | A::DeleteToLineEnd
            | A::Move(_, _)
            | A::MoveTo(_, _)
            | A::Click(_, _)
            | A::SelectWord(_)
            | A::SelectLine(_)
            | A::ExtendWordTo(_)
            | A::ExtendLineTo(_)
            | A::IndentSelection
            | A::OutdentSelection
            | A::Undo
            | A::Redo
            | A::Cut
            | A::Paste(_)
            | A::SelectAll
            | A::InsertSnippet(_, _)
    )
}

// Suppress unused warning on position type import in trigger_capture branch
#[allow(dead_code)]
const _UNUSED_POS: Option<Position> = None;
