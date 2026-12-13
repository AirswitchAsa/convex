//! Warning notice layout, shortcut remapping, and input-priority coverage.

use super::*;
use pretty_assertions::assert_eq;
use tokio::sync::mpsc::unbounded_channel;

fn composer() -> ChatComposer {
    let (tx, _) = unbounded_channel();
    let mut composer = ChatComposer::new(
        /*has_input_focus*/ true,
        AppEventSender::new(tx),
        /*enhanced_keys_supported*/ false,
        "Ask Codex".into(),
        /*disable_paste_burst*/ true,
    );
    // Keep layout fixtures independent of platform-specific default shortcuts.
    composer.footer.show_warnings_key = Some(crate::key_hint::plain(KeyCode::F(2)).into());
    composer.set_status_line_enabled(/*enabled*/ true);
    composer.set_status_line(Some(Line::from("MODEL · ~/project").into()));
    composer
}

fn render_options(count: usize) -> ComposerRenderOptions<'static> {
    ComposerRenderOptions {
        separate_status_line: true,
        warning_count: count,
        session_info: crate::conversation::enabled().then_some(crate::conversation::SessionInfo {
            model: "GPT-6.1 Terra",
            effort: Some("low"),
            context_tokens: Some((120_000, 1_000_000)),
            usage: crate::conversation::Usage {
                five_hour: Some(crate::conversation::UsageWindow {
                    used: 21,
                    reset: None,
                }),
                week: Some(crate::conversation::UsageWindow {
                    used: 34,
                    reset: chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
                        .and_then(|date| date.and_hms_opt(18, 30, 0))
                        .and_then(|dt| dt.and_local_timezone(chrono::Local).single()),
                }),
                resets: Some(2),
                next_expiry: chrono::NaiveDate::from_ymd_opt(2026, 12, 20)
                    .and_then(|date| date.and_hms_opt(14, 27, 0))
                    .and_then(|dt| dt.and_local_timezone(chrono::Local).single()),
            },
        }),
        textarea_right_reserve: if crate::conversation::enabled() { 3 } else { 0 },
        command_popup_placement: CommandPopupPlacement::Overlay,
        ..Default::default()
    }
}

fn render(composer: &ChatComposer, width: u16, count: usize) -> Buffer {
    render_with_options(composer, width, render_options(count))
}

fn render_with_options(
    composer: &ChatComposer,
    width: u16,
    options: ComposerRenderOptions<'_>,
) -> Buffer {
    let options = composer.resolve_render_options(options);
    let area = Rect::new(
        /*x*/ 0,
        /*y*/ 0,
        width,
        composer.desired_height_with_options(width, options),
    );
    let mut buffer = Buffer::empty(area);
    composer.render_with_options(area, &mut buffer, /*mask_char*/ None, options);
    buffer
}

