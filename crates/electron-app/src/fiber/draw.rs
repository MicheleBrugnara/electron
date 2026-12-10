//! I disegni della fibra: la fibra vista di fianco con i raggi (o il modo unico) e in
//! sezione in scala con il mantello da 125 µm; gli impulsi che si allargano e si
//! sovrappongono (interferenza tra simboli).

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::text::Alignment as A;
use iced::{Color, Font, Point, Rectangle, Renderer, Size, Theme};

use crate::export::Surface;
use crate::{theme, Message};

fn txt<S: Surface>(f: &mut S, s: &str, p: Point, c: Color, size: f32, font: Font, ax: A) {
    f.fill_text(Text {
        content: s.to_string(),
        position: p,
        color: c,
        size: size.into(),
        font,
        align_x: ax,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

fn stroke(c: Color, w: f32) -> Stroke<'static> {
    Stroke::default().with_color(c).with_width(w)
}

const CORE: Color = Color::from_rgb(0.45, 0.75, 1.0);
const CLAD: Color = Color::from_rgb(0.62, 0.68, 0.78);
const LIGHT: Color = Color::from_rgb(1.0, 0.45, 0.35);

/// La fibra di fianco e in sezione.
pub struct FiberView {
    pub core_um: f64,
    pub graded: bool,
    /// Monomodale alla lunghezza d'onda scelta.
    pub single: bool,
    /// Diametro del campo modale (µm), per la monomodale.
    pub mfd_um: f64,
    /// Semiangolo d'accettazione (gradi).
    pub accept_deg: f64,
    pub header: String,
    pub notes: Vec<String>,
}

impl FiberView {
    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let t = theme::tokens(theme);
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        txt(
            f,
            &self.header,
            Point::new(14.0, 16.0),
            t.text_2,
            12.0,
            theme::SANS_MEDIUM,
            A::Left,
        );
        for (i, n) in self.notes.iter().enumerate() {
            txt(
                f,
                n,
                Point::new(
                    14.0,
                    bounds.height - 14.0 - 16.0 * (self.notes.len() - 1 - i) as f32,
                ),
                t.text,
                12.0,
                theme::MONO,
                A::Left,
            );
        }
        let dim = t.text_2;
        // Sezione a sinistra, in scala: mantello 125 µm.
        let r_clad = ((bounds.height - 90.0) / 2.0).clamp(30.0, 110.0);
        let c = Point::new(30.0 + r_clad, bounds.height / 2.0);
        let k = r_clad / 62.5;
        let r_core = (self.core_um as f32 / 2.0 * k).max(2.0);
        f.fill(&Path::circle(c, r_clad), Color { a: 0.35, ..CLAD });
        f.stroke(&Path::circle(c, r_clad), stroke(CLAD, 1.0));
        f.fill(&Path::circle(c, r_core), Color { a: 0.8, ..CORE });
        if self.single {
            // Il campo del modo esce dal nucleo: MFD > nucleo.
            let r_mfd = self.mfd_um as f32 / 2.0 * k;
            f.stroke(&Path::circle(c, r_mfd), stroke(LIGHT, 1.2));
        }
        txt(
            f,
            "125 µm",
            Point::new(c.x, c.y + r_clad + 12.0),
            dim,
            11.0,
            theme::MONO,
            A::Center,
        );
        txt(
            f,
            &format!("nucleo {} µm", crate::power::num(self.core_um, 1)),
            Point::new(c.x, c.y - r_clad - 12.0),
            dim,
            11.0,
            theme::MONO,
            A::Center,
        );
        // Vista di fianco a destra.
        let x0 = c.x + r_clad + 50.0;
        let x1 = bounds.width - 30.0;
        if x1 - x0 < 100.0 {
            return;
        }
        let h_clad = (r_clad * 1.4).min(bounds.height / 2.0 - 34.0);
        let h_core = (self.core_um as f32 / 125.0 * h_clad).max(3.0);
        let yc = c.y;
        f.fill_rectangle(
            Point::new(x0, yc - h_clad),
            Size::new(x1 - x0, 2.0 * h_clad),
            Color { a: 0.25, ..CLAD },
        );
        f.fill_rectangle(
            Point::new(x0, yc - h_core),
            Size::new(x1 - x0, 2.0 * h_core),
            Color { a: 0.55, ..CORE },
        );
        if self.single {
            // Un solo modo: il fascio dritto con il profilo gaussiano disegnato a sinistra.
            let w = self.mfd_um as f32 / 125.0 * h_clad;
            for i in 0..5 {
                let a = 0.55 - i as f32 * 0.1;
                let half = w * (0.25 + i as f32 * 0.2);
                f.fill_rectangle(
                    Point::new(x0, yc - half),
                    Size::new(x1 - x0, 2.0 * half),
                    Color {
                        a: a * 0.35,
                        ..LIGHT
                    },
                );
            }
            let prof = Path::new(|p| {
                for j in 0..=40 {
                    let y = -1.6 + 3.2 * j as f32 / 40.0;
                    let e = (-(y * y) * 2.0).exp();
                    let pt = Point::new(x0 + 12.0 + e * 40.0, yc + y * w);
                    if j == 0 {
                        p.move_to(pt);
                    } else {
                        p.line_to(pt);
                    }
                }
            });
            f.stroke(&prof, stroke(LIGHT, 1.5));
            txt(
                f,
                "un solo modo: tutta la luce fa la stessa strada",
                Point::new((x0 + x1) / 2.0, yc + h_clad + 16.0),
                dim,
                11.0,
                theme::SANS,
                A::Center,
            );
        } else {
            // Più modi: raggi con angoli diversi; a indice graduale si curvano.
            let angles = [0.25f32, 0.5, 0.8, 1.0];
            for (i, a) in angles.iter().enumerate() {
                let col = Color {
                    a: 0.9 - i as f32 * 0.15,
                    ..LIGHT
                };
                let amp = h_core * 0.92 * (if self.graded { a.sqrt() } else { 1.0 });
                // Periodo: più l'angolo è grande più il raggio rimbalza spesso.
                let period = (x1 - x0) / (1.5 + a * 4.0);
                let path = Path::new(|p| {
                    let n = 300;
                    for j in 0..=n {
                        let x = x0 + (x1 - x0) * j as f32 / n as f32;
                        let ph = (x - x0) / period * std::f32::consts::TAU;
                        let y = if self.graded {
                            ph.sin()
                        } else {
                            // Zig-zag: rimbalzi netti sul mantello.
                            let u = (ph / std::f32::consts::TAU).rem_euclid(1.0);
                            if u < 0.25 {
                                4.0 * u
                            } else if u < 0.75 {
                                2.0 - 4.0 * u
                            } else {
                                4.0 * u - 4.0
                            }
                        };
                        let pt = Point::new(x, yc - y * amp);
                        if j == 0 {
                            p.move_to(pt);
                        } else {
                            p.line_to(pt);
                        }
                    }
                });
                f.stroke(&path, stroke(col, 1.3));
            }
            txt(
                f,
                if self.graded {
                    "molti modi; con l'indice graduale i raggi lunghi corrono più veloci"
                } else {
                    "molti modi: i raggi inclinati fanno più strada e arrivano dopo"
                },
                Point::new((x0 + x1) / 2.0, yc + h_clad + 16.0),
                dim,
                11.0,
                theme::SANS,
                A::Center,
            );
        }
        // Il cono d'accettazione all'ingresso.
        let a = (self.accept_deg as f32).to_radians().min(1.2);
        let len = 40.0;
        for s in [-1.0f32, 1.0] {
            f.stroke(
                &Path::line(
                    Point::new(x0, yc),
                    Point::new(x0 - len * a.cos(), yc + s * len * a.sin()),
                ),
                stroke(Color { a: 0.7, ..dim }, 1.0),
            );
        }
        txt(
            f,
            &format!("±{}°", crate::power::num(self.accept_deg, 1)),
            Point::new(x0 - 14.0, yc - len * a.sin() - 10.0),
            dim,
            11.0,
            theme::MONO,
            A::Right,
        );
    }
}

impl canvas::Program<Message> for FiberView {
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

crate::paintable!(FiberView, ());

/// Gli impulsi di una sequenza di bit, all'ingresso e dopo la fibra.
pub struct Pulses {
    pub bits: Vec<bool>,
    /// Allargamento RMS dopo la fibra, in tempi di bit.
    pub sigma_bits: f64,
    pub header: String,
}

impl Pulses {
    /// La forma d'onda: somma di gaussiane centrate sui bit a 1.
    fn wave(&self, sigma: f64, x: f64) -> f64 {
        self.bits
            .iter()
            .enumerate()
            .filter(|(_, b)| **b)
            .map(|(i, _)| {
                let d = x - (i as f64 + 0.5);
                (-(d * d) / (2.0 * sigma * sigma)).exp()
            })
            .sum()
    }

    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        f.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let fg = theme::SCREEN_TEXT;
        txt(
            f,
            &self.header,
            Point::new(14.0, 16.0),
            fg,
            12.0,
            theme::MONO,
            A::Left,
        );
        let n = self.bits.len() as f64;
        let left = 40.0;
        let right = bounds.width - 20.0;
        let lanes = [(0.2f64, "all'ingresso"), (self.sigma_bits, "all'arrivo")];
        let lane_h = (bounds.height - 50.0) / 2.0;
        for (k, (sigma_raw, label)) in lanes.iter().enumerate() {
            // Un impulso ideale ha già una sua larghezza (σ0 = 0,2 T).
            let sigma = (0.2f64 * 0.2 + sigma_raw * sigma_raw).sqrt();
            let top = 36.0 + k as f32 * lane_h;
            let base = top + lane_h - 18.0;
            let amp = lane_h - 40.0;
            // La soglia di decisione e i confini dei bit.
            for i in 0..=self.bits.len() {
                let x = left + (right - left) * i as f32 / n as f32;
                f.stroke(
                    &Path::line(Point::new(x, top + 8.0), Point::new(x, base)),
                    stroke(Color { a: 0.12, ..fg }, 1.0),
                );
            }
            // Il valore di picco con questo σ, per normalizzare.
            let peak = 1.0;
            let thr = base - amp * 0.5;
            f.stroke(
                &Path::line(Point::new(left, thr), Point::new(right, thr)),
                stroke(Color { a: 0.3, ..fg }, 1.0),
            );
            let col = if k == 0 {
                theme::CHANNELS[1]
            } else {
                theme::CHANNELS[0]
            };
            let path = Path::new(|p| {
                let m = 400;
                for j in 0..=m {
                    let x = n * j as f64 / m as f64;
                    let y = (self.wave(sigma, x) / peak).min(1.6);
                    let pt = Point::new(
                        left + (right - left) * (x / n) as f32,
                        base - amp * (y as f32 / 1.2),
                    );
                    if j == 0 {
                        p.move_to(pt);
                    } else {
                        p.line_to(pt);
                    }
                }
            });
            f.stroke(&path, stroke(col, 2.0));
            txt(
                f,
                label,
                Point::new(left, top + 4.0),
                col,
                11.0,
                theme::SANS_MEDIUM,
                A::Left,
            );
            // I bit sotto.
            for (i, b) in self.bits.iter().enumerate() {
                let x = left + (right - left) * (i as f32 + 0.5) / n as f32;
                // Il campione al centro del bit: sopra o sotto la soglia?
                let v = self.wave(sigma, i as f64 + 0.5) / 1.2;
                let wrong = (v > 0.5) != *b;
                txt(
                    f,
                    if *b { "1" } else { "0" },
                    Point::new(x, base + 10.0),
                    if k == 1 && wrong {
                        Color::from_rgb(0.98, 0.4, 0.4)
                    } else {
                        Color { a: 0.7, ..fg }
                    },
                    11.0,
                    theme::MONO,
                    A::Center,
                );
            }
        }
    }
}

impl canvas::Program<Message> for Pulses {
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

crate::paintable!(Pulses, ());

/// I colori delle fibre secondo TIA-598 (1 blu, 2 arancione, 3 verde, ...).
const TIA598: [Color; 12] = [
    Color::from_rgb(0.20, 0.45, 0.95),
    Color::from_rgb(1.00, 0.55, 0.10),
    Color::from_rgb(0.20, 0.70, 0.30),
    Color::from_rgb(0.55, 0.35, 0.20),
    Color::from_rgb(0.50, 0.55, 0.60),
    Color::from_rgb(0.95, 0.95, 0.95),
    Color::from_rgb(0.90, 0.20, 0.20),
    Color::from_rgb(0.10, 0.10, 0.10),
    Color::from_rgb(0.95, 0.85, 0.15),
    Color::from_rgb(0.55, 0.30, 0.80),
    Color::from_rgb(0.95, 0.60, 0.70),
    Color::from_rgb(0.30, 0.80, 0.80),
];

/// Il tubo in sezione con il cavo di energia e il cavo ottico, e il cavo ottico
/// ingrandito con le fibre colorate.
pub struct ConduitView {
    /// Diametro interno del tubo (mm), 0 se non c'è.
    pub conduit_mm: f64,
    /// Cavo di energia già nel tubo (mm), 0 se nessuno.
    pub other_mm: f64,
    pub cable_mm: f64,
    pub fibers: u32,
    pub used: u32,
    pub dielectric: bool,
    pub header: String,
    pub notes: Vec<String>,
}

impl ConduitView {
    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let t = theme::tokens(theme);
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        txt(
            f,
            &self.header,
            Point::new(14.0, 16.0),
            t.text_2,
            12.0,
            theme::SANS_MEDIUM,
            A::Left,
        );
        for (i, n) in self.notes.iter().enumerate() {
            txt(
                f,
                n,
                Point::new(
                    14.0,
                    bounds.height - 14.0 - 16.0 * (self.notes.len() - 1 - i) as f32,
                ),
                t.text,
                12.0,
                theme::MONO,
                A::Left,
            );
        }
        let dim = t.text_2;
        let top = 40.0;
        let bottom = bounds.height - 24.0 - 16.0 * self.notes.len() as f32;
        let h = (bottom - top).max(60.0);
        let cy = top + h / 2.0;
        let jacket = Color::from_rgb(0.12, 0.12, 0.13);
        let fiber_jacket = if self.dielectric {
            jacket
        } else {
            Color::from_rgb(0.35, 0.36, 0.38)
        };
        // A sinistra il tubo, in scala.
        let mut x_detail = 30.0;
        if self.conduit_mm > 0.0 {
            let r = (h / 2.0 - 14.0).clamp(30.0, 130.0);
            let c = Point::new(30.0 + r, cy);
            let k = r / (self.conduit_mm as f32 / 2.0);
            f.fill(&Path::circle(c, r + 2.5), t.surface);
            f.stroke(
                &Path::circle(c, r + 2.5),
                stroke(Color::from_rgb(0.85, 0.30, 0.20), 5.0),
            );
            // I cavi appoggiati sul fondo del tubo, uno accanto all'altro.
            let rp = self.other_mm as f32 / 2.0 * k;
            let rf = self.cable_mm as f32 / 2.0 * k;
            let yb = c.y + r;
            if rp > 0.0 {
                let pc = Point::new(c.x - rp * 0.55, yb - rp - 1.0);
                f.fill(&Path::circle(pc, rp), jacket);
                let rc = rp * 0.42;
                let cols = [
                    Color::from_rgb(0.55, 0.35, 0.20),
                    Color::from_rgb(0.20, 0.45, 0.95),
                    Color::from_rgb(0.30, 0.70, 0.30),
                ];
                for (i, col) in cols.iter().enumerate() {
                    let a = std::f32::consts::TAU * i as f32 / 3.0 - std::f32::consts::FRAC_PI_2;
                    let p = Point::new(pc.x + rp * 0.45 * a.cos(), pc.y + rp * 0.45 * a.sin());
                    f.fill(&Path::circle(p, rc), Color::from_rgb(0.80, 0.50, 0.25));
                    f.stroke(&Path::circle(p, rc), stroke(*col, 2.0));
                }
                txt(
                    f,
                    "linea 230 V",
                    Point::new(pc.x, pc.y - rp - 10.0),
                    dim,
                    11.0,
                    theme::SANS_MEDIUM,
                    A::Center,
                );
                // Il cavo ottico rotola accanto a quello di energia.
                let d = rp + rf;
                let dy = (yb - rf - 1.0) - pc.y;
                let dx = (d * d - dy * dy).max(0.0).sqrt();
                let fc = Point::new(pc.x + dx, yb - rf - 1.0);
                f.fill(&Path::circle(fc, rf.max(2.0)), fiber_jacket);
                f.stroke(&Path::circle(fc, rf.max(2.0)), stroke(t.accent, 1.5));
                txt(
                    f,
                    "fibra",
                    Point::new(fc.x + rf + 6.0, fc.y - rf - 8.0),
                    t.accent,
                    11.0,
                    theme::SANS_MEDIUM,
                    A::Left,
                );
            } else {
                let fc = Point::new(c.x, yb - rf - 1.0);
                f.fill(&Path::circle(fc, rf.max(2.0)), fiber_jacket);
                f.stroke(&Path::circle(fc, rf.max(2.0)), stroke(t.accent, 1.5));
            }
            txt(
                f,
                &format!("tubo Ø {} mm", crate::power::num(self.conduit_mm, 0)),
                Point::new(c.x, c.y - r - 14.0),
                dim,
                11.0,
                theme::MONO,
                A::Center,
            );
            x_detail = c.x + r + 60.0;
        }
        // A destra il cavo ottico ingrandito.
        let room = bounds.width - x_detail - 30.0;
        if room < 320.0 {
            return;
        }
        let r = (h / 2.0 - 14.0)
            .min((room - 260.0) / 2.0)
            .clamp(30.0, 120.0);
        let c = Point::new(x_detail + r, cy);
        f.fill(&Path::circle(c, r), fiber_jacket);
        let r_arm = r * 0.86;
        if self.dielectric {
            // Filati di vetro antiroditore.
            for i in 0..48 {
                let a = std::f32::consts::TAU * i as f32 / 48.0;
                let p = Point::new(c.x + r_arm * a.cos(), c.y + r_arm * a.sin());
                f.fill(
                    &Path::circle(p, r * 0.05),
                    Color::from_rgb(0.92, 0.88, 0.70),
                );
            }
        } else {
            f.stroke(
                &Path::circle(c, r_arm),
                stroke(Color::from_rgb(0.75, 0.77, 0.80), r * 0.07),
            );
        }
        let r_tube = r * 0.62;
        f.fill(&Path::circle(c, r_tube), Color::from_rgb(0.95, 0.95, 0.90));
        f.stroke(
            &Path::circle(c, r_tube),
            stroke(Color::from_rgb(0.2, 0.2, 0.2), 1.5),
        );
        let n = self.fibers.clamp(1, 24);
        let rf = (r_tube * 0.16).min(r_tube * 2.4 / n as f32).max(2.5);
        for i in 0..n {
            let ring = if n <= 8 {
                0.55
            } else if i < 8 {
                0.62
            } else {
                0.28
            };
            let (k, m) = if n <= 8 || i < 8 {
                (i, n.min(8))
            } else {
                (i - 8, n - 8)
            };
            let a = std::f32::consts::TAU * k as f32 / m as f32 - std::f32::consts::FRAC_PI_2;
            let p = Point::new(c.x + r_tube * ring * a.cos(), c.y + r_tube * ring * a.sin());
            let col = TIA598[(i % 12) as usize];
            f.fill(&Path::circle(p, rf), col);
            f.stroke(
                &Path::circle(p, rf),
                stroke(
                    if i < self.used {
                        t.accent
                    } else {
                        Color::from_rgb(0.3, 0.3, 0.3)
                    },
                    if i < self.used { 2.5 } else { 0.8 },
                ),
            );
        }
        let lx = c.x + r + 24.0;
        let lines = [
            (
                format!("{} fibre in un tubetto con gel", self.fibers),
                t.text,
            ),
            (format!("{} usate (bordo evidenziato)", self.used), t.accent),
            (
                format!("{} di scorta", self.fibers.saturating_sub(self.used)),
                t.text_2,
            ),
            (
                if self.dielectric {
                    "filati di vetro antiroditore".to_string()
                } else {
                    "armatura in acciaio corrugato".to_string()
                },
                t.text_2,
            ),
            (
                format!("Ø {} mm", crate::power::num(self.cable_mm, 1)),
                t.text_2,
            ),
        ];
        for (i, (s, col)) in lines.iter().enumerate() {
            txt(
                f,
                s,
                Point::new(lx, cy - 40.0 + 20.0 * i as f32),
                *col,
                12.0,
                theme::SANS_MEDIUM,
                A::Left,
            );
        }
    }
}

impl canvas::Program<Message> for ConduitView {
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

crate::paintable!(ConduitView, ());

/// I due capi del collegamento: la casa con il media converter, la fibra e il quadretto
/// al capo remoto con l'alimentatore, lo switch PoE e i servizi.
pub struct SiteSketch {
    pub near: Vec<String>,
    pub link: String,
    pub far: Vec<String>,
    pub psu: Option<String>,
    pub mains: String,
    /// I servizi: nome e potenza di classe (W).
    pub services: Vec<(String, String)>,
    pub header: String,
}

impl SiteSketch {
    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let t = theme::tokens(theme);
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        txt(
            f,
            &self.header,
            Point::new(14.0, 16.0),
            t.text_2,
            12.0,
            theme::SANS_MEDIUM,
            A::Left,
        );
        let w = bounds.width;
        let cy = (bounds.height / 2.0).max(120.0);
        let bw = (w * 0.22).clamp(170.0, 240.0);
        let block = |f: &mut S, x: f32, y: f32, lines: &[String], accent: bool| {
            let bh = 22.0 + 18.0 * lines.len() as f32;
            let p = Point::new(x, y - bh / 2.0);
            f.fill_rectangle(p, Size::new(bw, bh), t.surface);
            f.stroke_rectangle(
                p,
                Size::new(bw, bh),
                stroke(if accent { t.accent } else { t.border_strong }, 1.5),
            );
            for (i, s) in lines.iter().enumerate() {
                txt(
                    f,
                    s,
                    Point::new(x + 10.0, p.y + 20.0 + 18.0 * i as f32),
                    if i == 0 { t.text } else { t.text_2 },
                    if i == 0 { 12.5 } else { 11.0 },
                    if i == 0 {
                        theme::SANS_SEMIBOLD
                    } else {
                        theme::SANS_MEDIUM
                    },
                    A::Left,
                );
            }
            bh
        };
        // Capo vicino.
        let x0 = 24.0;
        block(f, x0, cy, &self.near, false);
        // Quadretto remoto.
        let box_x = x0 + bw + (w * 0.14).max(110.0);
        let far_x = box_x + 20.0;
        let has_services = !self.services.is_empty();
        let box_w = bw + 40.0;
        let box_top = (cy - 100.0).max(36.0);
        let box_bottom = (cy + 200.0).min(bounds.height - 12.0);
        if self.psu.is_some() {
            let dash = Stroke {
                line_dash: canvas::LineDash {
                    segments: &[6.0, 4.0],
                    offset: 0,
                },
                ..stroke(t.text_3, 1.2)
            };
            f.stroke(
                &Path::rectangle(
                    Point::new(box_x, box_top),
                    Size::new(box_w, box_bottom - box_top),
                ),
                dash,
            );
            txt(
                f,
                "quadretto IP66 al capo remoto",
                Point::new(box_x + 8.0, box_top + 12.0),
                t.text_3,
                11.0,
                theme::SANS_MEDIUM,
                A::Left,
            );
        }
        block(f, far_x, cy, &self.far, true);
        // La fibra.
        let fx0 = x0 + bw;
        let fx1 = far_x;
        f.stroke(
            &Path::line(Point::new(fx0, cy), Point::new(fx1, cy)),
            stroke(Color::from_rgb(0.95, 0.80, 0.15), 4.0),
        );
        for (i, part) in self.link.splitn(2, " · ").enumerate() {
            txt(
                f,
                part,
                Point::new((fx0 + fx1) / 2.0, cy + if i == 0 { -14.0 } else { 14.0 }),
                if i == 0 { t.text } else { t.text_2 },
                12.0,
                theme::SANS_MEDIUM,
                A::Center,
            );
        }
        // Alimentatore sotto lo switch.
        if let Some(psu) = &self.psu {
            let py = (cy + 110.0).min(box_bottom - 40.0);
            block(f, far_x, py, &[psu.clone(), "48 V → 53 V".into()], false);
            let sw_bottom = cy + (22.0 + 18.0 * self.far.len() as f32) / 2.0;
            let mid = far_x + bw / 2.0;
            f.stroke(
                &Path::line(Point::new(mid, py - 31.0), Point::new(mid, sw_bottom)),
                stroke(t.danger, 2.0),
            );
            txt(
                f,
                &self.mains,
                Point::new(far_x, py + 46.0),
                t.danger,
                11.0,
                theme::SANS_MEDIUM,
                A::Left,
            );
        }
        // I servizi a destra.
        if has_services {
            let sx = box_x + box_w + 30.0;
            let n = self.services.len() as f32;
            let gap = 44.0;
            let y0 = cy - gap * (n - 1.0) / 2.0;
            for (i, (name, watt)) in self.services.iter().enumerate() {
                let y = y0 + gap * i as f32;
                f.stroke(
                    &Path::line(Point::new(far_x + bw, cy), Point::new(sx, y)),
                    stroke(t.accent, 1.5),
                );
                f.fill(&Path::circle(Point::new(sx, y), 4.0), t.accent);
                txt(
                    f,
                    name,
                    Point::new(sx + 10.0, y - 7.0),
                    t.text,
                    12.0,
                    theme::SANS_MEDIUM,
                    A::Left,
                );
                txt(
                    f,
                    watt,
                    Point::new(sx + 10.0, y + 9.0),
                    t.text_2,
                    11.0,
                    theme::MONO,
                    A::Left,
                );
            }
        }
    }
}

impl canvas::Program<Message> for SiteSketch {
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

crate::paintable!(SiteSketch, ());
