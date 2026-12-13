use super::enabled;
use crate::app_event::AppEvent;
use crate::bottom_pane::SelectionItem;
use crate::bottom_pane::SelectionViewParams;
use crate::color::blend;
use crate::color::is_light;
use crate::render::highlight;
use crate::render::renderable::Renderable;
use crate::terminal_palette::DefaultColors;
use crate::terminal_palette::StdoutColorLevel;
use crate::terminal_palette::best_color;
use crate::terminal_palette::effective_stdout_color_level;
use crossterm::event::KeyCode;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Widget;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU16;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::Relaxed;
use syntect::highlighting::Color as SyntaxColor;
use syntect::highlighting::StyleModifier;
use syntect::highlighting::Theme as SyntaxTheme;
use syntect::highlighting::ThemeItem;
use syntect::highlighting::ThemeSettings;

pub(crate) const THEME_PICKER: &str = "conversation-theme";
const FILE: &str = "conversations-accent";
type Rgb = (u8, u8, u8);

struct Theme {
    name: &'static str,
    kanji: &'static str,
    legacy: Option<&'static str>,
    keyword: Rgb,
    paper: Rgb,
    ink: Rgb,
    accent: Rgb,
    progress: Rgb,
    secondary: Rgb,
    add: Rgb,
    remove: Rgb,
}

const fn rgb(value: u32) -> Rgb {
    let [_, r, g, b] = value.to_be_bytes();
    (r, g, b)
}

const THEMES: &[Theme] = &[
    Theme {
        name: "Shinonome",
        kanji: "東雲",
        legacy: Some("Vermilion"),
        paper: rgb(0x231e24),
        ink: rgb(0xf6ece6),
        accent: rgb(0xf49075),
        progress: rgb(0xff916c),
        secondary: rgb(0xf1bd79),
        add: rgb(0x87d2b3),
        remove: rgb(0xff8590),
        keyword: rgb(0xc1a9ee),
    },
    Theme {
        name: "Sora",
        kanji: "空",
        legacy: None,
        paper: rgb(0xf9f9f8),
        ink: rgb(0x303d4b),
        accent: rgb(0x89c9ed),
        progress: rgb(0x006db8),
        secondary: rgb(0x39688a),
        add: rgb(0x257060),
        remove: rgb(0xa73d52),
        keyword: rgb(0x5c5990),
    },
    Theme {
        name: "Ruri",
        kanji: "瑠璃",
        legacy: Some("Cobalt"),
        paper: rgb(0xeef1f8),
        ink: rgb(0x182746),
        accent: rgb(0x2452a2),
        progress: rgb(0x174cc4),
        secondary: rgb(0x774729),
        add: rgb(0x176752),
        remove: rgb(0x9c3249),
        keyword: rgb(0x804379),
    },
    Theme {
        name: "Yamabuki",
        kanji: "山吹",
        legacy: Some("Saffron"),
        paper: rgb(0x25231d),
        ink: rgb(0xf4eddc),
        accent: rgb(0xf9c145),
        progress: rgb(0xffca4e),
        secondary: rgb(0xa9cddb),
        add: rgb(0xb2d294),
        remove: rgb(0xf19076),
        keyword: rgb(0xf0a3ab),
    },
    Theme {
        name: "Hisui",
        kanji: "翡翠",
        legacy: Some("Jade"),
        paper: rgb(0x132726),
        ink: rgb(0xe0eee6),
        accent: rgb(0x68d6ad),
        progress: rgb(0x56e8ae),
        secondary: rgb(0xeac68c),
        add: rgb(0x99dc99),
        remove: rgb(0xfa9587),
        keyword: rgb(0xa5bff8),
    },
    Theme {
        name: "Fuji",
        kanji: "藤",
        legacy: Some("Iris"),
        paper: rgb(0xf3eff8),
        ink: rgb(0x332c43),
        accent: rgb(0x7052a2),
        progress: rgb(0x672bc3),
        secondary: rgb(0x814973),
        add: rgb(0x176452),
        remove: rgb(0xa53349),
        keyword: rgb(0x315f87),
    },
    Theme {
        name: "Sakura",
        kanji: "桜",
        legacy: Some("Rose"),
        paper: rgb(0xfff7fa),
        ink: rgb(0x47374e),
        accent: rgb(0xe397b9),
        progress: rgb(0xc03778),
        secondary: rgb(0x80507f),
        add: rgb(0x296961),
        remove: rgb(0xae355b),
        keyword: rgb(0x5d559d),
    },
];

