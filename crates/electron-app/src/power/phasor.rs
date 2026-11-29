//! Il diagramma dei fasori e il triangolo delle potenze, disegnati su un canvas.
//!
//! Tensioni e correnti hanno due scale diverse: ognuna è adattata alla freccia più
//! lunga della sua specie, e poi tutto il disegno è centrato nello spazio disponibile.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Theme, Vector};

use electron_core::units::format_si;
use electron_power::Complex;

use crate::export::Surface;
use crate::{theme, Message};

/// Tensione (punta piena) o corrente (punta aperta): hanno scale diverse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Voltage,
    Current,
}

/// Una freccia da `from` a `to`, nelle unità della sua grandezza.
pub struct Arrow {
    pub from: Complex,
    pub to: Complex,
    pub quantity: Quantity,
    pub color: Color,
    pub label: String,
    pub width: f32,
    pub dashed: bool,
}

impl Arrow {
    pub fn new(to: Complex, quantity: Quantity, color: Color, label: impl Into<String>) -> Self {
        Arrow {
            from: Complex::ZERO,
            to,
            quantity,
            color,
            label: label.into(),
            width: 2.4,
            dashed: false,
        }
    }

    pub fn from(mut self, from: Complex) -> Self {
        self.from = from;
        self
    }

    pub fn thin(mut self) -> Self {
        self.width = 1.6;
        self
    }

    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    fn value(&self) -> Complex {
        self.to - self.from
    }

    fn unit(&self) -> &'static str {
        match self.quantity {
            Quantity::Voltage => "V",
            Quantity::Current => "A",
        }
    }
}

/// Un punto con un nome (il neutro, il centro stella del carico).
pub struct Dot {
    pub at: Complex,
    pub quantity: Quantity,
    pub color: Color,
    pub label: &'static str,
}

/// Un arco che segna l'angolo tra due direzioni, centrato nell'origine.
pub struct AngleArc {
    pub from: f64,
    pub to: f64,
    pub label: String,
    pub color: Color,
}

pub struct PhasorDiagram {
    pub arrows: Vec<Arrow>,
    pub dots: Vec<Dot>,
    pub arcs: Vec<AngleArc>,
    /// Testo in alto a sinistra.
    pub note: String,
    /// Testo al posto del disegno quando non c'è niente.
    pub hint: String,
}

/// Modulo e fase di un fasore, alla maniera dei libri: 10,9 A ∠ −36,9°.
pub fn polar_si(z: Complex, unit: &str) -> String {
    format!(
        "{} ∠ {:.1}°",
        format_si(z.abs(), unit),
        z.arg().to_degrees()
    )
}

#[derive(Default)]
pub struct DiagramState {
    hover: Option<Point>,
}

/// La trasformazione dai valori ai pixel: una scala per grandezza e l'origine.
struct View {
    origin: Point,
    kv: f32,
    ki: f32,
}

impl View {
    fn at(&self, z: Complex, q: Quantity) -> Point {
        let k = match q {
            Quantity::Voltage => self.kv,
            Quantity::Current => self.ki,
        };
        Point::new(
            self.origin.x + z.re as f32 * k,
            self.origin.y - z.im as f32 * k,
        )
    }
}

