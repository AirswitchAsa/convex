use super::*;
use crossterm::event::MouseButton;
use crossterm::event::MouseEvent;
use crossterm::event::MouseEventKind;
use std::ops::Range;

#[derive(PartialEq, Eq)]
pub(crate) struct ReplyBlock {
    key: EntryKey,
    range: Range<usize>,
}

impl TranscriptView {
    pub(crate) fn hovered_reply(
        &self,
        point: Option<ScreenPosition>,
        cells: &[Arc<dyn HistoryCell>],
    ) -> Option<ReplyBlock> {
        let point = point?;
        if !crate::conversation::enabled()
            || self.has_active_interaction()
            || !self.area.contains(point)
            || self.reader_link_at(point.x, point.y).is_some()
        {
            return None;
        }
        let row = self.visible.get(usize::from(point.y - self.area.y))?;
        let cells = self.snapshot().map_or(cells, |s| s.cells.as_ref());
        let cell = cells.get(row.index)?;
        if row.key != EntryKey::cell(cell) || !copy_mode::is_response(cell) {
            return None;
        }
        Some(ReplyBlock {
            key: row.key,
            range: row.layout.reply_range(row.row)?,
        })
    }

    pub(crate) fn paint_reply_copy(
        &self,
        point: Option<ScreenPosition>,
        cells: &[Arc<dyn HistoryCell>],
        buf: &mut Buffer,
    ) {
        let Some(block) = self.hovered_reply(point, cells) else {
            return;
        };
        let Some(row) = self.visible.iter().find(|row| row.key == block.key) else {
            return;
        };
        let first = row.layout.row_for_offset(block.range.start);
        let last = row.layout.row_for_offset(block.range.end);
        let tint = match crate::conversation::tint(0.10) {
            ratatui::style::Color::Reset => ratatui::style::Style::default().reversed(),
            color => ratatui::style::Style::default().bg(color),
        };
        for (y, row) in (self.area.y..self.area.bottom()).zip(&self.visible) {
            if row.key == block.key && (first..=last).contains(&row.row) {
                buf.set_style(Rect::new(self.area.x, y, self.area.width, 1), tint);
            }
        }
    }

