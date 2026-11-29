//! Un grafico cartesiano sullo schermo scuro, come quello dell'oscilloscopio: curve,
//! campioni a stelo, zone vietate della specifica e lettura sotto il mouse.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::widget::text::Alignment as A;
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use crate::export::Surface;
use crate::{theme, Message};

/// Come si disegna una serie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Line,
    /// Campioni a stelo, come si disegnano i segnali a tempo discreto.
    Stem,
    Dashed,
}

pub struct Series {
    pub label: String,
    pub color: Color,
    pub points: Vec<(f64, f64)>,
    pub style: Style,
}

impl Series {
    pub fn line(label: impl Into<String>, color: Color, points: Vec<(f64, f64)>) -> Series {
        Series {
            label: label.into(),
            color,
            points,
            style: Style::Line,
        }
    }

    pub fn dashed(mut self) -> Series {
        self.style = Style::Dashed;
        self
    }

    pub fn stem(label: impl Into<String>, color: Color, points: Vec<(f64, f64)>) -> Series {
        Series {
            label: label.into(),
            color,
            points,
            style: Style::Stem,
        }
    }
}

/// Un rettangolo colorato (per esempio la zona che la curva non deve toccare). I limiti
/// infiniti arrivano al bordo del grafico.
pub struct Region {
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub color: Color,
}

/// Una linea verticale con etichetta.
pub struct Marker {
    pub x: f64,
    pub label: String,
    pub color: Color,
}

pub struct Chart {
    pub series: Vec<Series>,
    pub regions: Vec<Region>,
    pub markers: Vec<Marker>,
    pub x_range: (f64, f64),
    pub y_range: (f64, f64),
    pub x_fmt: fn(f64) -> String,
    pub y_fmt: fn(f64) -> String,
    pub header: String,
    /// Gli steli partono dal fondo del grafico invece che dallo zero (per i dB).
    pub stem_from_bottom: bool,
}

impl Chart {
    pub fn new(x_range: (f64, f64), y_range: (f64, f64)) -> Chart {
        Chart {
            series: Vec::new(),
            regions: Vec::new(),
            markers: Vec::new(),
            x_range,
            y_range,
            x_fmt: |v| super::num_short(v),
            y_fmt: |v| super::num_short(v),
            header: String::new(),
            stem_from_bottom: false,
        }
    }

    /// Il campo verticale che contiene tutte le serie, con un po' di margine.
    pub fn fit_y(mut self) -> Chart {
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for s in &self.series {
            for (_, y) in &s.points {
                if y.is_finite() {
                    lo = lo.min(*y);
                    hi = hi.max(*y);
                }
            }
        }
        if lo > hi {
            return self;
        }
        if matches!(self.series.first().map(|s| s.style), Some(Style::Stem)) {
            lo = lo.min(0.0);
            hi = hi.max(0.0);
        }
        let pad = ((hi - lo) * 0.08).max(1e-9);
        if (hi - lo).abs() < 1e-12 {
            self.y_range = (lo - 1.0, hi + 1.0);
        } else {
            self.y_range = (lo - pad, hi + pad);
        }
        self
    }
}

#[derive(Default)]
pub struct ChartState {
    hover: Option<Point>,
}

/// Un passo "tondo" (1, 2, 5 × 10ⁿ) per circa `n` divisioni.
pub fn nice_step(span: f64, n: f64) -> f64 {
    let raw = (span / n).abs().max(1e-300);
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    p * if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }
}

