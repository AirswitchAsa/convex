use super::ChatComposer;
use super::ComposerRenderOptions;
use super::InputResult;
use crate::conversation::SessionInfo;
use crate::conversation::accent;
use crate::conversation::muted;
use crate::line_truncation::line_width;
use crate::line_truncation::truncate_line_with_ellipsis_if_overflow;
use crate::width::display_width;
use crossterm::event::MouseButton;
use crossterm::event::MouseEvent;
use crossterm::event::MouseEventKind;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Widget;
use std::cell::Cell;

#[derive(Default)]
pub(super) struct SendButton {
    area: Cell<Option<Rect>>,
    model: Cell<Option<Rect>>,
    pressed: Option<(Rect, u64)>,
}

fn model_label(name: &str) -> String {
    if let Some((prefix, rest)) = name.split_once('-')
        && prefix.eq_ignore_ascii_case("gpt")
        && rest.starts_with(|c: char| c.is_ascii_digit())
    {
        return format!("GPT-{}", rest.replacen(' ', "-", 1));
    }
    name.to_owned()
}

fn usage_line(info: SessionInfo<'_>, width: usize) -> Line<'static> {
    let quiet = muted();
    let percent = info.context_tokens.map_or_else(
        || "—".to_string(),
        |(used, size)| {
            let percent = (100.0 * used as f64 / size as f64)
                .round()
                .clamp(0.0, 100.0);
            format!("{percent}%")
        },
    );
    let tokens = info.context_tokens.map(|(used, size)| {
        let compact = |n| crate::status::format_tokens_compact(n).replace('K', "k");
        format!("{}/{}", compact(used), compact(size))
    });
    let usage = info.usage;
    let windows = [("5h", 5, usage.five_hour), ("week", 7, usage.week)];
    let has_usage = usage.five_hour.is_some() || usage.week.is_some();
    let [filled, partial, empty] = crate::conversation::usage_colors();
    let mut grid = Vec::new();
    for (name, columns, window) in windows {
        let Some(window) = window else { continue };
        if !grid.is_empty() {
            grid.push("  ".into());
        }
        grid.push(format!("{name} ").into());
        let halves = match window.used {
            ..=0 => 0,
            100.. => columns * 2,
            used => ((used as usize * columns * 2 + 50) / 100).clamp(1, columns * 2 - 1),
        };
        let remaining = columns - halves.div_ceil(2);
        grid.push("⣿".repeat(halves / 2).fg(filled).bold());
        if empty == ratatui::style::Color::Reset {
            if halves % 2 == 1 {
                grid.push("⡇".bold());
            }
            grid.push("⢕".repeat(remaining).dim());
        } else {
            if halves % 2 == 1 {
                grid.push("⣿".fg(partial));
            }
            grid.push("⣿".repeat(remaining).fg(empty));
        }
        if let Some(reset) = window.reset {
            let format = if name == "5h" {
                crate::clock_format::ClockFormat::system().time_format()
            } else {
                "%b%-d"
            };
            grid.push(format!(" {}", reset.format(format)).into());
        }
    }
    for (label, caption) in [("context", "  usage "), ("ctx", "  ")] {
        let mut line = Line::from(vec![
            format!("{label} ").fg(quiet),
            tokens.as_ref().unwrap_or(&percent).clone().bold(),
        ]);
        if has_usage {
            line.push_span(caption.fg(quiet));
            line.spans.extend(grid.iter().cloned());
        }
        if line_width(&line) <= width {
            if let (Some(count), Some(expiry)) = (usage.resets, usage.next_expiry) {
                let more = if count > 1 {
                    format!(" (+{})", count - 1)
                } else {
                    String::new()
                };
                let date = format!("{}{more}", expiry.format("%b%-d"));
                let label = "  reset expires ";
                if line_width(&line) + label.len() + display_width(&date) <= width {
                    line.push_span(label.fg(quiet));
                    line.push_span(date);
                }
            }
            return line;
        }
    }
    for (label, gap, include_short) in [("ctx", "  ", true), ("c", " ", true), ("c", " ", false)] {
        let mut spans = vec![format!("{label} ").fg(quiet), percent.clone().bold()];
        for (name, _, window) in windows {
            if let Some(window) = window
                && (include_short || name != "5h")
            {
                let name = if name == "week" && label == "c" {
                    "w"
                } else {
                    name
                };
                spans.push(format!("{gap}{name} ").fg(quiet));
                spans.push(format!("{}%", window.used).bold());
            }
        }
        let line = Line::from(spans);
        if line_width(&line) <= width {
            return line;
        }
    }
    let context = Line::from(vec!["c ".fg(quiet), percent.bold()]);
    if line_width(&context) <= width {
        context
    } else {
        Line::default()
    }
}

impl ChatComposer {
    fn can_click_send(&self) -> bool {
        self.draft.input_enabled
            && !self.blocks_direct_input
            && !self.is_empty()
            && !self.is_task_running
            && !self.queue_submissions
            && !self.popup_active()
            && !self.draft.is_bash_mode
            && self.history_search.is_none()
            && self.draft.textarea.vim_query().is_none()
    }

    pub(super) fn paint_controls(
        &self,
        composer: Rect,
        session: Option<Rect>,
        textarea: Rect,
        buf: &mut Buffer,
        options: ComposerRenderOptions<'_>,
        visible: bool,
    ) {
        self.send_button.area.set(None);
        self.send_button.model.set(None);
        if !visible || composer.width < 12 || composer.height < 2 {
            return;
        }
        let interactive = !options.unfocused && !options.is_dialog_backdrop;
        if let (Some(info), Some(row)) = (options.session_info, session) {
            let inset = if row.width >= 40 { 2 } else { 0 };
            let row = Rect::new(row.x + inset, row.y, row.width - inset, row.height);
            let model = Line::from(model_label(info.model));
            let effort = info.effort.map(|s| format!(" ({s})")).unwrap_or_default();
            let effort_width = display_width(&effort);
            let reserved = (line_width(&model) + effort_width + 2).clamp(8, 26);
            let budget = usize::from(row.width).saturating_sub(reserved);
            let usage = usage_line(info, budget);
            let used = line_width(&usage) as u16;
            usage.render(Rect { width: used, ..row }, buf);
            let width = usize::from(row.width.saturating_sub(used + 2));
            let (width, effort) = if width >= effort_width + line_width(&model) {
                (width - effort_width, effort.as_str())
            } else {
                (width, "")
            };
            let name = truncate_line_with_ellipsis_if_overflow(model, width);
            let label = Line::from(format!(" {name}{effort} ").bold());
            let size = line_width(&label) as u16;
            let rect = Rect::new(row.right() - size, row.y, size, 1);
            label.render(rect, buf);
            self.send_button.model.set(interactive.then_some(rect));
        }
        if interactive
            && composer.width >= 24
            && textarea.height > 0
            && options.surface_right_reserve == 0
            && options.textarea_right_reserve == 3
            && self.can_click_send()
        {
            let area = Rect::new(composer.right() - 3, textarea.bottom() - 1, 3, 1);
            let label = Span::from(" ↑ ").fg(accent()).bold();
            buf.set_span(area.x, area.y, &label, area.width);
            self.send_button.area.set(Some(area));
        }
    }

    pub(in crate::bottom_pane) fn button_at(
        &self,
        point: ratatui::layout::Position,
    ) -> Option<Rect> {
        [self.send_button.area.get(), self.send_button.model.get()]
            .into_iter()
            .flatten()
            .find(|r| r.contains(point))
    }

    pub(in crate::bottom_pane) fn clicked_model(&self, event: MouseEvent) -> bool {
        event.kind == MouseEventKind::Down(MouseButton::Left)
            && event.modifiers.is_empty()
            && self
                .send_button
                .model
                .get()
                .is_some_and(|rect| rect.contains((event.column, event.row).into()))
    }

    pub(in crate::bottom_pane) fn click_send(&mut self, event: MouseEvent) -> Option<InputResult> {
        let pressed = self.send_button.pressed.take();
        let area = self.send_button.area.get()?;
        if !event.modifiers.is_empty()
            || !area.contains((event.column, event.row).into())
            || !self.can_click_send()
        {
            return None;
        }
        let target = (area, self.text_revision());
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.send_button.pressed = Some(target);
                Some(InputResult::None)
            }
            MouseEventKind::Up(MouseButton::Left) if pressed == Some(target) => {
                Some(self.handle_submission(false).0)
            }
            _ => None,
        }
    }
}