fn text(buffer: &Buffer) -> String {
    buffer
        .content
        .chunks(usize::from(buffer.area.width))
        .map(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn conversation_stats_omit_unavailable_limits_and_credits() {
    crate::conversation::with_enabled(|| {
        let composer = composer();
        let mut options = render_options(0);
        let info = options.session_info.as_mut().unwrap();
        info.usage.five_hour = None;
        info.usage.resets = Some(1);
        let weekly = text(&render_with_options(&composer, 120, options));
        assert!(weekly.contains("week ⣿⣿") && weekly.contains("Dec21"));
        assert!(weekly.contains("reset expires Dec20") && !weekly.contains("(+"));
        assert!(!weekly.contains("5h") && !weekly.contains('%'));
        options.session_info.as_mut().unwrap().usage.next_expiry = None;
        assert!(!text(&render_with_options(&composer, 120, options)).contains("reset"));
        let info = options.session_info.as_mut().unwrap();
        info.usage = Default::default();
        info.context_tokens = None;
        let pending = text(&render_with_options(&composer, 120, options));
        assert!(pending.contains("context —"));
        assert!(!pending.contains("usage") && !pending.contains("reset"));
    });
}

#[test]
fn conversation_grid_colors_progress_without_a_background() {
    crate::conversation::with_enabled(|| {
        crate::terminal_palette::with_test_palette(None, || {
            let composer = composer();
            let buf = render(&composer, 120, 0);
            let screen = text(&buf);
            let row = screen
                .lines()
                .find(|line| line.contains("context "))
                .unwrap();
            assert!(
                row.contains("5h ⣿⣿⣿⣿⣿  week ⣿⣿⣿⣿⣿⣿⣿ Dec21  reset expires Dec20 (+1)"),
                "{row}"
            );
            let column = |label: &str| row[..row.find(label).unwrap()].chars().count() as u16;
            let cell = |label: &str| &buf[(column(label), 3)];
            assert_eq!(cell("context").fg, cell("usage").fg);
            assert_eq!(cell("context").fg, cell("reset expires").fg);
            let week = column("week ") + 5;
            let [filled, partial, empty] = [0, 2, 3].map(|i| buf[(week + i, 3)].fg);
            assert_ne!(filled, partial);
            assert_ne!(partial, empty);
            assert_ne!(filled, empty);
            assert_eq!(cell("⣿").bg, cell("context").bg);
            assert_eq!(cell("GPT-6.1-Terra").bg, cell("context").bg);
        })
    });
}

#[test]
fn conversation_composer_keeps_warnings_without_idle_hints() {
    crate::conversation::with_enabled(|| {
        let mut composer = composer();
        composer.set_status_line_enabled(false);
        let idle = render(&composer, 80, 0);
        assert_eq!(idle.area.height, 5);
        let painted = text(&idle);
        let mut lines = painted.lines();
        assert!(lines.next().unwrap().contains('─'));
        assert_eq!(lines.next(), Some(">"));
        assert!(lines.next().unwrap().contains('─'));
        let row = lines.next().unwrap();
        assert!(row.starts_with("  context 120k/1M  usage "));
        assert!(row.contains("5h ⣿") && row.contains("week ⣿⣿"));
        assert!(row.contains("Dec21") && !row.contains('%') && !row.contains("reset"));
        assert!(row.ends_with("GPT-6.1-Terra (low)"));
        assert!(composer.button_at((77, 3).into()).is_some());
        assert!(composer.button_at((77, 2).into()).is_none());
        assert!(composer.button_at((77, 0).into()).is_none());

        assert!(!text(&idle).contains("↑"));
        let narrow = text(&render(&composer, 32, 0));
        assert!(narrow.contains("12%") && narrow.contains("34%"));
        assert!(!narrow.contains("↻"));
        assert!(narrow.ends_with("GPT-6.1-Terra (low)\n"));
        assert!(composer.button_at((29, 3).into()).is_some());
        assert!(composer.button_at((77, 3).into()).is_none());
        let mut options = render_options(0);
        options.session_info.as_mut().unwrap().context_tokens = Some((71_858, 475_000));
        let compact = text(&render_with_options(&composer, 28, options));
        assert!(compact.contains("c 15%") && compact.contains("GPT-6.1-Terra (low)"));
        let minimal = text(&render(&composer, 15, 0));
        assert!(minimal.ends_with("GPT-6.1-Terra\n"));
        let warning = render(&composer, 80, 2);
        assert_eq!(warning.area, idle.area);
        assert!(
            text(&warning)
                .lines()
                .last()
                .unwrap()
                .contains("2 warnings")
        );
        assert!(!text(&warning).contains("shortcuts"));
        composer.show_footer_flash("Copied".into(), std::time::Duration::from_secs(5));
        let flash = render(&composer, 80, 0);
        assert_eq!(flash.area, idle.area);
        assert_eq!(text(&flash), format!("{painted}  Copied"));
        assert!(composer.button_at((77, 3).into()).is_some());
        assert!(composer.button_at((77, 4).into()).is_none());
    });
}

#[test]
fn conversation_inactive_prompt_keeps_the_paper_and_disables_clicks() {
    crate::conversation::with_enabled(|| {
        let mut composer = composer();
        composer.set_text_content("remember this".into(), vec![], vec![]);
        let active = render(&composer, 80, 0);
        let mut inactive = Buffer::empty(active.area);
        let options = composer.resolve_render_options(ComposerRenderOptions {
            unfocused: true,
            ..render_options(0)
        });
        composer.render_with_options(active.area, &mut inactive, None, options);
        assert!(text(&inactive).contains("remember this"));
        assert!(composer.button_at((77, 3).into()).is_none());
        for y in 0..3 {
            for x in 0..80 {
                assert_eq!(inactive[(x, y)].bg, active[(x, y)].bg);
            }
        }
    });
}

#[test]
fn conversation_hint_row_yields_to_the_draft_and_expands_for_find() {
    crate::conversation::with_enabled(|| {
        let mut composer = composer();
        composer.set_status_line_enabled(false);
        composer.set_text_content("draft".into(), vec![], vec![]);
        for height in [3, 4] {
            let options = composer.resolve_render_options(ComposerRenderOptions {
                max_height: Some(height),
                ..render_options(0)
            });
            assert_eq!(composer.desired_height_with_options(80, options), height);
            let area = Rect::new(0, 0, 80, height);
            let layout = composer.layout_with_options(area, options);
            assert_eq!(layout.textarea.height, 1);
            assert_eq!(layout.footer.height, 0);
            assert_eq!(layout.session.is_some(), height == 4);
        }
        let find = TranscriptFooter {
            text: "Find: draft\n1 of 2".into(),
            cursor_column: Some(11),
            is_interactive: true,
        };
        let options = composer.resolve_render_options(ComposerRenderOptions {
            footer: Some(&find),
            ..render_options(0)
        });
        let height = composer.desired_height_with_options(80, options);
        assert_eq!(height, 6);
        let area = Rect::new(0, 0, 80, height);
        let mut buffer = Buffer::empty(area);
        composer.render_with_options(area, &mut buffer, None, options);
        assert!(text(&buffer).ends_with("Find: draft\n  1 of 2"));
        assert_eq!(
            composer.cursor_pos_with_options(area, options),
            Some((13, 4))
        );
    });
}

#[test]
fn conversation_send_requires_an_unchanged_draft_and_matching_release() {
    use crossterm::event::MouseButton;
    use crossterm::event::MouseEvent;
    use crossterm::event::MouseEventKind;

    crate::conversation::with_enabled(|| {
        let mut composer = composer();
        composer.set_status_line_enabled(false);
        composer.set_text_content("first\ndraft".into(), vec![], vec![]);
        let screen = render(&composer, 80, 0);
        assert!(text(&screen).contains("\n> first\n  draft"));
        let (col, row) = (0..screen.area.height)
            .flat_map(|y| (0..80).map(move |x| (x, y)))
            .find(|&at| screen[at].symbol() == "↑")
            .expect("visible Send");
        assert_eq!(row + 4, screen.area.height);
        assert_eq!(screen[(col, row + 1)].symbol(), "─");
        assert_eq!(screen[(col, row)].bg, Color::Reset);
        let down = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        };
        let up = MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            ..down
        };
        assert!(composer.click_send(up).is_none());
        assert!(matches!(composer.click_send(down), Some(InputResult::None)));
        composer.set_text_content("edited draft".into(), vec![], vec![]);
        assert!(composer.click_send(up).is_none());
        assert!(matches!(composer.click_send(down), Some(InputResult::None)));
        assert!(
            matches!(composer.click_send(up), Some(InputResult::Submitted { text, .. }) if text == "edited draft")
        );
        assert!(composer.click_send(up).is_none());
    });
}

