use super::App;
use super::thread_title::fallback_thread_title;
use crate::app_event::AppEvent;
use crate::app_server_session::AppServerSession;
use crate::conversation::button_style;
use crate::history_cell::UserHistoryCell;
use crate::history_cell::sanitize_user_text;
use crate::line_truncation::truncate_line_with_ellipsis_if_overflow;
use crate::tui::Tui;
use crate::width::display_width;
use crossterm::event::MouseButton;
use crossterm::event::MouseEvent;
use crossterm::event::MouseEventKind;
use ratatui::buffer::Buffer;
use ratatui::layout::Margin;
use ratatui::layout::Position;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Chats,
    New,
    Sidecar,
    Settings,
}

fn header_line(
    directory: &str,
    branch: Option<&str>,
    title: String,
    width: usize,
) -> Line<'static> {
    let separator = if directory.contains('/') { '/' } else { '\\' };
    let mut parts = directory.split(separator);
    let leaf = parts.next_back().unwrap_or_default();
    let mut compact = String::new();
    for part in parts {
        if part.ends_with(':') || matches!(part, "." | "..") {
            compact.push_str(part);
        } else if let Some(initial) = part.graphemes(true).next() {
            compact.push_str(initial);
        }
        compact.push(separator);
    }
    compact.push_str(leaf);
    let reserved = display_width(&title).min(12) + 2;
    let mut spans = Vec::new();
    if let Some(cwd) = [compact.as_str(), leaf]
        .into_iter()
        .find(|path| !path.is_empty() && display_width(path) + reserved <= width)
    {
        if let Some(branch) = branch.filter(|s| !s.is_empty())
            && display_width(cwd) + display_width(branch) + display_width(&title) + 5 <= width
        {
            spans.push(format!("{cwd} · {branch}: ").dim());
        } else {
            spans.push(format!("{cwd}: ").dim());
        }
    }
    spans.push(title.bold());
    truncate_line_with_ellipsis_if_overflow(Line::from(spans), width).centered()
}

impl App {
    fn header_parent(&self) -> Option<codex_protocol::ThreadId> {
        self.conversation_frame
            .side_pane()
            .filter(|panes| panes.passive.x < panes.focused.x)
            .map(|panes| panes.passive_thread)
    }

    fn header_view(&self) -> &super::thread_views::ThreadView {
        self.header_parent()
            .and_then(|id| self.view_for_thread(id))
            .unwrap_or_else(|| self.thread_views.current())
    }