impl PhasorDiagram {
    fn view(&self, bounds: Rectangle) -> Option<View> {
        let max = |q: Quantity| {
            self.arrows
                .iter()
                .filter(|a| a.quantity == q)
                .flat_map(|a| [a.from.abs(), a.to.abs()])
                .chain(
                    self.dots
                        .iter()
                        .filter(|d| d.quantity == q)
                        .map(|d| d.at.abs()),
                )
                .fold(0.0, f64::max)
        };
        let (vmax, imax) = (max(Quantity::Voltage), max(Quantity::Current));
        if vmax <= 0.0 && imax <= 0.0 {
            return None;
        }
        // Prima ogni grandezza normalizzata a 1, poi il riquadro che contiene tutto.
        let norm = |z: Complex, q: Quantity| {
            let m = match q {
                Quantity::Voltage => vmax,
                Quantity::Current => imax,
            };
            if m > 0.0 {
                z.scale(1.0 / m)
            } else {
                Complex::ZERO
            }
        };
        let pts = self
            .arrows
            .iter()
            .flat_map(|a| [norm(a.from, a.quantity), norm(a.to, a.quantity)])
            .chain(self.dots.iter().map(|d| norm(d.at, d.quantity)))
            .chain([Complex::ZERO]);
        let (mut x0, mut x1, mut y0, mut y1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for p in pts {
            x0 = x0.min(p.re);
            x1 = x1.max(p.re);
            y0 = y0.min(p.im);
            y1 = y1.max(p.im);
        }
        // Un minimo di ampiezza, perché una freccia sola non diventi enorme di lato.
        let (w, h) = ((x1 - x0).max(0.6), (y1 - y0).max(0.6));
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let margin = 46.0;
        let bottom = 34.0;
        let avail_w = (bounds.width - 2.0 * margin).max(40.0) as f64;
        let avail_h = (bounds.height - 2.0 * margin - bottom).max(40.0) as f64;
        let k = (avail_w / w).min(avail_h / h);
        let origin = Point::new(
            (bounds.width as f64 / 2.0 - cx * k) as f32,
            ((bounds.height as f64 - bottom as f64) / 2.0 + cy * k) as f32,
        );
        Some(View {
            origin,
            kv: if vmax > 0.0 { (k / vmax) as f32 } else { 0.0 },
            ki: if imax > 0.0 { (k / imax) as f32 } else { 0.0 },
        })
    }
}

fn label<S: Surface>(frame: &mut S, s: String, p: Point, c: Color, size: f32) {
    frame.fill_text(Text {
        content: s,
        position: p,
        color: c,
        size: size.into(),
        font: theme::MONO,
        align_x: iced::widget::text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

/// Una freccia da `a` a `b` in pixel; punta piena o aperta.
fn arrow<S: Surface>(
    frame: &mut S,
    a: Point,
    b: Point,
    color: Color,
    width: f32,
    dashed: bool,
    open: bool,
) {
    let d = b - a;
    let len = (d.x * d.x + d.y * d.y).sqrt();
    if len < 1.0 {
        return;
    }
    let u = Vector::new(d.x / len, d.y / len);
    let head = 10.0f32.min(len * 0.45);
    let base = Point::new(b.x - u.x * head, b.y - u.y * head);
    let n = Vector::new(-u.y, u.x);
    let wing = head * 0.42;
    let stroke = Stroke {
        line_dash: if dashed {
            LineDash {
                segments: &[6.0, 4.0],
                offset: 0,
            }
        } else {
            LineDash::default()
        },
        ..Stroke::default()
            .with_color(color)
            .with_width(width)
            .with_line_cap(canvas::LineCap::Round)
    };
    let shaft_end = if open { b } else { base };
    frame.stroke(&Path::line(a, shaft_end), stroke);
    let l = Point::new(base.x + n.x * wing, base.y + n.y * wing);
    let r = Point::new(base.x - n.x * wing, base.y - n.y * wing);
    if open {
        frame.stroke(
            &Path::new(|p| {
                p.move_to(l);
                p.line_to(b);
                p.line_to(r);
            }),
            Stroke::default()
                .with_color(color)
                .with_width(width)
                .with_line_cap(canvas::LineCap::Round)
                .with_line_join(canvas::LineJoin::Round),
        );
    } else {
        frame.fill(
            &Path::new(|p| {
                p.move_to(b);
                p.line_to(l);
                p.line_to(r);
                p.close();
            }),
            color,
        );
    }
}

impl PhasorDiagram {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        state: &DiagramState,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.62,
            ..text_color
        };
        let Some(v) = self.view(bounds) else {
            frame.fill_text(Text {
                content: self.hint.clone(),
                position: Point::new(12.0, 12.0),
                color: muted,
                size: 12.0.into(),
                font: theme::MONO,
                ..Text::default()
            });
            return;
        };

        // Assi reale e immaginario passanti per l'origine.
        let axis = Color::from_rgba(0.6, 0.7, 0.8, 0.22);
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.07);
        let step = 40.0;
        let mut x = v.origin.x % step;
        while x < bounds.width {
            frame.stroke(
                &Path::line(Point::new(x, 0.0), Point::new(x, bounds.height)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            x += step;
        }
        let mut y = v.origin.y % step;
        while y < bounds.height {
            frame.stroke(
                &Path::line(Point::new(0.0, y), Point::new(bounds.width, y)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            y += step;
        }
        frame.stroke(
            &Path::line(
                Point::new(0.0, v.origin.y),
                Point::new(bounds.width, v.origin.y),
            ),
            Stroke::default().with_color(axis).with_width(1.0),
        );
        frame.stroke(
            &Path::line(
                Point::new(v.origin.x, 0.0),
                Point::new(v.origin.x, bounds.height),
            ),
            Stroke::default().with_color(axis).with_width(1.0),
        );
        label(
            frame,
            "Re".into(),
            Point::new(bounds.width - 14.0, v.origin.y - 9.0),
            muted,
            10.5,
        );
        label(
            frame,
            "Im".into(),
            Point::new(v.origin.x + 12.0, 10.0),
            muted,
            10.5,
        );

        // Archi degli angoli.
        for (n, a) in self.arcs.iter().enumerate() {
            let r = 64.0 + 26.0 * n as f32;
            let (a0, a1) = (a.from.min(a.to), a.from.max(a.to));
            if (a1 - a0).abs() < 1e-3 {
                continue;
            }
            let path = Path::new(|p| {
                let steps = 32;
                for k in 0..=steps {
                    let t = a0 + (a1 - a0) * k as f64 / steps as f64;
                    let pt = Point::new(
                        v.origin.x + r * t.cos() as f32,
                        v.origin.y - r * t.sin() as f32,
                    );
                    if k == 0 {
                        p.move_to(pt);
                    } else {
                        p.line_to(pt);
                    }
                }
            });
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color { a: 0.8, ..a.color })
                    .with_width(1.3),
            );
            let mid = (a0 + a1) / 2.0;
            label(
                frame,
                a.label.clone(),
                Point::new(
                    v.origin.x + (r + 11.0) * mid.cos() as f32,
                    v.origin.y - (r + 11.0) * mid.sin() as f32,
                ),
                a.color,
                11.0,
            );
        }

        // Frecce: prima le correnti (sotto), poi le tensioni.
        let mut tips: Vec<(Point, &Arrow)> = Vec::new();
        for q in [Quantity::Current, Quantity::Voltage] {
            for a in self.arrows.iter().filter(|a| a.quantity == q) {
                let (p0, p1) = (v.at(a.from, q), v.at(a.to, q));
                arrow(
                    frame,
                    p0,
                    p1,
                    a.color,
                    a.width,
                    a.dashed,
                    q == Quantity::Current,
                );
                tips.push((p1, a));
            }
        }
        // Le etichette dopo, così stanno sopra le frecce; se due cadono nello stesso
        // punto (la punta dell'ultima corrente di una catena e quella della somma) la
        // seconda scende di una riga.
        let mut placed: Vec<Point> = Vec::new();
        for (p1, a) in &tips {
            if a.label.is_empty() {
                continue;
            }
            let p0 = v.at(a.from, a.quantity);
            let d = *p1 - p0;
            let len = (d.x * d.x + d.y * d.y).sqrt().max(1.0);
            let off = 13.0;
            let mut at = Point::new(p1.x + d.x / len * off, p1.y + d.y / len * off);
            while placed
                .iter()
                .any(|q| (q.x - at.x).abs() < 18.0 && (q.y - at.y).abs() < 12.0)
            {
                at.y += 13.0;
            }
            placed.push(at);
            label(frame, a.label.clone(), at, a.color, 11.5);
        }
        for d in &self.dots {
            let p = v.at(d.at, d.quantity);
            frame.fill(&Path::circle(p, 3.6), d.color);
            label(
                frame,
                d.label.into(),
                Point::new(p.x - 12.0, p.y + 12.0),
                d.color,
                11.5,
            );
        }

        let lines = self.note.lines().count() as f32;
        frame.fill_text(Text {
            content: self.note.clone(),
            position: Point::new(12.0, bounds.height - 10.0 - 14.0 * lines),
            color: muted,
            size: 11.0.into(),
            font: theme::MONO,
            ..Text::default()
        });

        // Lettura del fasore sotto il mouse.
        if let Some(h) = state.hover {
            let near = tips
                .iter()
                .map(|(p, a)| ((p.x - h.x).powi(2) + (p.y - h.y).powi(2), a))
                .filter(|(d2, _)| *d2 < 18.0 * 18.0)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, a)) = near {
                let s = format!("{} = {}", a.label, polar_si(a.value(), a.unit()));
                let w = s.chars().count() as f32 * 7.0 + 16.0;
                let pos = Point::new(
                    (h.x + 14.0).min(bounds.width - w - 4.0),
                    (h.y - 30.0).max(4.0),
                );
                frame.fill(
                    &Path::rounded_rectangle(pos, iced::Size::new(w, 22.0), 4.0.into()),
                    Color::from_rgba(0.08, 0.1, 0.14, 0.94),
                );
                frame.fill_text(Text {
                    content: s,
                    position: Point::new(pos.x + 8.0, pos.y + 11.0),
                    color: a.color,
                    size: 11.5.into(),
                    font: theme::MONO,
                    align_y: iced::alignment::Vertical::Center,
                    ..Text::default()
                });
            }
        }
    }
}

impl canvas::Program<Message> for PhasorDiagram {
    type State = DiagramState;