#[test]
fn warning_notice_styles() {
    let mut composer = composer();
    composer.set_text_content("keep this draft".into(), Vec::new(), Vec::new());
    let styled = crate::terminal_palette::with_test_default_colors(
        crate::terminal_probe::DefaultColors {
            fg: (222, 222, 222),
            bg: (16, 16, 16),
        },
        || render(&composer, /*width*/ 80, /*count*/ 3),
    );
    insta::assert_debug_snapshot!("warning_notice_styles", styled);
}

#[test]
fn light_warning_notice_clears_inherited_dimming() {
    crate::terminal_palette::with_test_default_colors(
        crate::terminal_probe::DefaultColors {
            fg: (30, 30, 30),
            bg: (255, 255, 255),
        },
        || {
            let composer = composer();
            let area = Rect::new(
                /*x*/ 0, /*y*/ 0, /*width*/ 20, /*height*/ 1,
            );
            let mut buffer = Buffer::empty(area);
            buffer.set_style(area, Style::default().dim());
            composer
                .warning_notice(/*count*/ 3, area.width)
                .render(area, &mut buffer);
            for cell in &buffer.content {
                if !cell.symbol().trim().is_empty() {
                    assert!(!cell.modifier.contains(Modifier::DIM));
                }
            }
            assert_eq!(buffer[(2, 0)].symbol(), "3");
            assert_eq!(
                buffer[(2, 0)].fg,
                crate::style::warning_notice_style().fg.unwrap()
            );
        },
    );
}