    pub(crate) fn handle_reply_mouse(
        &mut self,
        event: MouseEvent,
        cells: &[Arc<dyn HistoryCell>],
    ) -> Option<ViewAction> {
        let point = ScreenPosition::new(event.column, event.row);
        let pressed = self.reply_press.take();
        if event.kind == MouseEventKind::Down(MouseButton::Left) && event.modifiers.is_empty() {
            self.reply_press = self
                .hovered_reply(Some(point), cells)
                .map(|block| (point, block));
        }
        let action = self.handle_mouse(event, cells);
        if event.kind == MouseEventKind::Up(MouseButton::Left)
            && event.modifiers.is_empty()
            && matches!(action, Some(ViewAction::Changed))
            && let Some((origin, block)) = pressed
            && origin == point
            && self.hovered_reply(Some(point), cells).as_ref() == Some(&block)
        {
            let row = &self.visible[usize::from(point.y - self.area.y)];
            let mut lines = Vec::new();
            row.layout.copy_lines(block.range, "", &[], &mut lines);
            let text = crate::markdown_copy::block_selection(&lines, 0);
            if !text.trim().is_empty() {
                return Some(ViewAction::CopyBlock(text));
            }
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history_cell::AgentMarkdownCell;
    use crate::transcript_view::tests::render;
    use crate::transcript_view::tests::text;
    use crossterm::event::MouseButton::Left;
    use crossterm::event::MouseEventKind::Down;
    use crossterm::event::MouseEventKind::Drag;
    use crossterm::event::MouseEventKind::Up;
    use std::path::Path;

    fn reply(s: &str) -> Vec<Arc<dyn HistoryCell>> {
        vec![Arc::new(AgentMarkdownCell::new(s.into(), Path::new("/")))]
    }

    fn mouse(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
        MouseEvent {
            kind,
            column,
            row,
            modifiers: crossterm::event::KeyModifiers::NONE,
        }
    }

    #[test]
    fn conversation_hover_and_release_share_the_logical_line_across_wraps() {
        crate::conversation::with_enabled(|| {
            let paragraph = "A **long** paragraph with several words and 界";
            let cells = reply(&format!("{paragraph}  \nNext line\n\nLast paragraph"));
            let mut view = TranscriptView::default();
            let mut buf = render(&mut view, &cells, 22, 12);
            let before = text(&buf);
            let next = before
                .lines()
                .position(|line| line.contains("Next"))
                .unwrap() as u16;
            assert!(next >= 2, "{before}");
            let point = (5, 1).into();
            let block = view.hovered_reply(Some(point), &cells).unwrap();
            assert!(view.hovered_reply(Some((4, 0).into()), &cells) == Some(block));
            crate::terminal_palette::with_test_palette(None, || {
                view.paint_reply_copy(Some(point), &cells, &mut buf);
            });
            assert_eq!(text(&buf), before);
            assert_eq!(buf[(4, 0)].bg, buf[(4, 1)].bg);
            assert_ne!(buf[(4, 0)].bg, buf[(4, next)].bg);
            assert!(matches!(
                view.handle_reply_mouse(mouse(Down(Left), 5, 1), &cells),
                Some(ViewAction::Changed)
            ));
            render(&mut view, &cells, 22, 12);
            let Some(ViewAction::CopyBlock(text)) =
                view.handle_reply_mouse(mouse(Up(Left), 5, 1), &cells)
            else {
                panic!("expected a block copy");
            };
            assert_eq!(text, paragraph);
            assert!(view.is_following() && !view.has_active_interaction());
        });
    }

    #[test]
    fn conversation_click_copies_complete_code_including_unseen_lines() {
        crate::conversation::with_enabled(|| {
            let cells =
                reply("Before\n\n```rust\nlet a = 1;\nlet b = 2;\nlet c = 3;\n```\n\nAfter");
            let mut view = TranscriptView::default();
            view.jump_to_beginning(&cells);
            let buf = render(&mut view, &cells, 42, 4);
            let visible = text(&buf);
            let row = visible
                .lines()
                .position(|s| s.contains("let a"))
                .expect(&visible) as u16;
            view.handle_reply_mouse(mouse(Down(Left), 4, row), &cells);
            let Some(ViewAction::CopyBlock(text)) =
                view.handle_reply_mouse(mouse(Up(Left), 4, row), &cells)
            else {
                panic!("expected a code block");
            };
            assert!(
                text.contains("let a = 1;\nlet b = 2;\nlet c = 3;"),
                "{text}"
            );
            assert!(!text.contains("After") && !text.contains("Before"));
            assert!(!view.is_following());
        });
    }

    #[test]
    fn conversation_drag_includes_either_cell_of_a_wide_endpoint() {
        crate::conversation::with_enabled(|| {
            for (message, width) in [("AB中文", 32), ("AB仮名한글👩‍💻", 10)] {
                let cells = reply(message);
                let mut view = TranscriptView::default();
                let buf = render(&mut view, &cells, width, 8);
                let start = buf
                    .area
                    .positions()
                    .find(|&p| buf[p].symbol() == "A")
                    .unwrap();
                let end = buf
                    .area
                    .positions()
                    .find(|&p| matches!(buf[p].symbol(), "文" | "👩‍💻"))
                    .unwrap();
                if width == 10 {
                    assert!(end.y > start.y);
                }
                for x in [end.x, end.x + 1] {
                    for (from, to) in [(start, (x, end.y).into()), ((x, end.y).into(), start)] {
                        view.handle_reply_mouse(mouse(Down(Left), from.x, from.y), &cells);
                        view.handle_reply_mouse(mouse(Drag(Left), to.x, to.y), &cells);
                        view.handle_reply_mouse(mouse(Up(Left), to.x, to.y), &cells);
                        assert_eq!(view.selected_text(&cells).as_deref(), Some(message));
                        view.end_selection(&cells);
                    }
                }
            }
        });
    }

    #[test]
    fn conversation_link_and_drag_take_priority_over_click_copy() {
        crate::conversation::with_enabled(|| {
            let cells = reply("[docs](https://example.com) and more text");
            let mut view = TranscriptView::default();
            render(&mut view, &cells, 48, 6);
            assert!(view.hovered_reply(Some((3, 0).into()), &cells).is_none());
            view.handle_reply_mouse(mouse(Down(Left), 3, 0), &cells);
            assert!(matches!(
                view.handle_reply_mouse(mouse(Up(Left), 3, 0), &cells),
                Some(ViewAction::OpenLink(_))
            ));
            view.handle_reply_mouse(mouse(Down(Left), 9, 0), &cells);
            view.handle_reply_mouse(mouse(Drag(Left), 15, 0), &cells);
            assert!(!matches!(
                view.handle_reply_mouse(mouse(Up(Left), 15, 0), &cells),
                Some(ViewAction::CopyBlock(_))
            ));
            assert!(view.has_selection_range());
            assert!(view.hovered_reply(Some((9, 0).into()), &cells).is_none());
        });
    }
}
