//! First-frame owned layout with an editable composer at the bottom.
//! Measurement, paint, and cursor placement use the same bottom rectangle, including both footers.
//! Convex reuses the welcome surface until the live thread takes over.

use crossterm::cursor::SetCursorStyle;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Widget;
use std::cell::Cell;
use std::time::Duration;

use super::StartupDraftPump;
use super::StartupDraftSessionAction;
use crate::bottom_pane::CommandPopupPlacement;
use crate::bottom_pane::ComposerRenderOptions;
use crate::render::renderable::Renderable;
use crate::render::renderable::RenderableItem;
use crate::terminal_hyperlinks::HyperlinkParagraph;

pub(super) struct OwnedStartupLayout<'a> {
    pump: &'a StartupDraftPump,
    bottom: RenderableItem<'a>,
    pub(super) next_frame: Cell<Option<Duration>>,
}

impl<'a> OwnedStartupLayout<'a> {
    pub(super) fn new(pump: &'a StartupDraftPump) -> Self {
        Self {
            pump,
            next_frame: Cell::new(/*value*/ None),
            bottom: pump
                .bottom_pane
                .as_renderable_with_options(ComposerRenderOptions {
                    separate_status_line: true,
                    command_popup_placement: CommandPopupPlacement::Overlay,
                    ..ComposerRenderOptions::default()
                }),
        }
    }

    pub(super) fn bottom_area(&self, area: Rect) -> Rect {
        let height = self.bottom.desired_height(area.width).min(area.height);
        let spare = area.height - height;
        let footer = if crate::conversation::enabled() && !self.pump.submission_pending {
            spare.min(2)
        } else {
            0
        };
        Rect {
            y: area.y + spare - footer,
            height,
            ..area
        }
    }

    fn render_convex(&self, area: Rect, bottom: Rect, buf: &mut Buffer) {
        let top = if area.height >= 20 { 2 } else { 1 };
        let available = Rect {
            y: area.y.saturating_add(top),
            height: bottom.y.saturating_sub(area.y + top),
            ..area
        };
        self.next_frame
            .set(self.pump.blossom.borrow_mut().render_print(
                available.intersection(buf.area),
                buf,
                self.pump.bottom_pane.empty_state_composer(),
                self.pump.motion,
                /*loading*/ true,
            ));
        if bottom.bottom() < area.bottom() {
            let label = match self.pump.session_action {
                StartupDraftSessionAction::New => "starting…",
                StartupDraftSessionAction::NewWhileRunning => "new chat…",
                StartupDraftSessionAction::Resume => "resuming chat…",
                StartupDraftSessionAction::Fork => "forking chat…",
            };
            Line::from(vec!["  ◌ ".fg(crate::conversation::accent()), label.dim()])
                .render(Rect::new(area.x, bottom.bottom(), area.width, 1), buf);
        }
        self.bottom.render(bottom, buf);
    }
}

impl Renderable for OwnedStartupLayout<'_> {
    fn render(&self, area: Rect, buf: &mut Buffer) {
        let bottom = self.bottom_area(area);
        if crate::conversation::enabled() {
            return self.render_convex(area, bottom, buf);
        }
        let lines = self.pump.header.display_hyperlink_lines(area.width);
        let paragraph = HyperlinkParagraph::new(&lines, Style::default());
        let header = Rect {
            height: u16::try_from(paragraph.line_count(area.width))
                .unwrap_or(u16::MAX)
                .min(bottom.y.saturating_sub(area.y)),
            ..area
        };
        paragraph.render(header, buf);
        let message = match self.pump.session_action {
            StartupDraftSessionAction::New | StartupDraftSessionAction::NewWhileRunning => {
                let composer = (!self.pump.submission_pending)
                    .then(|| self.pump.bottom_pane.empty_state_composer())
                    .flatten();
                self.next_frame
                    .set(self.pump.blossom.borrow_mut().render_first_screen(
                        area,
                        Rect {
                            y: header.bottom(),
                            height: bottom.y.saturating_sub(header.bottom()),
                            ..area
                        },
                        buf,
                        composer,
                        self.pump.motion,
                    ));
                None
            }
            StartupDraftSessionAction::Resume => Some("  Resuming session…"),
            StartupDraftSessionAction::Fork => Some("  Forking session…"),
        };
        if let Some(message) = message
            && header.bottom() < bottom.y
        {
            message.dim().render(
                Rect {
                    y: header.bottom(),
                    height: 1,
                    ..area
                },
                buf,
            );
        }
        self.bottom.render(bottom, buf);
    }

    fn desired_height(&self, width: u16) -> u16 {
        if crate::conversation::enabled() {
            return self.bottom.desired_height(width).saturating_add(2);
        }
        let lines = self.pump.header.display_hyperlink_lines(width);
        u16::try_from(HyperlinkParagraph::new(&lines, Style::default()).line_count(width))
            .unwrap_or(u16::MAX)
            .saturating_add(self.bottom.desired_height(width))
    }

    fn cursor_pos(&self, area: Rect) -> Option<(u16, u16)> {
        self.bottom.cursor_pos(self.bottom_area(area))
    }

    fn cursor_style(&self, area: Rect) -> SetCursorStyle {
        self.bottom.cursor_style(self.bottom_area(area))
    }
}

#[cfg(test)]
#[path = "startup_draft_layout_tests.rs"]
mod tests;