impl Theme {
    fn syntax(&self) -> SyntaxTheme {
        let color = |(r, g, b)| SyntaxColor { r, g, b, a: 255 };
        let scopes = [
            (
                "comment, punctuation.definition.comment",
                blend(self.ink, self.paper, 0.68),
            ),
            ("keyword, storage, entity.name.tag", self.keyword),
            (
                "keyword.operator, punctuation",
                blend(self.ink, self.paper, 0.83),
            ),
            (
                "constant, variable.language, constant.character.escape",
                self.secondary,
            ),
            (
                "entity.name.function, support.function, variable.function",
                if is_light(self.accent) && is_light(self.paper) {
                    self.secondary
                } else {
                    self.accent
                },
            ),
            (
                "entity.name.type, support.type, support.class, entity.other.attribute-name",
                self.secondary,
            ),
            ("string, markup.inserted", self.add),
            ("invalid, markup.deleted", self.remove),
        ]
        .into_iter()
        .map(|(selector, fg)| ThemeItem {
            scope: selector.parse().expect("valid Convex syntax scope"),
            style: StyleModifier {
                foreground: Some(color(fg)),
                ..Default::default()
            },
        })
        .collect();
        SyntaxTheme {
            name: Some(self.name.into()),
            settings: ThemeSettings {
                foreground: Some(color(self.ink)),
                background: Some(color(self.paper)),
                ..Default::default()
            },
            scopes,
            ..Default::default()
        }
    }
}

static WIDTH: AtomicU16 = AtomicU16::new(0);
const MIN_WIDTH: u16 = 48;
const FULL: u16 = u16::MAX;

pub(super) fn preferred_width() -> Option<u16> {
    match WIDTH.load(Relaxed) {
        0 => None,
        width => Some(width),
    }
}

fn saved_width(saved: &str) -> u16 {
    saved
        .lines()
        .find_map(|line| line.strip_prefix("width="))
        .and_then(|value| match value {
            "full" => Some(FULL),
            n => n.parse::<u16>().ok().filter(|width| *width >= MIN_WIDTH),
        })
        .unwrap_or_default()
}

pub(crate) fn adjust_width(key: KeyCode, pane: Rect, max_width: Option<u16>) -> bool {
    let current = super::reading_area(pane, max_width).width;
    let width = match key {
        KeyCode::Left if current <= MIN_WIDTH => return true,
        KeyCode::Left => (current - 8).max(MIN_WIDTH),
        KeyCode::Right if current.saturating_add(8) >= pane.width => FULL,
        KeyCode::Right => current + 8,
        KeyCode::Char('0') => 0,
        _ => return false,
    };
    WIDTH.store(width, Relaxed);
    true
}

struct AppearanceHeader;

impl Renderable for AppearanceHeader {
    fn render(&self, area: Rect, buf: &mut Buffer) {
        let width = match preferred_width() {
            None => "auto".to_owned(),
            Some(FULL) => "full".to_owned(),
            Some(width) => format!("{width} cols"),
        };
        Line::from("Convex settings  /  Appearance".bold()).render(area, buf);
        if area.height > 1 {
            let mut line = Line::from(vec!["← → width  ".dim(), width.bold()]);
            if preferred_width().is_some() && area.width >= 28 {
                line.push_span("    0 auto".dim());
            }
            if area.width >= 42 {
                line.push_span("    ↑ ↓ theme".dim());
            }
            line.render(
                Rect {
                    y: area.y + 1,
                    height: 1,
                    ..area
                },
                buf,
            );
        }
    }

    fn desired_height(&self, _width: u16) -> u16 {
        2
    }
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static NATIVE_SYNTAX: AtomicBool = AtomicBool::new(false);

fn current() -> &'static Theme {
    &THEMES[CURRENT.load(Relaxed)]
}

fn index(saved: &str) -> Option<usize> {
    let name = saved.lines().next()?.trim();
    THEMES.iter().position(|t| {
        t.name.eq_ignore_ascii_case(name)
            || t.legacy.is_some_and(|old| old.eq_ignore_ascii_case(name))
    })
}

pub(super) fn load(home: &Path) {
    let saved = std::fs::read_to_string(home.join(FILE)).unwrap_or_default();
    WIDTH.store(saved_width(&saved), Relaxed);
    let choice = index(&saved);
    CURRENT.store(
        choice.unwrap_or_else(|| {
            let light = crate::terminal_palette::default_bg().is_some_and(is_light);
            THEMES
                .iter()
                .position(|theme| is_light(theme.paper) == light)
                .unwrap_or_default()
        }),
        Relaxed,
    );
    NATIVE_SYNTAX.store(saved.lines().nth(1) == Some("native"), Relaxed);
}

