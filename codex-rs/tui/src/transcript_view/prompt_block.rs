use super::LogicalLine;
use super::TextLayout;
use super::logical_lines;
use crate::history_cell::HistoryCell;
use crate::terminal_hyperlinks::bidi;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

fn inner_width(width: u16) -> u16 {
    let margin = if width >= 60 { width / 4 } else { width / 12 };
    width.saturating_sub(margin + 1).max(1)
}

impl TextLayout {
    pub(in crate::transcript_view) fn prompt(
        cell: &dyn HistoryCell,
        width: u16,
        bidi_layout: bool,
    ) -> Self {
        let lines = cell.compact_hyperlink_lines(inner_width(width));
        Self::from_prompt_lines(
            logical_lines(&bidi::session_lines(lines, bidi_layout)),
            width,
        )
    }

    pub(super) fn from_prompt_lines(lines: Vec<LogicalLine>, width: u16) -> Self {
        let mut layout = Self::from_logical(lines, inner_width(width));
        let longest = layout
            .rows
            .iter()
            .map(|row| row.painted_line().width())
            .max()
            .unwrap_or_default();
        let body = (longest + 2).min(usize::from(inner_width(width))) as u16;
        let inset = width.saturating_sub(body + 1);
        for row in &mut layout.rows {
            row.first_column += usize::from(inset);
            row.content_width = row.content_width.min(body);
        }
        layout.prompt_inset = Some(inset);
        layout.width = width.max(1);
        layout
    }
}

pub(super) fn paint(area: Rect, buf: &mut Buffer, inset: u16) -> Rect {
    let edge = area.right() - 1;
    buf[(edge, area.y)]
        .set_symbol("▐")
        .set_fg(crate::conversation::accent());
    Rect::new(area.x + inset, area.y, edge - area.x - inset, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history_cell::AgentMarkdownCell;
    use crate::history_cell::new_user_prompt;
    use crate::transcript_view::TranscriptView;
    use crate::transcript_view::tests::render;
    use crate::transcript_view::tests::text;
    use ratatui::style::Modifier;
    use std::path::Path;
    use std::sync::Arc;

    #[test]
    fn conversation_prompt_keeps_selection_and_links_on_resize() {
        crate::conversation::with_enabled(|| {
            let prompt = new_user_prompt("Open https://example.com".into(), vec![], vec![], vec![]);
            let original = TextLayout::prompt(&prompt, 80, false);
            for width in [80, 38, 15, 1, 80] {
                let layout = original.rewrap(width);
                let area = Rect::new(4, 2, width, 15);
                let mut buffer = Buffer::empty(area);
                layout.render(area, &mut buffer, 0);
                assert_eq!(layout.text().trim(), "Open https://example.com");
                if width >= 38 {
                    let screen = text(&buffer);
                    let line = screen.lines().find(|line| line.contains("Open")).unwrap();
                    let x = line.find("Open").unwrap() as u16;
                    assert!(x > width / 4);
                    assert_eq!(
                        layout.position_at(1, x),
                        layout.text().find("Open").unwrap()
                    );
                    assert!(layout.raw_link_at(1, x + 5).is_some());
                    assert!(layout.raw_link_at(1, x - 1).is_none());
                    assert!(line.ends_with('▐'));
                }
            }
        });
    }

    #[test]
    fn right_aligned_prompt_highlights_only_the_selected_word() {
        crate::conversation::with_enabled(|| {
            let cells: Vec<Arc<dyn HistoryCell>> = vec![Arc::new(new_user_prompt(
                "Keep this word".into(),
                vec![],
                vec![],
                vec![],
            ))];
            let mut view = TranscriptView::default();
            let area = Rect::new(4, 2, 80, 8);
            let mut buf = Buffer::empty(area);
            view.render(area, &mut buf, &cells);
            let point = area.positions().find(|&p| buf[p].symbol() == "t").unwrap();
            view.begin_selection(&cells, point.x, point.y, 2);
            view.end_drag();
            view.render(area, &mut buf, &cells);
            assert_eq!(view.selected_text(&cells).as_deref(), Some("this"));
            let selected: String = area
                .positions()
                .filter(|&p| buf[p].modifier.contains(Modifier::REVERSED))
                .map(|p| buf[p].symbol())
                .collect();
            assert_eq!(selected, "this");
        });
    }

    #[test]
    fn conversation_turn_keeps_markdown_out_of_the_painted_text() {
        crate::conversation::with_enabled(|| {
            let answer = "## The circle\n\nKeep **one** shape.";
            let cells: Vec<Arc<dyn HistoryCell>> = vec![
                Arc::new(new_user_prompt(
                    "What stays?".into(),
                    vec![],
                    vec![],
                    vec![],
                )),
                Arc::new(AgentMarkdownCell::new(answer.into(), Path::new("/"))),
            ];
            let mut view = TranscriptView::default();
            let screen = text(&render(&mut view, &cells, 80, 16));
            assert!(
                screen.contains("What stays?") && screen.contains("▐"),
                "{screen}"
            );
            assert!(
                screen.contains("The circle") && screen.contains("Keep one shape."),
                "{screen}"
            );
            assert!(!screen.contains(['#', '*', '•', '›']), "{screen}");
            let reply = view.current_layout(&cells, 1).unwrap();
            let mut lines = vec![];
            reply.copy_lines(0..reply.text().len(), "", &[], &mut lines);
            let (copied, _) = crate::markdown_copy::selection(&lines, reply.text(), None);
            assert_eq!(copied.trim(), answer);
        });
    }
}
