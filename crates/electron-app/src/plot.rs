//! Grafico generico con assi graduati, usato per il diagramma di Bode, l'FFT e lo sweep.
//! Passando con il mouse si leggono i valori nel punto più vicino.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use electron_core::units::format_si;

use crate::export::Surface;
use crate::scope::nice_step;
use crate::Message;

/// Una curva del grafico.
pub struct Series {
    pub label: String,
    pub values: Vec<f64>,
    pub color: Color,
    /// Vero se la curva usa l'asse verticale di destra (per esempio la fase).
    pub right_axis: bool,
    /// Linea tratteggiata, per distinguere la fase dal modulo.
    pub dashed: bool,
}

pub struct Chart {
    pub x: Vec<f64>,
    pub x_log: bool,
    pub x_unit: &'static str,
    pub y_unit: &'static str,
    pub y2_unit: &'static str,
    pub series: Vec<Series>,
    /// Testo in alto a sinistra (risultati principali).
    pub header: String,
    /// Testo mostrato quando non c'è niente da disegnare.
    pub hint: String,
}

#[derive(Default)]
pub struct ChartState {
    hover: Option<Point>,
}

/// Valore con l'unità: dB e gradi con numeri semplici, il resto con i prefissi SI.
fn fmt(v: f64, unit: &str) -> String {
    match unit {
        "dB" | "dBV" | "°" => format!("{v:.1} {unit}"),
        _ => format_si(v, unit),
    }
}

/// Estremi "comodi" e passo della griglia per l'intervallo [lo, hi].
fn axis(lo: f64, hi: f64, divisions: f64) -> (f64, f64, f64) {
    let (lo, hi) = if (hi - lo).abs() < 1e-12 {
        (lo - 1.0, hi + 1.0)
    } else {
        (lo, hi)
    };
    let step = nice_step((hi - lo) / divisions);
    ((lo / step).floor() * step, (hi / step).ceil() * step, step)
}

fn range(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values
        .filter(|v| v.is_finite())
        .fold(None, |acc, v| match acc {
            None => Some((v, v)),
            Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
        })
}

