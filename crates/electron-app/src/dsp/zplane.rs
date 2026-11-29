//! Il piano z: la circonferenza unitaria, gli zeri (cerchietti) e i poli (croci), con il
//! modulo |H(z)| colorato sullo sfondo. Nel piano Z interattivo poli e zeri si trascinano.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::widget::text::Alignment as A;
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use electron_core::units::format_si;
use electron_dsp::{Complex, Zpk};

use crate::export::Surface;
use crate::{theme, Message};

pub const ZERO_COLOR: Color = Color::from_rgb(0.22, 0.74, 0.97);
pub const POLE_COLOR: Color = Color::from_rgb(0.98, 0.45, 0.45);

/// Cosa fa il mouse nel piano interattivo.
#[derive(Debug, Clone, Copy)]
pub enum ZEvent {
    /// Seleziona la radice (polo?, indice).
    Select(bool, usize),
    /// Sposta la radice nel punto (re, im) del piano.
    Move(bool, usize, f64, f64),
    /// Tasto destro: toglie la radice.
    Remove(bool, usize),
    /// Clic nel vuoto.
    Deselect,
}

/// Un punto trascinabile: polo?, indice della radice, se è il coniugato disegnato.
#[derive(Debug, Clone, Copy)]
pub struct Handle {
    pub pole: bool,
    pub index: usize,
    pub mirror: bool,
    pub z: Complex,
}

pub struct ZPlane {
    pub zeros: Vec<Complex>,
    pub poles: Vec<Complex>,
    /// Se c'è, il modulo di H(z) colora il piano.
    pub heat: Option<Zpk>,
    /// Il raggio oltre il quale converge la trasformata (sistema causale).
    pub roc: Option<f64>,
    pub fs: f64,
    pub header: String,
    pub handles: Vec<Handle>,
    pub selected: Option<(bool, usize)>,
    pub on_event: Option<fn(ZEvent) -> Message>,
}

impl ZPlane {
    pub fn new(zeros: Vec<Complex>, poles: Vec<Complex>, fs: f64) -> ZPlane {
        ZPlane {
            zeros,
            poles,
            heat: None,
            roc: None,
            fs,
            header: String::new(),
            handles: Vec::new(),
            selected: None,
            on_event: None,
        }
    }

    /// Il raggio del piano disegnato: almeno 1,25, abbastanza da vedere tutte le radici.
    fn extent(&self) -> f64 {
        let r = self
            .zeros
            .iter()
            .chain(self.poles.iter())
            .map(|z| z.abs())
            .filter(|r| r.is_finite())
            .fold(0.0, f64::max);
        (r * 1.12).clamp(1.25, 2.6)
    }
}

#[derive(Default)]
pub struct ZState {
    hover: Option<Point>,
    drag: Option<Handle>,
}

struct Geo {
    c: Point,
    scale: f32,
}

impl Geo {
    fn new(bounds: Rectangle, ext: f64) -> Geo {
        let side = (bounds.width.min(bounds.height - 30.0) - 36.0).max(20.0);
        Geo {
            c: Point::new(bounds.width / 2.0, 30.0 + (bounds.height - 30.0) / 2.0),
            scale: side / (2.0 * ext as f32),
        }
    }
    fn to_screen(&self, z: Complex) -> Point {
        Point::new(
            self.c.x + z.re as f32 * self.scale,
            self.c.y - z.im as f32 * self.scale,
        )
    }
    fn to_z(&self, p: Point) -> Complex {
        Complex::new(
            ((p.x - self.c.x) / self.scale) as f64,
            ((self.c.y - p.y) / self.scale) as f64,
        )
    }
}

/// Colore della mappa: dal blu notte (attenua) al giallo (amplifica).
pub(crate) fn heat_color(t: f32) -> Color {
    const STOPS: [(f32, f32, f32); 5] = [
        (0.05, 0.07, 0.16),
        (0.13, 0.20, 0.45),
        (0.13, 0.50, 0.55),
        (0.55, 0.75, 0.30),
        (0.99, 0.85, 0.25),
    ];
    let t = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
    let i = (t.floor() as usize).min(STOPS.len() - 2);
    let f = t - i as f32;
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    Color::from_rgb(
        a.0 + (b.0 - a.0) * f,
        a.1 + (b.1 - a.1) * f,
        a.2 + (b.2 - a.2) * f,
    )
}

