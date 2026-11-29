//! Il grafico tempo-corrente in scala doppia logaritmica: le fasce di intervento delle
//! protezioni, la curva di sopportazione del cavo e le correnti notevoli.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use electron_core::units::format_si;

use crate::export::Surface;
use crate::{theme, Message};

/// Una fascia: per ogni corrente il tempo minimo e massimo di intervento.
pub struct Band {
    pub label: String,
    pub color: Color,
    /// (corrente, tempo minimo, tempo massimo); un tempo infinito vuol dire "non
    /// interviene".
    pub points: Vec<(f64, f64, f64)>,
}

/// Una curva semplice (per esempio I²t del cavo).
pub struct Curve {
    pub label: String,
    pub color: Color,
    pub points: Vec<(f64, f64)>,
}

/// Una corrente segnata con una linea verticale.
pub struct Marker {
    pub i: f64,
    pub label: String,
    pub color: Color,
}

pub struct Tcc {
    pub bands: Vec<Band>,
    pub curves: Vec<Curve>,
    pub markers: Vec<Marker>,
    pub i_range: (f64, f64),
    pub t_range: (f64, f64),
    pub header: String,
    /// Unità delle correnti ("A", oppure "A" con valori piccoli per i differenziali).
    pub unit: &'static str,
}

#[derive(Default)]
pub struct TccState {
    hover: Option<Point>,
}

/// Le correnti su cui campionare una fascia: `n` punti in scala logaritmica.
pub fn log_space(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|k| lo * (hi / lo).powf(k as f64 / (n - 1).max(1) as f64))
        .collect()
}

fn time_label(t: f64) -> String {
    if t >= 1.0 {
        format!("{} s", t.round())
    } else {
        format_si(t, "s")
    }
}