#[test]
fn warning_notice_respects_shortcuts_and_interactive_hints() {
    let mut composer = composer();
    composer.footer.show_warnings_key = Some(crate::key_hint::plain(KeyCode::F(12)).into());
    assert!(text(&render(&composer, /*width*/ 64, /*count*/ 2)).contains("f12 to view"));
    composer.footer.show_warnings_key = None;
    assert!(
        text(&render(&composer, /*width*/ 64, /*count*/ 2))
            .contains("⚠ 2 warnings · /warnings to view")
    );
    let interactive = TranscriptFooter {
        text: Line::from("Find: needle").into(),
        cursor_column: Some(6),
        is_interactive: true,
    };
    let options = composer.resolve_render_options(ComposerRenderOptions {
        warning_count: 2,
        footer: Some(&interactive),
        ..Default::default()
    });
    assert!(!composer.show_warning_notice(options));
    let passive = ComposerRenderOptions {
        warning_count: 2,
        ..Default::default()
    };
    composer.begin_history_search();
    assert!(!composer.show_warning_notice(passive));
    composer.history_search = None;
    composer.set_footer_hint_override(Some(vec![("Ctrl+X".into(), "pending chord".into())]));
    assert!(!composer.show_warning_notice(passive));
    composer.set_footer_hint_override(/*items*/ None);
    assert!(composer.show_warning_notice(passive));
    composer.set_text_content("/".into(), Vec::new(), Vec::new());
    composer.sync_popups();
    assert!(!composer.show_warning_notice(passive));
}

#[test]
fn warnings_yield_to_queue_controls_and_complete_navigation_hints() {
    let mut composer = composer();
    composer.set_text_content("queued draft".into(), Vec::new(), Vec::new());
    composer.set_task_running(/*running*/ true);
    assert_eq!(
        render(&composer, /*width*/ 32, /*count*/ 4),
        render(&composer, /*width*/ 32, /*count*/ 0),
    );
    composer.set_task_running(/*running*/ false);
    let footer = TranscriptFooter {
        text: "esc latest".into(),
        cursor_column: None,
        is_interactive: false,
    };
    let options = composer.resolve_render_options(ComposerRenderOptions {
        footer: Some(&footer),
        warning_count: 4,
        separate_status_line: true,
        ..Default::default()
    });
    for width in [12, 20] {
        let area = Rect::new(/*x*/ 0, /*y*/ 0, width, /*height*/ 1);
        let notice = composer.warning_notice_layout(area, options);
        assert_eq!(notice.is_some(), width > 12);
        if let Some((warning, _)) = notice {
            assert!(warning.x >= footer.text.width() as u16 + 2);
            assert_eq!(warning.right(), area.right() - 1);
        }
    }
}