    fn chat_header_title(&self) -> String {
        let view = self.header_view();
        let thread = self
            .header_parent()
            .or_else(|| self.current_displayed_thread_id())
            .or(self.primary_thread_id)
            .and_then(|id| self.threads.overview.threads.get(&id))
            .and_then(Option::as_ref);
        if let Some(name) = view
            .chat_widget
            .thread_name()
            .or_else(|| thread.and_then(|row| row.name.clone()))
            .filter(|s| !s.trim().is_empty())
        {
            return sanitize_user_text(name.into())
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
        }
        let preview = thread
            .map(|row| row.preview.as_str())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                view.transcript_cells.iter().find_map(|cell| {
                    let prompt = cell.as_any().downcast_ref::<UserHistoryCell>()?;
                    (!prompt.message.trim().is_empty()).then_some(prompt.message.as_str())
                })
            });
        preview
            .and_then(|message| {
                let prefix: String = message.chars().take(512).collect();
                fallback_thread_title(&sanitize_user_text(prefix.into()))
            })
            .unwrap_or_else(|| "New chat".to_string())
    }

    pub(super) fn paint_chat_strip(&mut self, area: Rect, buf: &mut Buffer) {
        let gap = u16::from(area.width >= 32);
        let (label, width) = if area.width >= 22 {
            (" Sidecar ", 9)
        } else {
            (" ≡ ", 3)
        };
        let title = area.inner(Margin::new((width + 3).max(10) + 2 * gap, 0));
        if title.width >= 4 {
            let cwd = self.header_view().chat_widget.session_cwd().to_path_buf();
            let directory = if self.app_server_target.uses_remote_workspace() {
                cwd.display().to_string()
            } else {
                crate::status::format_directory_display(&cwd, None)
            };
            let directory = sanitize_user_text(directory.into()).replace(['\n', '\t'], " ");
            header_line(
                &directory,
                self.header_view().chat_widget.conversation_branch(),
                self.chat_header_title(),
                usize::from(title.width),
            )
            .render(title, buf);
        }
        let files =
            self.local_settings.workspace_enabled(&self.config) && self.sidebar_chooser_available();
        let show_chats = self.conversation_frame.command_center.is_some();
        let show_files = self.sidecar_open();
        let mut button = |action, label: &'static str, x, width, active| {
            let rect = Rect::new(x, area.y, width, 1);
            let mut style = button_style(active);
            if action == Action::Settings {
                style = style.fg(crate::conversation::accent());
            }
            Line::styled(label, style).render(rect, buf);
            self.conversation_frame.chat_targets.push((rect, action));
        };
        let (chats, left_width) = if area.width >= 32 {
            ("  Chats  ", 9)
        } else {
            (" Chats ", 7)
        };
        button(Action::Chats, chats, area.x, left_width, show_chats);
        button(Action::New, " + ", area.x + left_width + gap, 3, false);
        button(
            Action::Settings,
            " ● ",
            area.right() - if files { width + 3 + gap } else { 3 },
            3,
            false,
        );
        if files {
            button(
                Action::Sidecar,
                label,
                area.right() - width,
                width,
                show_files,
            );
        }
    }

    fn sidecar_open(&self) -> bool {
        self.sidebar()
            .is_some_and(|pane| pane.visible_content().is_some())
    }

    pub(super) fn chat_strip_target(&self, point: Position) -> Option<(Rect, Action)> {
        self.conversation_frame
            .chat_targets
            .iter()
            .copied()
            .find(|(rect, _)| rect.contains(point))
    }

    pub(super) fn chat_strip_click(&self, tui: &Tui, mouse: MouseEvent) -> Option<Action> {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left)
            || !mouse.modifiers.is_empty()
            || !tui.is_owned_screen()
            || self.overlay.is_some()
            || self.pane_resize.is_some()
            || self.sidebar().is_some_and(|pane| pane.close.is_some())
            || !self.chat_widget.no_modal_or_popup_active()
            || (self.agents_overview.workspace.is_open()
                && self
                    .agents_overview
                    .workspace
                    .view
                    .as_ref()
                    .is_some_and(|view| view.owns_nested_input()))
        {
            return None;
        }
        let (_, action) = self.chat_strip_target((mouse.column, mouse.row).into())?;
        (!self.reconnect.offline || matches!(action, Action::Chats | Action::Settings))
            .then_some(action)
    }

    pub(super) async fn activate_chat_strip(
        &mut self,
        tui: &mut Tui,
        server: &mut AppServerSession,
        action: Action,
    ) {
        self.cancel_pending_key_chord();
        match action {
            Action::Chats if self.conversation_frame.command_center.is_some() => {
                self.close_workspace_center(tui);
                self.cancel_cloud_inventory_refresh(server).await;
            }
            Action::Chats => self.app_event_tx.send(AppEvent::OpenAgentsOverview),
            Action::New => self.app_event_tx.send(AppEvent::NewAgentsOverviewSession {
                backend_id: self.app_server_backend_id,
                cwd: Some(self.header_view().chat_widget.session_cwd().to_path_buf()),
            }),
            Action::Settings => {
                self.focus_workspace_composer(tui);
                self.chat_widget.open_convex_settings();
            }
            Action::Sidecar => {
                self.focus_workspace_composer(tui);
                let result = if self.sidecar_open() {
                    self.hide_sidebar(tui, server).await
                } else if self.sidebar_is_hidden() {
                    self.restore_sidebar(tui, server).await
                } else {
                    self.open_sidebar_tabs(tui, server).await
                };
                if let Err(err) = result {
                    self.chat_widget.add_error_message(err.to_string());
                }
            }
        }
        tui.frame_requester().schedule_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::agents_overview::tests::overview_thread;
    use crate::app::owned_transcript::tests::buffer_text;
    use crate::app::owned_transcript::tests::user_cell;
    use crate::app::test_support::enable_side_retention;
    use crate::app::tests::make_test_app_with_channels;
    use codex_app_server_protocol::ThreadStatus;
    use codex_protocol::ThreadId;
    use pretty_assertions::assert_eq;
    use ratatui::layout::Size;

    #[test]
    fn conversation_columns_expand_inside_the_available_pane() {
        for (columns, width) in [(56, 56), (120, 96), (159, 115), (160, 116), (225, 136)] {
            let outer = Rect::new(17, 3, columns, 40);
            let area = crate::conversation::reading_area(outer, None);
            assert_eq!(area.width, width);
            assert!((area.x - outer.x).abs_diff(outer.right() - area.right()) <= 1);
            assert_eq!(
                crate::conversation::reading_area(outer, Some(93)).width,
                columns.min(93)
            );
        }
    }

    #[test]
    fn header_prioritizes_the_title_when_space_is_limited() {
        let header = |width| {
            header_line(
                "~/Repositories/nix-flake",
                None,
                "Settings".to_string(),
                width,
            )
            .to_string()
        };
        assert_eq!(header(40), "~/R/nix-flake: Settings");
        let branch = |width| {
            header_line(
                "~/Repositories/nix-flake",
                Some("main"),
                "Settings".to_string(),
                width,
            )
            .to_string()
        };
        assert_eq!(branch(40), "~/R/nix-flake · main: Settings");
        assert_eq!(branch(24), header(24));
        assert_eq!(header(20), "nix-flake: Settings");
        assert_eq!(header(12), "Settings");
        assert_eq!(header(6), "Setti…");
    }

    #[tokio::test]
    async fn pane_controls_stay_at_the_edges_when_the_transcript_width_changes()
    -> color_eyre::Result<()> {
        let (mut app, _events, _ops) = make_test_app_with_channels().await;
        enable_side_retention(&mut app)?;
        let size = Size::new(120, 24);
        let mut tui = crate::tui::test_support::make_test_tui_with_size(size)?;
        tui.set_owned_screen(true)?;
        let first = ThreadId::new();
        let second = ThreadId::new();
        crate::conversation::with_enabled(|| {
            for (id, name) in [(first, "Review"), (second, "Draft")] {
                app.primary_thread_id = Some(id);
                app.configure_test_thread_quiet(id);
                app.threads.overview.threads.insert(
                    id,
                    Some(overview_thread(id, None, name, ThreadStatus::Idle)),
                );
                app.render_owned_transcript(&mut tui, size).unwrap();
            }
            let screen = buffer_text(tui.terminal.previous_buffer());
            let row = screen.lines().next().unwrap();
            let left = app.chat_strip_target(Position::new(0, 0)).unwrap().0;
            let right = app.chat_strip_target(Position::new(119, 0)).unwrap().0;
            assert_eq!(left.x, size.width - right.right());
            assert_eq!(left.width, right.width);
            let middle: String = row.chars().skip(28).take(64).collect();
            assert!(middle.trim().ends_with(": Draft"));
            assert_eq!(
                middle.len() - middle.trim_start().len(),
                (64 - display_width(middle.trim())) / 2
            );
            assert!(!row.contains("Review"));
            assert!(app.chat_strip_target(Position::new(59, 0)).is_none());
            for (label, action) in [
                ("Chats", Action::Chats),
                ("+", Action::New),
                ("Sidecar", Action::Sidecar),
                ("●", Action::Settings),
            ] {
                let click = MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: row[..row.find(label).expect(label)].chars().count() as u16,
                    row: 0,
                    modifiers: crossterm::event::KeyModifiers::NONE,
                };
                assert_eq!(app.chat_strip_click(&tui, click), Some(action));
                app.reconnect.offline = true;
                let offline = match action {
                    Action::Chats | Action::Settings => Some(action),
                    Action::New | Action::Sidecar => None,
                };
                assert_eq!(app.chat_strip_click(&tui, click), offline);
                app.reconnect.offline = false;
            }
            app.local_settings.tui.max_conversation_width = Some(98);
            app.render_owned_transcript(&mut tui, size).unwrap();
            assert_eq!(
                app.chat_strip_target(Position::new(0, 0)).unwrap().1,
                Action::Chats
            );
            let transcript = app.transcript_view.remaining_area();
            assert_eq!((transcript.x, transcript.width), (11, 98));
            let screen = buffer_text(tui.terminal.previous_buffer());
            assert!(screen.lines().any(|row| row.starts_with(&"─".repeat(120))));
        });
        Ok(())
    }

    #[tokio::test]
    async fn unnamed_chat_uses_the_first_prompt_and_keeps_actions_in_narrow_panes()
    -> color_eyre::Result<()> {
        let (mut app, _events, _ops) = make_test_app_with_channels().await;
        enable_side_retention(&mut app)?;
        let id = ThreadId::new();
        app.primary_thread_id = Some(id);
        app.configure_test_thread_quiet(id);
        assert_eq!(app.chat_header_title(), "New chat");
        app.transcript_cells
            .push(user_cell("Review **my** changes"));
        app.transcript_cells.push(user_cell("Later message"));
        assert_eq!(app.chat_header_title(), "Review my changes");
        let area = Rect::new(4, 2, 28, 1);
        let mut buf = Buffer::empty(area);
        app.paint_chat_strip(area, &mut buf);
        let row = buffer_text(&buf);
        assert!(row.starts_with(" Chats  + "));
        assert!(row.contains("Rev…"));
        assert!(row.ends_with("Sidecar"));
        Ok(())
    }
}