    fn update(
        &self,
        state: &mut DiagramState,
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
        state: &DiagramState,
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

/// Il triangolo delle potenze: P in orizzontale, Q in verticale, S l'ipotenusa. Con il
/// rifasamento c'è anche il secondo triangolo, con la Q accorciata dal condensatore.
pub struct PowerTriangle {
    pub p: f64,
    pub q: f64,
    pub q_after: Option<f64>,
    pub hint: String,
}

pub const P_COLOR: Color = Color::from_rgb(0.984, 0.749, 0.141);
pub const Q_COLOR: Color = Color::from_rgb(0.957, 0.447, 0.714);
pub const S_COLOR: Color = Color::from_rgb(0.220, 0.741, 0.973);
pub const AFTER_COLOR: Color = Color::from_rgb(0.290, 0.871, 0.502);

impl PowerTriangle {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        _state: &(),
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let muted = Color {
            a: 0.62,
            ..theme::SCREEN_TEXT
        };
        frame.fill_text(Text {
            content: "Triangolo delle potenze".into(),
            position: Point::new(10.0, 8.0),
            color: muted,
            size: 11.0.into(),
            font: theme::MONO,
            ..Text::default()
        });
        let qs = [Some(self.q), self.q_after, Some(0.0)];
        let qmax = qs.iter().flatten().fold(0.0f64, |a, q| a.max(*q));
        let qmin = qs.iter().flatten().fold(0.0f64, |a, q| a.min(*q));
        if self.p <= 0.0 && qmax - qmin <= 0.0 {
            frame.fill_text(Text {
                content: self.hint.clone(),
                position: Point::new(10.0, 28.0),
                color: muted,
                size: 11.0.into(),
                font: theme::MONO,
                ..Text::default()
            });
            return;
        }
        let (left, right, top, bottom) = (24.0f32, 96.0f32, 30.0f32, 18.0f32);
        let w = (bounds.width - left - right).max(20.0) as f64;
        let h = (bounds.height - top - bottom).max(20.0) as f64;
        let k = (w / self.p.max(1e-9)).min(h / (qmax - qmin).max(1e-9));
        let o = Point::new(left, top + (qmax * k) as f32);
        let at = |p: f64, q: f64| Point::new(o.x + (p * k) as f32, o.y - (q * k) as f32);
        let a = at(self.p, 0.0);
        let b = at(self.p, self.q);
        let side = |frame: &mut S, p0: Point, p1: Point, c: Color, wd: f32| {
            frame.stroke(
                &Path::line(p0, p1),
                Stroke::default()
                    .with_color(c)
                    .with_width(wd)
                    .with_line_cap(canvas::LineCap::Round),
            );
        };
        frame.fill(
            &Path::new(|pb| {
                pb.move_to(o);
                pb.line_to(a);
                pb.line_to(b);
                pb.close();
            }),
            Color { a: 0.08, ..S_COLOR },
        );
        side(frame, o, a, P_COLOR, 2.4);
        side(frame, a, b, Q_COLOR, 2.4);
        side(frame, o, b, S_COLOR, 2.4);
        let tag = |frame: &mut S, s: String, p: Point, c: Color| {
            frame.fill_text(Text {
                content: s,
                position: p,
                color: c,
                size: 11.0.into(),
                font: theme::MONO,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        tag(
            frame,
            format!("P {}", format_si(self.p, "W")),
            Point::new(o.x + 4.0, o.y + if self.q >= 0.0 { 10.0 } else { -10.0 }),
            P_COLOR,
        );
        tag(
            frame,
            format!("Q {}", format_si(self.q, "var")),
            Point::new(a.x + 6.0, b.y + if self.q >= 0.0 { 4.0 } else { -4.0 }),
            Q_COLOR,
        );
        if let Some(q2) = self.q_after {
            let b2 = at(self.p, q2);
            side(frame, o, b2, AFTER_COLOR, 2.0);
            frame.fill(&Path::circle(b2, 3.0), AFTER_COLOR);
            tag(
                frame,
                format!("Q' {}", format_si(q2, "var")),
                Point::new(b2.x + 6.0, b2.y + if q2 >= 0.0 { -2.0 } else { 10.0 }),
                AFTER_COLOR,
            );
        }
        let mid = Point::new((o.x + b.x) / 2.0, (o.y + b.y) / 2.0);
        tag(
            frame,
            format!("S {}", format_si(self.q.hypot(self.p), "VA")),
            Point::new(mid.x - 70.0, mid.y - 10.0),
            S_COLOR,
        );
    }
}

impl canvas::Program<Message> for PowerTriangle {
    type State = ();

    fn draw(
        &self,
        state: &(),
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

crate::paintable!(PhasorDiagram, DiagramState);
crate::paintable!(PowerTriangle, ());