impl Chart {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        state: &ChartState,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let text_color = crate::theme::SCREEN_TEXT;
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), crate::theme::SCREEN_BG);
        let label =
            |frame: &mut S, s: String, p: Point, align: iced::widget::text::Alignment, c: Color| {
                frame.fill_text(Text {
                    content: s,
                    position: p,
                    color: c,
                    size: 11.0.into(),
                    font: crate::theme::MONO,
                    align_x: align,
                    align_y: iced::alignment::Vertical::Center,
                    ..Text::default()
                });
            };
        let header_color = Color {
            a: 0.85,
            ..text_color
        };
        // Testo monospazio a 13 px: circa 7,8 px per carattere; si va a capo a parole.
        // La legenda occupa la destra della prima riga.
        let legend: f32 = self
            .series
            .iter()
            .map(|s| s.label.chars().count() as f32 * 7.0 + 14.0)
            .sum();
        let columns = ((bounds.width - 30.0 - legend) / 7.8).max(20.0) as usize;
        frame.fill_text(Text {
            content: wrap(
                if self.x.len() < 2 || self.series.is_empty() {
                    &self.hint
                } else {
                    &self.header
                },
                columns,
            ),
            position: Point::new(10.0, 6.0),
            color: header_color,
            size: 13.0.into(),
            font: crate::theme::MONO,
            ..Text::default()
        });
        if self.x.len() < 2 || self.series.is_empty() {
            return;
        }

        let has_right = self.series.iter().any(|s| s.right_axis);
        let plot = Rectangle {
            x: 62.0,
            y: 28.0,
            width: bounds.width - 62.0 - if has_right { 62.0 } else { 14.0 },
            height: bounds.height - 28.0 - 22.0,
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.14);
        let grid_strong = Color::from_rgba(0.6, 0.7, 0.8, 0.3);
        let muted = Color {
            a: 0.7,
            ..text_color
        };

        // Asse x.
        let tx = |v: f64| if self.x_log { v.max(1e-300).log10() } else { v };
        let (x_lo, x_hi) = range(self.x.iter().map(|&v| tx(v))).unwrap_or((0.0, 1.0));
        let x_span = (x_hi - x_lo).max(1e-12);
        let sx = |v: f64| plot.x + ((tx(v) - x_lo) / x_span) as f32 * plot.width;
        if self.x_log {
            let mut decade = x_lo.floor() as i32;
            while decade as f64 <= x_hi {
                for m in 1..10 {
                    let v = 10f64.powi(decade) * m as f64;
                    let lv = v.log10();
                    if lv < x_lo - 1e-9 || lv > x_hi + 1e-9 {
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
                            format_si(v, self.x_unit),
                            Point::new(x, plot.y + plot.height + 11.0),
                            iced::widget::text::Alignment::Center,
                            muted,
                        );
                    }
                }
                decade += 1;
            }
        } else {
            let (lo, hi, step) = axis(x_lo, x_hi, 8.0);
            let mut v = lo;
            while v <= hi + step * 0.01 {
                if v >= x_lo - step * 0.01 && v <= x_hi + step * 0.01 {
                    let x = sx(v);
                    frame.stroke(
                        &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                        Stroke::default().with_color(grid).with_width(1.0),
                    );
                    label(
                        frame,
                        fmt(v, self.x_unit),
                        Point::new(x, plot.y + plot.height + 11.0),
                        iced::widget::text::Alignment::Center,
                        muted,
                    );
                }
                v += step;
            }
        }

        // Assi y (sinistra e destra).
        let y_axis = |right: bool| {
            range(
                self.series
                    .iter()
                    .filter(|s| s.right_axis == right)
                    .flat_map(|s| s.values.iter().copied()),
            )
            .map(|(lo, hi)| {
                // Una scala minima, così una curva piatta non sembra piena di sbalzi.
                let unit = if right { self.y2_unit } else { self.y_unit };
                let min_span = match unit {
                    "dB" | "dBV" => 6.0,
                    "°" => 30.0,
                    _ => 0.0,
                };
                let grow = (min_span - (hi - lo)).max(0.0) / 2.0;
                axis(lo - grow, hi + grow, 6.0)
            })
        };
        let left = y_axis(false);
        let right = y_axis(true);
        let sy = |v: f64, (lo, hi, _): (f64, f64, f64)| {
            plot.y + plot.height - ((v - lo) / (hi - lo)) as f32 * plot.height
        };
        if let Some(ax) = left {
            let (lo, hi, step) = ax;
            let mut v = lo;
            while v <= hi + step * 0.01 {
                let y = sy(v, ax);
                frame.stroke(
                    &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                    Stroke::default().with_color(grid).with_width(1.0),
                );
                label(
                    frame,
                    fmt(v, self.y_unit),
                    Point::new(plot.x - 6.0, y),
                    iced::widget::text::Alignment::Right,
                    muted,
                );
                v += step;
            }
        }
        if let Some(ax) = right {
            let (lo, hi, step) = ax;
            let mut v = lo;
            while v <= hi + step * 0.01 {
                label(
                    frame,
                    fmt(v, self.y2_unit),
                    Point::new(plot.x + plot.width + 6.0, sy(v, ax)),
                    iced::widget::text::Alignment::Left,
                    muted,
                );
                v += step;
            }
        }
        frame.stroke(
            &Path::rectangle(
                Point::new(plot.x, plot.y),
                Size::new(plot.width, plot.height),
            ),
            Stroke::default().with_color(grid_strong).with_width(1.0),
        );

        // Curve.
        for s in &self.series {
            let Some(ax) = (if s.right_axis { right } else { left }) else {
                continue;
            };
            let path = Path::new(|b| {
                let mut pen_down = false;
                for (&x, &v) in self.x.iter().zip(&s.values) {
                    if !v.is_finite() {
                        pen_down = false;
                        continue;
                    }
                    let p = Point::new(sx(x), sy(v, ax));
                    if pen_down {
                        b.line_to(p);
                    } else {
                        b.move_to(p);
                        pen_down = true;
                    }
                }
            });
            let mut stroke = Stroke::default().with_color(s.color).with_width(1.6);
            if s.dashed {
                stroke.line_dash = canvas::LineDash {
                    segments: &[5.0, 4.0],
                    offset: 0,
                };
            }
            frame.stroke(&path, stroke);
        }

        // Legenda in alto a destra.
        let mut lx = plot.x + plot.width;
        for s in self.series.iter().rev() {
            let w = s.label.chars().count() as f32 * 7.0 + 14.0;
            lx -= w;
            frame.fill_text(Text {
                content: s.label.clone(),
                position: Point::new(lx, 6.0),
                color: s.color,
                size: 12.0.into(),
                font: crate::theme::MONO,
                ..Text::default()
            });
        }

        // Lettura al passaggio del mouse.
        if let Some(h) = state.hover {
            if h.x >= plot.x && h.x <= plot.x + plot.width {
                let i = self
                    .x
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (sx(*a.1) - h.x).abs().total_cmp(&(sx(*b.1) - h.x).abs()))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let x = sx(self.x[i]);
                frame.stroke(
                    &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                    Stroke::default()
                        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.35))
                        .with_width(1.0),
                );
                let mut lines = vec![fmt(self.x[i], self.x_unit)];
                for s in &self.series {
                    let unit = if s.right_axis {
                        self.y2_unit
                    } else {
                        self.y_unit
                    };
                    if let Some(&v) = s.values.get(i) {
                        lines.push(format!("{}: {}", s.label, fmt(v, unit)));
                    }
                }
                let w =
                    lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.0 + 14.0;
                let hgt = lines.len() as f32 * 16.0 + 8.0;
                let bx = if x + 10.0 + w > plot.x + plot.width {
                    x - 10.0 - w
                } else {
                    x + 10.0
                };
                frame.fill(
                    &Path::rounded_rectangle(
                        Point::new(bx, plot.y + 6.0),
                        Size::new(w, hgt),
                        5.0.into(),
                    ),
                    Color::from_rgba(0.12, 0.15, 0.20, 0.94),
                );
                for (k, l) in lines.iter().enumerate() {
                    frame.fill_text(Text {
                        content: l.clone(),
                        position: Point::new(bx + 7.0, plot.y + 10.0 + k as f32 * 16.0),
                        color: crate::theme::SCREEN_TEXT,
                        size: 12.0.into(),
                        font: crate::theme::MONO,
                        ..Text::default()
                    });
                }
            }
        }
    }
}

impl canvas::Program<Message> for Chart {
    type State = ChartState;

    fn update(
        &self,
        state: &mut ChartState,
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
        state: &ChartState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _: &ChartState,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Manda a capo `text` a parole perché ogni riga stia in `columns` caratteri.
fn wrap(text: &str, columns: usize) -> String {
    let mut out = String::new();
    let mut line = 0;
    for word in text.split(' ') {
        let len = word.chars().count();
        if line > 0 && line + 1 + len > columns {
            out.push('\n');
            line = 0;
        } else if line > 0 {
            out.push(' ');
            line += 1;
        }
        out.push_str(word);
        line += len;
    }
    out
}

crate::paintable!(Chart, ChartState);
