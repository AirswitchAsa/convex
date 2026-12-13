//! Presentation policy for this fork. Screen ownership is fixed at startup.

mod theme;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Style;
use ratatui::style::Stylize;
use ratatui::text::Span;
use std::path::Path;
#[cfg(not(test))]
use std::sync::atomic::Ordering;
pub(crate) use theme::*;

#[cfg(not(test))]
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn requested() -> bool {
    std::env::var_os("CODEX_CONVERSATIONS").is_none_or(|value| value != "0")
}

pub(crate) fn init(owned: bool, home: &Path) {
    if owned && requested() {
        theme::load(home);
    }
    let active = owned && requested();
    #[cfg(not(test))]
    ENABLED.store(active, Ordering::Relaxed);
    #[cfg(test)]
    ENABLED.set(active);
}

pub(crate) fn enabled() -> bool {
    #[cfg(not(test))]
    return ENABLED.load(Ordering::Relaxed);
    #[cfg(test)]
    ENABLED.get()
}

#[cfg(test)]
pub(crate) fn with_enabled<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ENABLED.set(self.0);
        }
    }
    let _guard = Restore(ENABLED.replace(true));
    f()
}

pub(crate) fn reading_area(area: Rect, max_width: Option<u16>) -> Rect {
    let width = preferred_width()
        .or(max_width)
        .unwrap_or_else(|| (36 + area.width / 2).min(136));
    centered(area, width)
}

pub(crate) fn controls_area(area: Rect) -> Rect {
    centered(area, preferred_width().unwrap_or(area.width))
}

fn centered(mut area: Rect, width: u16) -> Rect {
    let padding = area.width.saturating_sub(width);
    area.x += padding / 2;
    area.width -= padding;
    area
}

pub(crate) fn accent() -> Color {
    crate::style::accent_color()
}

pub(crate) fn button_style(active: bool) -> Style {
    let bg = crate::terminal_palette::default_bg();
    let surface = bg.unwrap_or((23, 24, 28));
    let tint = crate::color::blend(accent_rgb(), surface, if active { 0.32 } else { 0.14 });
    let fill = crate::terminal_palette::best_color(tint);
    if fill == Color::Reset {
        return Style::default().reversed();
    }
    let ink = if active {
        accent_rgb()
    } else if crate::color::is_light(surface) {
        (42, 38, 35)
    } else {
        (240, 236, 230)
    };
    let fg = crate::style::readable_color_on(crate::terminal_palette::rgb_color(ink), Some(fill));
    Style::default().bg(fill).fg(fg).bold()
}

pub(crate) fn hovered_button_style() -> Style {
    let fill = crate::terminal_palette::best_color(accent_rgb());
    if fill == Color::Reset {
        return Style::default().not_reversed().bold().underlined();
    }
    let ink = if crate::color::is_light(accent_rgb()) {
        (22, 20, 19)
    } else {
        (255, 255, 255)
    };
    Style::default()
        .bg(fill)
        .fg(crate::style::readable_color_on(
            crate::terminal_palette::rgb_color(ink),
            Some(fill),
        ))
        .bold()
        .not_dim()
}

#[derive(Clone, Copy)]
pub(crate) struct SessionInfo<'a> {
    pub model: &'a str,
    pub effort: Option<&'a str>,
    pub context: Option<i64>,
    pub context_tokens: Option<(i64, i64)>,
    pub usage: Usage,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Usage {
    pub five_hour: Option<UsageWindow>,
    pub week: Option<UsageWindow>,
    pub resets: Option<i64>,
    pub next_expiry: Option<chrono::DateTime<chrono::Local>>,
}

#[derive(Clone, Copy)]
pub(crate) struct UsageWindow {
    pub used: i64,
    pub reset: Option<chrono::DateTime<chrono::Local>>,
}

pub(crate) fn reply_marker() -> Span<'static> {
    if enabled() { "  ".into() } else { "• ".dim() }
}