impl ZPlane {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        state: &ZState,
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
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.12);
        let grid_strong = Color::from_rgba(0.6, 0.7, 0.8, 0.4);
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
        let ext = self.extent();
        let geo = Geo::new(bounds, ext);
        let side = geo.scale * 2.0 * ext as f32;
        let tl = Point::new(geo.c.x - side / 2.0, geo.c.y - side / 2.0);

        // La mappa di |H(z)|.
        if let Some(h) = &self.heat {
            let n = 64;
            let cell = side / n as f32;
            for i in 0..n {
                for j in 0..n {
                    let p = Point::new(
                        tl.x + (i as f32 + 0.5) * cell,
                        tl.y + (j as f32 + 0.5) * cell,
                    );
                    let v = h.eval(geo.to_z(p)).abs();
                    let d = 20.0 * v.max(1e-12).log10();
                    let t = ((d + 40.0) / 60.0) as f32;
                    frame.fill_rectangle(
                        Point::new(tl.x + i as f32 * cell, tl.y + j as f32 * cell),
                        Size::new(cell + 0.6, cell + 0.6),
                        Color {
                            a: 0.85,
                            ..heat_color(t)
                        },
                    );
                }
            }
        }
        // La regione di convergenza: |z| > r.
        if let Some(r) = self.roc {
            if r > 0.0 && self.heat.is_none() {
                frame.fill_rectangle(
                    tl,
                    Size::new(side, side),
                    Color::from_rgba(0.29, 0.87, 0.5, 0.06),
                );
                frame.fill(&Path::circle(geo.c, r as f32 * geo.scale), theme::SCREEN_BG);
            }
            frame.stroke(
                &Path::circle(geo.c, r as f32 * geo.scale),
                Stroke {
                    line_dash: LineDash {
                        segments: &[4.0, 4.0],
                        offset: 0,
                    },
                    ..Stroke::default()
                        .with_color(Color::from_rgba(0.29, 0.87, 0.5, 0.7))
                        .with_width(1.0)
                },
            );
        }
        // Assi, cerchi e raggi.
        for k in 1..=((ext * 2.0).floor() as i32) {
            let r = k as f32 * 0.5 * geo.scale;
            if (k as f64) * 0.5 <= ext {
                frame.stroke(
                    &Path::circle(geo.c, r),
                    Stroke::default().with_color(grid).with_width(1.0),
                );
            }
        }
        for k in 0..12 {
            let a = std::f32::consts::PI * k as f32 / 6.0;
            frame.stroke(
                &Path::line(
                    geo.c,
                    Point::new(
                        geo.c.x + a.cos() * side / 2.0,
                        geo.c.y - a.sin() * side / 2.0,
                    ),
                ),
                Stroke::default().with_color(grid).with_width(1.0),
            );
        }
        frame.stroke(
            &Path::line(Point::new(tl.x, geo.c.y), Point::new(tl.x + side, geo.c.y)),
            Stroke::default().with_color(grid_strong).with_width(1.0),
        );
        frame.stroke(
            &Path::line(Point::new(geo.c.x, tl.y), Point::new(geo.c.x, tl.y + side)),
            Stroke::default().with_color(grid_strong).with_width(1.0),
        );
        frame.stroke(
            &Path::circle(geo.c, geo.scale),
            Stroke::default()
                .with_color(Color::from_rgba(0.85, 0.9, 1.0, 0.85))
                .with_width(1.6),
        );
        // Le frequenze sulla circonferenza: 0, fs/4, fs/2.
        let r1 = geo.scale + 10.0;
        label(
            frame,
            "0".into(),
            Point::new(geo.c.x + r1, geo.c.y - 8.0),
            muted,
            A::Left,
        );
        label(
            frame,
            format_si(self.fs / 4.0, "Hz"),
            Point::new(geo.c.x + 4.0, geo.c.y - r1),
            muted,
            A::Left,
        );
        label(
            frame,
            format_si(self.fs / 2.0, "Hz"),
            Point::new(geo.c.x - r1, geo.c.y - 8.0),
            muted,
            A::Right,
        );

        // Zeri e poli, con la molteplicità.
        let groups = |v: &[Complex]| {
            let mut g: Vec<(Complex, usize)> = Vec::new();
            for z in v {
                match g.iter_mut().find(|(q, _)| (*q - *z).abs() < 1e-6) {
                    Some(e) => e.1 += 1,
                    None => g.push((*z, 1)),
                }
            }
            g
        };
        let sel = |pole: bool, z: Complex| {
            self.selected.is_some_and(|(sp, si)| {
                sp == pole
                    && self
                        .handles
                        .iter()
                        .any(|h| h.pole == pole && h.index == si && (h.z - z).abs() < 1e-9)
            })
        };
        for (z, m) in groups(&self.zeros) {
            let p = geo.to_screen(z);
            if !bounds.contains(Point::new(p.x + bounds.x, p.y + bounds.y)) {
                continue;
            }
            let s = sel(false, z);
            frame.fill(&Path::circle(p, 5.5), theme::SCREEN_BG);
            frame.stroke(
                &Path::circle(p, 5.5),
                Stroke::default()
                    .with_color(ZERO_COLOR)
                    .with_width(if s { 3.0 } else { 2.0 }),
            );
            if s {
                frame.stroke(
                    &Path::circle(p, 10.0),
                    Stroke::default().with_color(ZERO_COLOR).with_width(1.0),
                );
            }
            if m > 1 {
                label(
                    frame,
                    format!("{m}"),
                    Point::new(p.x + 8.0, p.y - 9.0),
                    ZERO_COLOR,
                    A::Left,
                );
            }
        }
        for (z, m) in groups(&self.poles) {
            let p = geo.to_screen(z);
            let s = sel(true, z);
            let d = 5.0;
            let w = if s { 3.0 } else { 2.2 };
            for (a, b) in [
                (Point::new(p.x - d, p.y - d), Point::new(p.x + d, p.y + d)),
                (Point::new(p.x - d, p.y + d), Point::new(p.x + d, p.y - d)),
            ] {
                frame.stroke(
                    &Path::line(a, b),
                    Stroke::default().with_color(POLE_COLOR).with_width(w),
                );
            }
            if s {
                frame.stroke(
                    &Path::circle(p, 10.0),
                    Stroke::default().with_color(POLE_COLOR).with_width(1.0),
                );
            }
            if m > 1 {
                label(
                    frame,
                    format!("{m}"),
                    Point::new(p.x + 8.0, p.y - 9.0),
                    POLE_COLOR,
                    A::Left,
                );
            }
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

        // Lettura sotto il mouse.
        if let Some(h) = state.hover {
            let z = geo.to_z(h);
            if z.abs() <= ext * 1.05 {
                let ang = z.arg();
                let mut lines = vec![
                    format!(
                        "z = {:.3} {} j{:.3}",
                        z.re,
                        if z.im < 0.0 { "−" } else { "+" },
                        z.im.abs()
                    ),
                    format!("|z| = {:.3}  ∠ {:.1}°", z.abs(), ang.to_degrees()),
                    format!(
                        "f = {}",
                        format_si(ang.abs() / std::f64::consts::TAU * self.fs, "Hz")
                    ),
                ];
                if let Some(hz) = &self.heat {
                    lines.push(format!(
                        "|H| = {:.1} dB",
                        20.0 * hz.eval(z).abs().max(1e-12).log10()
                    ));
                }
                let w =
                    lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.0 + 16.0;
                let hgt = 16.0 * lines.len() as f32 + 8.0;
                let pos = Point::new(
                    if h.x + 14.0 + w < bounds.width {
                        h.x + 14.0
                    } else {
                        h.x - 14.0 - w
                    },
                    (h.y + 14.0).min(bounds.height - hgt - 4.0),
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

impl canvas::Program<Message> for ZPlane {
    type State = ZState;

    fn update(
        &self,
        state: &mut ZState,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let geo = Geo::new(bounds, self.extent());
        let near = |p: Point| {
            self.handles
                .iter()
                .map(|h| (h, geo.to_screen(h.z).distance(p)))
                .filter(|(_, d)| *d < 10.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(h, _)| *h)
        };
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hover = cursor.position_in(bounds);
                if let (Some(h), Some(p), Some(on)) = (state.drag, state.hover, self.on_event) {
                    let mut z = geo.to_z(p);
                    if h.mirror {
                        z = z.conj();
                    }
                    // Piccola calamita verso l'asse reale e la circonferenza.
                    if z.im.abs() < 0.02 {
                        z.im = 0.0;
                    }
                    if (z.abs() - 1.0).abs() < 0.015 && z.abs() > 0.0 {
                        z = z.scale(1.0 / z.abs());
                    }
                    return Some(
                        Action::publish(on(ZEvent::Move(h.pole, h.index, z.re, z.im)))
                            .and_capture(),
                    );
                }
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hover = None;
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let on = self.on_event?;
                let p = cursor.position_in(bounds)?;
                match near(p) {
                    Some(h) => {
                        state.drag = Some(h);
                        Some(Action::publish(on(ZEvent::Select(h.pole, h.index))).and_capture())
                    }
                    None => Some(Action::publish(on(ZEvent::Deselect))),
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let on = self.on_event?;
                let h = near(cursor.position_in(bounds)?)?;
                Some(Action::publish(on(ZEvent::Remove(h.pole, h.index))).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag.take().map(|_| Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &ZState,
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

crate::paintable!(ZPlane, ZState);
