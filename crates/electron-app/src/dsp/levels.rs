//! I coefficienti della DWT, un livello per riga: i dettagli dal più fine al più
//! grossolano e l'approssimazione in fondo, con la soglia della pulizia.

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::text::Alignment as A;
use iced::{Color, Point, Rectangle, Renderer, Theme};

use super::chart::nice_step;
use super::num_short;
use crate::{theme, Message};

pub struct LevelRow {
    /// "D1", "A5"…
    pub label: String,
    /// La banda di frequenze del livello.
    pub band: String,
    pub coeffs: Vec<f64>,
    /// La soglia, se la pulizia è attiva su questo livello.
    pub threshold: Option<f64>,
}

pub struct Levels {
    pub rows: Vec<LevelRow>,
    /// La durata del segnale, in secondi.
    pub duration: f64,
    pub header: String,
}

impl canvas::Program<Message> for Levels {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.7,
            ..text_color
        };
        let label = |f: &mut Frame, s: String, p: Point, c: Color, ax: A| {
            f.fill_text(Text {
                content: s,
                position: p,
                color: c,
                size: 11.0.into(),
                font: theme::MONO,
                align_x: ax,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        let plot = Rectangle {
            x: 96.0,
            y: 28.0,
            width: (bounds.width - 96.0 - 58.0).max(10.0),
            height: (bounds.height - 28.0 - 24.0).max(10.0),
        };
        let grid = Color::from_rgba(0.85, 0.9, 1.0, 0.18);
        let n_rows = self.rows.len().max(1);
        let rh = plot.height / n_rows as f32;
        let kept = theme::CHANNELS[0];
        let removed = Color {
            a: 0.45,
            ..theme::CHANNELS[1]
        };
        for (ri, r) in self.rows.iter().enumerate() {
            let y0 = plot.y + ri as f32 * rh;
            let mid = y0 + rh / 2.0;
            if ri > 0 {
                frame.stroke(
                    &Path::line(Point::new(plot.x, y0), Point::new(plot.x + plot.width, y0)),
                    Stroke::default().with_color(grid).with_width(1.0),
                );
            }
            frame.stroke(
                &Path::line(
                    Point::new(plot.x, mid),
                    Point::new(plot.x + plot.width, mid),
                ),
                Stroke::default()
                    .with_color(Color { a: 0.1, ..grid })
                    .with_width(1.0),
            );
            label(
                &mut frame,
                r.label.clone(),
                Point::new(8.0, mid - 7.0),
                text_color,
                A::Left,
            );
            label(
                &mut frame,
                r.band.clone(),
                Point::new(8.0, mid + 7.0),
                muted,
                A::Left,
            );
            let peak = r.coeffs.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let scale = peak.max(r.threshold.unwrap_or(0.0) * 1.15).max(1e-12);
            let half = rh / 2.0 - 3.0;
            let y_of = |v: f64| mid - (v / scale) as f32 * half;
            let n = r.coeffs.len().max(1);
            let dx = plot.width / n as f32;
            // Con più coefficienti che pixel si raccolgono per colonna.
            let cols = n.min(plot.width as usize).max(1);
            for ci in 0..cols {
                let a = ci * n / cols;
                let b = ((ci + 1) * n / cols).max(a + 1).min(n);
                let (mut lo, mut hi) = (0.0f64, 0.0f64);
                let mut any_kept = false;
                for &c in &r.coeffs[a..b] {
                    lo = lo.min(c);
                    hi = hi.max(c);
                    if r.threshold.is_none_or(|t| c.abs() > t) {
                        any_kept = true;
                    }
                }
                let x = plot.x + (a as f32 + 0.5 * (b - a) as f32) * dx;
                frame.stroke(
                    &Path::line(Point::new(x, y_of(lo)), Point::new(x, y_of(hi))),
                    Stroke::default()
                        .with_color(if any_kept { kept } else { removed })
                        .with_width((dx * (b - a) as f32 * 0.6).clamp(1.0, 3.0)),
                );
            }
            if let Some(t) = r.threshold {
                for v in [t, -t] {
                    let y = y_of(v);
                    let mut x = plot.x;
                    while x < plot.x + plot.width {
                        frame.stroke(
                            &Path::line(
                                Point::new(x, y),
                                Point::new((x + 5.0).min(plot.x + plot.width), y),
                            ),
                            Stroke::default()
                                .with_color(Color::from_rgba(1.0, 0.45, 0.45, 0.8))
                                .with_width(1.0),
                        );
                        x += 9.0;
                    }
                }
            }
            label(
                &mut frame,
                format!("±{}", num_short(scale)),
                Point::new(plot.x + plot.width + 6.0, mid),
                muted,
                A::Left,
            );
        }
        // L'asse dei tempi.
        let xs = nice_step(self.duration, (plot.width / 90.0).max(2.0) as f64);
        let mut v = 0.0;
        while v <= self.duration + xs * 1e-6 {
            let x = plot.x + (v / self.duration) as f32 * plot.width;
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke::default()
                    .with_color(Color { a: 0.08, ..grid })
                    .with_width(1.0),
            );
            label(
                &mut frame,
                format!("{} s", num_short(v)),
                Point::new(x, plot.y + plot.height + 12.0),
                muted,
                A::Center,
            );
            v += xs;
        }
        frame.fill_text(Text {
            content: super::fit(&self.header, bounds.width - 20.0),
            position: Point::new(10.0, 7.0),
            color: Color {
                a: 0.85,
                ..text_color
            },
            size: 12.0.into(),
            font: theme::MONO,
            ..Text::default()
        });
        vec![frame.into_geometry()]
    }
}