fn save(home: &Path, theme: &Theme, native: bool) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(home)?;
    writeln!(file, "{}", theme.name)?;
    if native {
        writeln!(file, "native")?;
    }
    if let Some(width) = preferred_width() {
        if width == FULL {
            writeln!(file, "width=full")?;
        } else {
            writeln!(file, "width={width}")?;
        }
    }
    file.persist(home.join(FILE))?;
    Ok(())
}

pub(crate) fn use_native_syntax(home: &Path) -> std::io::Result<()> {
    if enabled() && !NATIVE_SYNTAX.load(Relaxed) {
        save(home, current(), true)?;
        NATIVE_SYNTAX.store(true, Relaxed);
    }
    Ok(())
}

pub(crate) fn apply_syntax() -> bool {
    if !enabled() || NATIVE_SYNTAX.load(Relaxed) {
        return false;
    }
    highlight::set_syntax_theme(current().syntax());
    true
}

pub(crate) fn surface_base() -> Rgb {
    current().keyword
}

pub(crate) fn accent_rgb() -> Rgb {
    current().accent
}

pub(crate) fn tint(amount: f32) -> Color {
    let theme = current();
    best_color(blend(theme.accent, theme.paper, amount))
}

pub(crate) fn usage_colors() -> [Color; 3] {
    let theme = current();
    [1.0, 0.66, 0.20].map(|amount| best_color(blend(theme.progress, theme.paper, amount)))
}

pub(crate) fn code_background() -> Color {
    let theme = current();
    best_color(blend(theme.ink, theme.paper, 0.055))
}

pub(crate) fn inline_code() -> Color {
    best_color(current().secondary)
}

pub(crate) fn muted() -> Color {
    let theme = current();
    best_color(blend(theme.ink, theme.paper, 0.65))
}

pub(crate) fn colors() -> Option<DefaultColors> {
    if !enabled()
        || !matches!(
            effective_stdout_color_level(),
            StdoutColorLevel::TrueColor | StdoutColorLevel::Ansi256
        )
    {
        return None;
    }
    let theme = current();
    Some(DefaultColors {
        bg: theme.paper,
        fg: Some(theme.ink),
    })
}

pub(crate) fn diff_colors() -> highlight::DiffScopeBackgrounds {
    let theme = current();
    let tint = |color| {
        Some(highlight::DiffScopeBackground::Rgb(blend(
            color,
            theme.paper,
            0.15,
        )))
    };
    highlight::DiffScopeBackgrounds {
        inserted: tint(theme.add),
        deleted: tint(theme.remove),
    }
}

pub(crate) fn finish_frame(buf: &mut Buffer) {
    if colors().is_none() {
        return;
    }
    let theme = current();
    let primary = super::accent();
    let [paper, ink, secondary, add, remove] = [
        theme.paper,
        theme.ink,
        theme.secondary,
        theme.add,
        theme.remove,
    ]
    .map(best_color);
    let muted = muted();
    for cell in &mut buf.content {
        if cell.bg == Color::Reset {
            cell.bg = paper;
        }
        if cell.fg == Color::Reset && cell.modifier.contains(Modifier::DIM) {
            cell.modifier.remove(Modifier::DIM);
            cell.fg = muted;
        }
        cell.fg = match cell.fg {
            Color::Reset => ink,
            Color::DarkGray | Color::Gray => muted,
            Color::Red | Color::LightRed => remove,
            Color::Green | Color::LightGreen => add,
            Color::Yellow | Color::LightYellow => secondary,
            Color::Blue
            | Color::LightBlue
            | Color::Cyan
            | Color::LightCyan
            | Color::Magenta
            | Color::LightMagenta => primary,
            other => other,
        };
    }
}

fn preview(index: usize) {
    CURRENT.store(index, Relaxed);
    highlight::set_syntax_theme(THEMES[index].syntax());
}