impl Tcc {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        state: &TccState,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.7,
            ..text_color
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.1);
        let grid_strong = Color::from_rgba(0.6, 0.7, 0.8, 0.28);
        let label = |f: &mut S, s: String, p: Point, c: Color, ax| {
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
        use iced::widget::text::Alignment as A;
        let plot = Rectangle {
            x: 58.0,
            y: 30.0,
            width: bounds.width - 58.0 - 16.0,
            height: bounds.height - 30.0 - 24.0,
        };
        let (i0, i1) = (self.i_range.0.log10(), self.i_range.1.log10());
        let (t0, t1) = (self.t_range.0.log10(), self.t_range.1.log10());
        let sx = |i: f64| plot.x + ((i.max(1e-12).log10() - i0) / (i1 - i0)) as f32 * plot.width;
        let sy = |t: f64| {
            let lt = t.clamp(self.t_range.0, self.t_range.1).log10();
            plot.y + plot.height - ((lt - t0) / (t1 - t0)) as f32 * plot.height
        };
        // Griglia: decadi con le suddivisioni.
        for d in (i0.floor() as i32)..=(i1.ceil() as i32) {
            for m in 1..10 {
                let v = 10f64.powi(d) * m as f64;
                if v < self.i_range.0 || v > self.i_range.1 {
                    continue;
                }
                let x = sx(v);
                frame.stroke(
                    &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                    Stroke::default()
                        .with_color(if m == 1 { grid_strong } else { grid })
                        .with_width(1.0),
                );
                if m == 1 {
                    label(
                        frame,
                        format_si(v, self.unit),
                        Point::new(x, plot.y + plot.height + 12.0),
                        muted,
                        A::Center,
                    );
                }
            }
        }
        for d in (t0.floor() as i32)..=(t1.ceil() as i32) {
            for m in 1..10 {
                let v = 10f64.powi(d) * m as f64;
                if v < self.t_range.0 * 0.999 || v > self.t_range.1 * 1.001 {
                    continue;
                }
                let y = sy(v);
                frame.stroke(
                    &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                    Stroke::default()
                        .with_color(if m == 1 { grid_strong } else { grid })
                        .with_width(1.0),
                );
                if m == 1 {
                    label(
                        frame,
                        time_label(v),
                        Point::new(plot.x - 6.0, y),
                        muted,
                        A::Right,
                    );
                }
            }
        }

        // Fasce: riempimento tra minimo e massimo, poi i due bordi.
        for b in &self.bands {
            let pts: Vec<&(f64, f64, f64)> = b
                .points
                .iter()
                .filter(|(i, lo, _)| lo.is_finite() || i.is_finite())
                .collect();
            let upper: Vec<Point> = pts
                .iter()
                .filter(|(_, _, hi)| hi.is_finite())
                .map(|(i, _, hi)| Point::new(sx(*i), sy(*hi)))
                .collect();
            let lower: Vec<Point> = pts
                .iter()
                .filter(|(_, lo, _)| lo.is_finite())
                .map(|(i, lo, _)| Point::new(sx(*i), sy(*lo)))
                .collect();
            if upper.len() > 1 && lower.len() > 1 {
                // Il poligono: il bordo inferiore da sinistra, quello superiore da destra.
                let poly = Path::new(|p| {
                    p.move_to(Point::new(lower[0].x, sy(self.t_range.1)));
                    for q in &lower {
                        p.line_to(*q);
                    }
                    for q in upper.iter().rev() {
                        p.line_to(*q);
                    }
                    p.line_to(Point::new(upper[0].x, sy(self.t_range.1)));
                    p.close();
                });
                frame.fill(&poly, Color { a: 0.16, ..b.color });
            }
            for (line, dashed) in [(&lower, true), (&upper, false)] {
                if line.len() < 2 {
                    continue;
                }
                let path = Path::new(|p| {
                    p.move_to(line[0]);
                    for q in &line[1..] {
                        p.line_to(*q);
                    }
                });
                frame.stroke(
                    &path,
                    Stroke {
                        line_dash: if dashed {
                            LineDash {
                                segments: &[5.0, 3.0],
                                offset: 0,
                            }
                        } else {
                            LineDash::default()
                        },
                        ..Stroke::default().with_color(b.color).with_width(2.0)
                    },
                );
            }
        }
        for c in &self.curves {
            let pts: Vec<Point> = c
                .points
                .iter()
                .filter(|(_, t)| t.is_finite())
                .map(|(i, t)| Point::new(sx(*i), sy(*t)))
                .collect();
            if pts.len() > 1 {
                let path = Path::new(|p| {
                    p.move_to(pts[0]);
                    for q in &pts[1..] {
                        p.line_to(*q);
                    }
                });
                frame.stroke(&path, Stroke::default().with_color(c.color).with_width(2.0));
            }
        }
        for (k, mk) in self.markers.iter().enumerate() {
            if mk.i < self.i_range.0 || mk.i > self.i_range.1 {
                continue;
            }
            let x = sx(mk.i);
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke {
                    line_dash: LineDash {
                        segments: &[3.0, 3.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(mk.color).with_width(1.4)
                },
            );
            label(
                frame,
                mk.label.clone(),
                Point::new(x + 4.0, plot.y + 10.0 + 14.0 * k as f32),
                mk.color,
                A::Left,
            );
        }
        frame.stroke(
            &Path::rectangle(
                Point::new(plot.x, plot.y),
                Size::new(plot.width, plot.height),
            ),
            Stroke::default().with_color(grid_strong).with_width(1.0),
        );

        // Intestazione e legenda.
        frame.fill_text(Text {
            content: self.header.clone(),
            position: Point::new(10.0, 8.0),
            color: Color {
                a: 0.85,
                ..text_color
            },
            size: 12.5.into(),
            font: theme::MONO,
            ..Text::default()
        });
        let mut x = bounds.width - 14.0;
        let names: Vec<(&String, Color)> = self
            .bands
            .iter()
            .map(|b| (&b.label, b.color))
            .chain(self.curves.iter().map(|c| (&c.label, c.color)))
            .collect();
        for (name, color) in names.iter().rev() {
            label(
                frame,
                (*name).clone(),
                Point::new(x, 15.0),
                *color,
                A::Right,
            );
            x -= name.chars().count() as f32 * 7.0 + 14.0;
        }

        // Lettura sotto il mouse.
        if let Some(h) = state.hover {
            if h.x >= plot.x && h.x <= plot.x + plot.width {
                let i = 10f64.powf(i0 + (h.x - plot.x) as f64 / plot.width as f64 * (i1 - i0));
                frame.stroke(
                    &Path::line(
                        Point::new(h.x, plot.y),
                        Point::new(h.x, plot.y + plot.height),
                    ),
                    Stroke::default().with_color(muted).with_width(1.0),
                );
                let mut lines = vec![format_si(i, self.unit)];
                for b in &self.bands {
                    // Il punto campionato più vicino.
                    if let Some((_, lo, hi)) = b.points.iter().min_by(|a, c| {
                        (a.0.ln() - i.ln())
                            .abs()
                            .total_cmp(&(c.0.ln() - i.ln()).abs())
                    }) {
                        let s = match (lo.is_finite(), hi.is_finite()) {
                            (false, _) => "non interviene".to_string(),
                            (true, false) => format!("oltre {}", time_label(*lo)),
                            (true, true) => {
                                format!("{} – {}", time_label(*lo), time_label(*hi))
                            }
                        };
                        lines.push(format!("{}: {s}", b.label));
                    }
                }
                let w =
                    lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.0 + 16.0;
                let hgt = 16.0 * lines.len() as f32 + 8.0;
                let pos = Point::new(
                    if h.x + 12.0 + w < bounds.width {
                        h.x + 12.0
                    } else {
                        h.x - 12.0 - w
                    },
                    plot.y + 6.0,
                );
                frame.fill(
                    &Path::rounded_rectangle(pos, Size::new(w, hgt), 4.0.into()),
                    Color::from_rgba(0.08, 0.1, 0.14, 0.94),
                );
                for (k, l) in lines.into_iter().enumerate() {
                    label(
                        frame,
                        l,
                        Point::new(pos.x + 8.0, pos.y + 12.0 + 16.0 * k as f32),
                        text_color,
                        A::Left,
                    );
                }
            }
        }
    }
}

impl canvas::Program<Message> for Tcc {
    type State = TccState;

    fn update(
        &self,
        state: &mut TccState,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hover = cursor.position_in(bounds);
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hover = None;
                Some(Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &TccState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

crate::paintable!(Tcc, TccState);
