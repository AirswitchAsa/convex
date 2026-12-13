use super::ComposerState;
use super::EmptyStateAnimation;
use crate::color::blend;
use crate::motion::MotionMode;
use crate::terminal_palette;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::Widget;
use std::f32::consts::PI;
use std::time::Duration;
use std::time::Instant;

impl EmptyStateAnimation {
    pub(crate) fn render_print(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        composer: Option<ComposerState>,
        motion: MotionMode,
        loading: bool,
    ) -> Option<Duration> {
        let height = area
            .height
            .saturating_sub(2)
            .min(18)
            .min(area.width.saturating_sub(2) / 3);
        if composer.is_none() || height < 4 {
            self.cancel_replay();
            return None;
        }
        let width = 3 * height;
        let stage = Rect::new(
            area.x + (area.width - width) / 2,
            area.y + (area.height - height) / 2,
            width,
            height,
        );
        let animated = motion == MotionMode::Animated;
        self.stage = animated.then_some(stage);
        let running = animated && !self.print_paused;
        if running {
            let now = Instant::now();
            if let Some(previous) = self.last_frame.replace(now) {
                let elapsed = now
                    .saturating_duration_since(previous)
                    .min(Duration::from_millis(200));
                self.spin_elapsed += if loading { elapsed } else { elapsed / 4 };
            }
        } else {
            self.pause_clock();
        }
        paint(stage, buf, self.spin_elapsed.as_secs_f32());
        running.then_some(if loading {
            super::FRAME_INTERVAL
        } else {
            Duration::from_millis(90)
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Tile {
    dots: u8,
    light: u8,
}

fn paint(stage: Rect, buf: &mut Buffer, seconds: f32) {
    let labels = stage.height >= 8;
    let height = stage.height - if labels { 2 } else { 0 };
    let width = usize::from(stage.width);
    let mut tiles = vec![Tile::default(); width * usize::from(height)];
    let mut plot = |x: f32, y: f32, light: u8| {
        let i = ((x + 1.) * 0.5 * (2 * width - 1) as f32).round() as usize;
        let j = ((1.24 - y) / 1.53 * f32::from(4 * height - 1)).round() as usize;
        if let Some(tile) = tiles.get_mut((j / 4) * width + i / 2) {
            tile.dots |= [[1, 8], [2, 16], [4, 32], [64, 128]][j % 4][i % 2];
            tile.light = tile.light.max(light);
        }
    };
    let steps = width * 6;
    if height >= 10 {
        for ring in [0.42, 0.68, 0.92] {
            for n in 0..steps {
                let t = 2. * PI * n as f32 / steps as f32;
                let x = ring * t.cos();
                let y = -0.15 + ring * t.sin() * 0.16;
                if y < x * x - 0.045 {
                    plot(x, y, 1);
                }
            }
        }
    }
    let (sin, cos) = (0.63 + seconds * 0.62).sin_cos();
    let dx = sin * std::f32::consts::FRAC_1_SQRT_2;
    let dy = cos * std::f32::consts::FRAC_1_SQRT_2;
    let grid = 2 * (height / 3).clamp(2, 6);
    for line in 0..=grid {
        let a = 2. * f32::from(line) / f32::from(grid) - 1.;
        for n in 0..=steps {
            let b = 2. * n as f32 / steps as f32 - 1.;
            for (x, y) in [(a, b), (b, a)] {
                let z = (x * x + y * y) * 0.5;
                let depth = dx * x + dy * y;
                // Project z = (x² + y²)/2 along a slanted view ray. Its other intersection
                // hides this point only when it lies closer and inside the square domain.
                let distance = 0.48 - 2. * depth / (dx * dx + dy * dy);
                if distance > 0.
                    && (x + dx * distance).abs() <= 1.
                    && (y + dy * distance).abs() <= 1.
                {
                    continue;
                }
                let phase = 2. * PI * (z - seconds / 2.2);
                let pulse = (0.5 + 0.5 * phase.cos()).powi(5);
                let tone = 5. + z * 10. + pulse * 8.;
                plot(dy * x - dx * y, z - 0.24 * depth, tone as u8);
            }
        }
    }
    let paper = terminal_palette::default_bg().unwrap_or((23, 24, 28));
    let ink = terminal_palette::default_fg().unwrap_or((238, 235, 229));
    let accent = crate::conversation::accent_rgb();
    let base = crate::conversation::surface_base();
    let palette: [Color; 24] = std::array::from_fn(|i| {
        let color = if i < 6 {
            blend(base, paper, 0.29 + 0.105 * i as f32)
        } else if i < 16 {
            blend(accent, base, (i - 6) as f32 / 10.)
        } else {
            blend(ink, accent, (i - 16) as f32 / 7.)
        };
        terminal_palette::best_color(color)
    });
    for (n, tile) in tiles.into_iter().enumerate() {
        if tile.dots == 0 {
            continue;
        }
        let fg = palette[usize::from(tile.light).min(palette.len() - 1)];
        let cell = &mut buf[(stage.x + (n % width) as u16, stage.y + (n / width) as u16)];
        cell.set_char(char::from_u32(0x2800 + u32::from(tile.dots)).unwrap())
            .set_fg(fg);
        if fg == Color::Reset {
            cell.modifier.insert(if tile.light >= 12 {
                Modifier::BOLD
            } else {
                Modifier::DIM
            });
        }
    }
    if labels {
        Line::from("c o n v e x")
            .bold()
            .centered()
            .render(Rect::new(stage.x, stage.bottom() - 1, stage.width, 1), buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::MouseButton;
    use crossterm::event::MouseEvent;
    use crossterm::event::MouseEventKind;

    #[test]
    fn conversation_loading_rotates_the_mesh_and_keeps_its_pose_when_ready() {
        crate::conversation::with_enabled(|| {
            let area = Rect::new(0, 0, 80, 24);
            let render = |anim: &mut EmptyStateAnimation, loading| {
                let mut buf = Buffer::empty(area);
                let tick = anim.render_print(
                    area,
                    &mut buf,
                    Some(ComposerState::Empty),
                    MotionMode::Animated,
                    loading,
                );
                let glyphs = buf
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect::<String>();
                (glyphs, tick.unwrap())
            };
            let mut loading = EmptyStateAnimation::default();
            loading.start_fresh();
            let (first, interval) = render(&mut loading, true);
            loading.spin_elapsed += Duration::from_millis(450);
            let (rotated, _) = render(&mut loading, true);
            assert_ne!(first, rotated);

            let mut live = EmptyStateAnimation::default();
            live.continue_from(&mut loading);
            live.pause_clock();
            let (ready, idle_interval) = render(&mut live, false);
            assert_eq!(rotated, ready);
            assert!(interval < idle_interval);
        });
    }

    #[test]
    fn conversation_surface_moves_through_drafting_and_can_pause() {
        crate::conversation::with_enabled(|| {
            let area = Rect::new(4, 3, 68, 17);
            let mut anim = EmptyStateAnimation::default();
            anim.start_fresh();
            let render = |anim: &mut EmptyStateAnimation, composer, motion| {
                let mut buf = Buffer::empty(area);
                let tick = anim.render_print(area, &mut buf, composer, motion, false);
                (buf, tick)
            };
            let draft = Some(ComposerState::Draft);
            let (first, tick) = render(&mut anim, Some(ComposerState::Empty), MotionMode::Animated);
            assert!(tick.is_some());
            anim.spin_elapsed += Duration::from_secs(2);
            let (second, tick) = render(&mut anim, draft, MotionMode::Animated);
            assert!(tick.is_some());
            assert_ne!(first, second);
            let click = MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: 38,
                row: 10,
                modifiers: crossterm::event::KeyModifiers::NONE,
            };
            assert!(anim.handle_mouse(click));
            assert_eq!(
                render(&mut anim, draft, MotionMode::Animated),
                (second, None)
            );
            assert!(anim.handle_mouse(click));
            assert!(render(&mut anim, draft, MotionMode::Animated).1.is_some());
            assert!(render(&mut anim, draft, MotionMode::Reduced).1.is_none());
            assert!(!anim.handle_mouse(click));
            assert_eq!(
                render(&mut anim, None, MotionMode::Animated),
                (Buffer::empty(area), None)
            );
        });
    }
}