pub(crate) fn palette(home: &Path) -> SelectionViewParams {
    let original = CURRENT.load(Relaxed);
    let original_width = WIDTH.load(Relaxed);
    let syntax = highlight::current_syntax_theme();
    let items = THEMES
        .iter()
        .enumerate()
        .map(|(i, theme)| {
            let home = home.to_owned();
            let native_syntax =
                (i == original && NATIVE_SYNTAX.load(Relaxed)).then(|| syntax.clone());
            let mode = if is_light(theme.paper) {
                "Light"
            } else {
                "Dark"
            };
            SelectionItem {
                name: theme.name.into(),
                description: Some(format!("{}   {mode}", theme.kanji)),
                name_prefix_spans: vec![
                    "██".fg(best_color(theme.paper)),
                    "██ ".fg(best_color(theme.accent)),
                ],
                is_current: i == original,
                dismiss_on_select: true,
                actions: vec![Box::new(move |tx| {
                    let keep_native =
                        native_syntax.is_some() && WIDTH.load(Relaxed) != original_width;
                    if keep_native && let Some(syntax) = &native_syntax {
                        CURRENT.store(i, Relaxed);
                        highlight::set_syntax_theme(syntax.clone());
                    } else {
                        preview(i);
                    }
                    NATIVE_SYNTAX.store(keep_native, Relaxed);
                    tx.send(AppEvent::SyntaxThemePreviewed);
                    if let Err(err) = save(&home, theme, keep_native) {
                        tx.send(AppEvent::InsertHistoryCell(Box::new(
                            crate::history_cell::new_error_event(format!(
                                "Could not save appearance: {err}"
                            )),
                        )));
                    }
                })],
                ..Default::default()
            }
        })
        .collect();
    SelectionViewParams {
        header: Box::new(AppearanceHeader),
        view_id: Some(THEME_PICKER),
        allow_input_when_disconnected: true,
        side_content_min_width: 82,
        initial_selected_idx: Some(original),
        items,
        on_selection_changed: Some(Box::new(|idx, tx| {
            preview(idx);
            tx.send(AppEvent::SyntaxThemePreviewed);
        })),
        on_cancel: Some(Box::new(move |tx| {
            WIDTH.store(original_width, Relaxed);
            CURRENT.store(original, Relaxed);
            highlight::set_syntax_theme(syntax.clone());
            tx.send(AppEvent::SyntaxThemePreviewed);
        })),
        ..crate::theme_picker::preview_params()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conversation_width_accepts_existing_appearance_files() {
        assert_eq!(saved_width("Sora\nnative\n"), 0);
        assert_eq!(saved_width("Sora\nnative\nwidth=96\n"), 96);
        assert_eq!(saved_width("Ruri\nwidth=full\n"), FULL);
        assert_eq!(saved_width("Sora\nwidth=8\n"), 0);
    }

    #[test]
    fn conversation_themes_resolve_and_reopen_with_their_syntax_preference() {
        let home = tempfile::tempdir().unwrap();
        for (i, theme) in THEMES.iter().enumerate() {
            let syntax = theme.syntax();
            let highlighter = syntect::highlighting::Highlighter::new(&syntax);
            let keyword = highlighter.style_for_stack(&["keyword.control".parse().unwrap()]);
            assert_eq!(
                (
                    keyword.foreground.r,
                    keyword.foreground.g,
                    keyword.foreground.b
                ),
                theme.keyword
            );
            if let Some(old) = theme.legacy {
                assert_eq!(index(old), Some(i));
            }
            for native in [true, false] {
                save(home.path(), theme, native).unwrap();
                let saved = std::fs::read_to_string(home.path().join(FILE)).unwrap();
                assert_eq!(index(&saved), Some(i));
                assert_eq!(saved.lines().nth(1) == Some("native"), native);
            }
        }
        assert_eq!(index("unknown"), None);
    }
}

#[test]
fn conversation_theme_paints_blank_cells_and_preserves_explicit_diff_fills() {
    use ratatui::layout::Rect;
    crate::conversation::with_enabled(|| {
        crate::terminal_palette::with_test_palette(None, || {
            let mut buf = Buffer::empty(Rect::new(0, 0, 3, 1));
            let explicit = crate::terminal_palette::rgb_color((20, 30, 40));
            buf[(1, 0)]
                .set_char('A')
                .set_bg(explicit)
                .set_fg(Color::Green);
            buf[(2, 0)].set_char('B').modifier.insert(Modifier::DIM);
            finish_frame(&mut buf);
            assert_eq!(buf[(0, 0)].bg, best_color(current().paper));
            assert_eq!(buf[(1, 0)].bg, explicit);
            assert_eq!(buf[(1, 0)].fg, best_color(current().add));
            assert_eq!(buf[(2, 0)].fg, muted());
            assert!(!buf[(2, 0)].modifier.contains(Modifier::DIM));
        });
    });
}