fn plot_rect(bounds: Rectangle) -> Rectangle {
    Rectangle {
        x: 62.0,
        y: 28.0,
        width: (bounds.width - 62.0 - 14.0).max(10.0),
        height: (bounds.height - 28.0 - 24.0).max(10.0),
    }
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
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.7,
            ..text_color
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.1);
        let grid_strong = Color::from_rgba(0.6, 0.7, 0.8, 0.28);
        let label = |f: &mut S, s: String, p: Point, c: Color, ax: A| {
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
        let plot = plot_rect(bounds);
        let (x0, x1) = self.x_range;
        let (y0, y1) = self.y_range;
        let sx = |x: f64| plot.x + ((x - x0) / (x1 - x0)) as f32 * plot.width;
        let sy = |y: f64| {
            let y = y.clamp(y0 - (y1 - y0), y1 + (y1 - y0));
            plot.y + plot.height - ((y - y0) / (y1 - y0)) as f32 * plot.height
        };
        let clip_x = |x: f32| x.clamp(plot.x, plot.x + plot.width);
        let clip_y = |y: f32| y.clamp(plot.y, plot.y + plot.height);

        // Zone colorate sotto la griglia.
        for r in &self.regions {
            let xa = clip_x(sx(r.x.0.max(x0)));
            let xb = clip_x(sx(r.x.1.min(x1)));
            let ya = clip_y(sy(r.y.1.min(y1)));
            let yb = clip_y(sy(r.y.0.max(y0)));
            if xb > xa && yb > ya {
                frame.fill_rectangle(Point::new(xa, ya), Size::new(xb - xa, yb - ya), r.color);
            }
        }

        // Griglia con le etichette.
        let xs = nice_step(x1 - x0, (plot.width / 90.0).max(2.0) as f64);
        let mut v = (x0 / xs).ceil() * xs;
        while v <= x1 + xs * 1e-6 {
            let x = sx(v);
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            label(
                frame,
                (self.x_fmt)(v),
                Point::new(x, plot.y + plot.height + 12.0),
                muted,
                A::Center,
            );
            v += xs;
        }
        let ys = nice_step(y1 - y0, (plot.height / 40.0).max(2.0) as f64);
        let mut v = (y0 / ys).ceil() * ys;
        while v <= y1 + ys * 1e-6 {
            let y = sy(v);
            frame.stroke(
                &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                Stroke::default()
                    .with_color(if v.abs() < ys * 1e-6 {
                        grid_strong
                    } else {
                        grid
                    })
                    .with_width(1.0),
            );
            label(
                frame,
                (self.y_fmt)(if v.abs() < ys * 1e-6 { 0.0 } else { v }),
                Point::new(plot.x - 6.0, y),
                muted,
                A::Right,
            );
            v += ys;
        }

        // Le serie.
        for s in &self.series {
            let pts: Vec<Point> = s
                .points
                .iter()
                .filter(|(x, y)| x.is_finite() && y.is_finite() && *x >= x0 && *x <= x1)
                .map(|(x, y)| Point::new(sx(*x), clip_y(sy(*y))))
                .collect();
            match s.style {
                Style::Line | Style::Dashed => {
                    if pts.len() > 1 {
                        let path = Path::new(|p| {
                            p.move_to(pts[0]);
                            for q in &pts[1..] {
                                p.line_to(*q);
                            }
                        });
                        frame.stroke(
                            &path,
                            Stroke {
                                line_dash: if s.style == Style::Dashed {
                                    LineDash {
                                        segments: &[5.0, 4.0],
                                        offset: 0,
                                    }
                                } else {
                                    LineDash::default()
                                },
                                ..Stroke::default().with_color(s.color).with_width(1.8)
                            },
                        );
                    }
                }
                Style::Stem => {
                    let base = if self.stem_from_bottom {
                        plot.y + plot.height
                    } else {
                        clip_y(sy(0.0))
                    };
                    let r = if pts.len() > 120 { 1.2 } else { 2.6 };
                    for p in &pts {
                        frame.stroke(
                            &Path::line(Point::new(p.x, base), *p),
                            Stroke::default()
                                .with_color(Color { a: 0.7, ..s.color })
                                .with_width(1.2),
                        );
                        frame.fill(&Path::circle(*p, r), s.color);
                    }
                }
            }
        }
        for (k, m) in self.markers.iter().enumerate() {
            if m.x < x0 || m.x > x1 {
                continue;
            }
            let x = sx(m.x);
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke {
                    line_dash: LineDash {
                        segments: &[3.0, 3.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(m.color).with_width(1.2)
                },
            );
            label(
                frame,
                m.label.clone(),
                Point::new(x + 4.0, plot.y + 10.0 + 14.0 * k as f32),
                m.color,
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
        let header = super::fit(&self.header, bounds.width - 20.0);
        let header_end = 10.0 + header.chars().count() as f32 * 7.2;
        frame.fill_text(Text {
            content: header,
            position: Point::new(10.0, 7.0),
            color: Color {
                a: 0.85,
                ..text_color
            },
            size: 12.0.into(),
            font: theme::MONO,
            ..Text::default()
        });
        let mut x = bounds.width - 14.0;
        let legend: usize = self
            .series
            .iter()
            .filter(|s| !s.label.is_empty())
            .map(|s| s.label.chars().count() + 2)
            .sum();
        let room = x - header_end > legend as f32 * 7.0 + 10.0;
        for s in self
            .series
            .iter()
            .rev()
            .filter(|s| room && !s.label.is_empty())
        {
            label(
                frame,
                s.label.clone(),
                Point::new(x, 14.0),
                s.color,
                A::Right,
            );
            x -= s.label.chars().count() as f32 * 7.0 + 14.0;
        }

        // Lettura sotto il mouse.
        if let Some(h) = state.hover {
            if h.x >= plot.x && h.x <= plot.x + plot.width && h.y >= plot.y {
                let xv = x0 + (h.x - plot.x) as f64 / plot.width as f64 * (x1 - x0);
                frame.stroke(
                    &Path::line(
                        Point::new(h.x, plot.y),
                        Point::new(h.x, plot.y + plot.height),
                    ),
                    Stroke::default().with_color(muted).with_width(1.0),
                );
                let mut lines = vec![(self.x_fmt)(xv)];
                for s in self.series.iter().filter(|s| !s.points.is_empty()) {
                    if let Some(y) = value_at(&s.points, xv, s.style == Style::Stem) {
                        let name = if s.label.is_empty() { "y" } else { &s.label };
                        lines.push(format!("{name}: {}", (self.y_fmt)(y)));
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
}

/// Il valore della serie in `x`: interpolato tra i punti, o il campione più vicino.
fn value_at(points: &[(f64, f64)], x: f64, nearest: bool) -> Option<f64> {
    let i = points.partition_point(|p| p.0 < x);
    if nearest {
        let cands = [i.checked_sub(1), Some(i)];
        return cands
            .into_iter()
            .flatten()
            .filter_map(|k| points.get(k))
            .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
            .map(|p| p.1);
    }
    match (i.checked_sub(1).and_then(|k| points.get(k)), points.get(i)) {
        (Some(a), Some(b)) if b.0 > a.0 => Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)),
        (Some(a), _) => Some(a.1),
        (None, Some(b)) => Some(b.1),
        _ => None,
    }
}

crate::paintable!(Chart, ChartState);
