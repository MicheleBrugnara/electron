//! I disegni delle linee: la sezione del cavo (coassiale, bifilare, microstriscia, cavo a
//! quattro coppie) con le quote e le linee del campo elettrico, e lo schizzo del
//! collegamento sorgente → cavo → carico.

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke, Text};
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

fn dashed(c: Color, w: f32) -> Stroke<'static> {
    Stroke {
        line_dash: LineDash {
            segments: &[3.0, 3.0],
            offset: 0,
        },
        ..stroke(c, w)
    }
}

fn ink(theme: &Theme, c: Color) -> Color {
    if theme.extended_palette().is_dark {
        c
    } else {
        Color::from_rgb(c.r * 0.7, c.g * 0.7, c.b * 0.7)
    }
}

pub const COPPER: Color = Color::from_rgb(0.85, 0.55, 0.3);
pub const DIELECTRIC: Color = Color::from_rgb(0.55, 0.75, 0.95);
pub const JACKET: Color = Color::from_rgb(0.35, 0.37, 0.42);
pub const FIELD: Color = Color::from_rgb(0.98, 0.8, 0.25);

/// La forma della sezione, con le misure in metri.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Conduttore interno, diametro interno dello schermo, diametro esterno.
    Coax { d_in: f64, d_out: f64, od: f64 },
    /// Interasse e diametro dei fili.
    Twin { s: f64, d: f64 },
    /// Larghezza della pista, spessore del substrato.
    Microstrip { w: f64, h: f64 },
    /// Cavo dati a quattro coppie; `shielded` con il foglio su ogni coppia.
    Pairs { od: f64, shielded: bool },
}

/// La sezione di una linea con le quote.
pub struct CrossSection {
    pub shape: Shape,
    pub header: String,
    /// Righe di testo in basso a sinistra (Z0, εr, ...).
    pub notes: Vec<String>,
}

fn mm(v: f64) -> String {
    let mmv = v * 1e3;
    let d = if mmv >= 10.0 {
        1
    } else if mmv >= 1.0 {
        2
    } else {
        3
    };
    format!("{} mm", crate::power::num(mmv, d))
}

impl CrossSection {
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
        let c = Point::new(bounds.width / 2.0, bounds.height / 2.0 + 4.0);
        let room = (bounds.height - 70.0).min(bounds.width * 0.5).max(40.0);
        let dim = ink(theme, t.text_2);
        let cu = ink(theme, COPPER);
        let field = ink(theme, FIELD);
        match self.shape {
            Shape::Coax { d_in, d_out, od } => {
                let k = room as f64 / od.max(d_out * 1.05);
                let r_in = (d_in * k / 2.0) as f32;
                let r_out = (d_out * k / 2.0) as f32;
                let r_od = (od * k / 2.0) as f32;
                f.fill(&Path::circle(c, r_od), JACKET);
                f.fill(&Path::circle(c, r_out + 3.0), cu);
                f.fill(
                    &Path::circle(c, r_out),
                    Color {
                        a: 0.85,
                        ..ink(theme, DIELECTRIC)
                    },
                );
                // Il campo elettrico: radiale, dal centro allo schermo.
                for i in 0..16 {
                    let a = i as f32 * std::f32::consts::TAU / 16.0;
                    let (s, co) = a.sin_cos();
                    f.stroke(
                        &Path::line(
                            Point::new(c.x + co * (r_in + 2.0), c.y + s * (r_in + 2.0)),
                            Point::new(c.x + co * (r_out - 2.0), c.y + s * (r_out - 2.0)),
                        ),
                        stroke(Color { a: 0.7, ..field }, 1.0),
                    );
                }
                f.fill(&Path::circle(c, r_in.max(1.5)), cu);
                // Quote a destra.
                let x = c.x + r_od + 24.0;
                for (r, label) in [
                    (r_in, format!("d = {}", mm(d_in))),
                    (r_out, format!("D = {}", mm(d_out))),
                    (r_od, format!("esterno {}", mm(od))),
                ] {
                    f.stroke(
                        &Path::line(Point::new(c.x, c.y - r), Point::new(x - 4.0, c.y - r)),
                        dashed(Color { a: 0.5, ..dim }, 1.0),
                    );
                    txt(
                        f,
                        &label,
                        Point::new(x, c.y - r),
                        dim,
                        11.0,
                        theme::MONO,
                        A::Left,
                    );
                }
                txt(
                    f,
                    "campo E radiale",
                    Point::new(c.x - r_od - 12.0, c.y),
                    field,
                    11.0,
                    theme::SANS,
                    A::Right,
                );
            }
            Shape::Twin { s, d } => {
                let k = room as f64 * 1.4 / (s + d);
                let r = ((d * k) / 2.0).max(2.0) as f32;
                let half = (s * k / 2.0) as f32;
                let a = Point::new(c.x - half, c.y);
                let b = Point::new(c.x + half, c.y);
                // Il campo: archi da un filo all'altro.
                for i in 1..=4 {
                    let h = i as f32 * half * 0.35;
                    for sign in [-1.0f32, 1.0] {
                        let p = Path::new(|p| {
                            p.move_to(Point::new(a.x + r, a.y));
                            p.quadratic_curve_to(
                                Point::new(c.x, c.y + sign * h * 2.0),
                                Point::new(b.x - r, b.y),
                            );
                        });
                        f.stroke(&p, stroke(Color { a: 0.6, ..field }, 1.0));
                    }
                }
                f.stroke(&Path::line(a, b), stroke(Color { a: 0.8, ..field }, 1.0));
                f.fill(&Path::circle(a, r), cu);
                f.fill(&Path::circle(b, r), cu);
                let y = c.y + r + 26.0;
                f.stroke(
                    &Path::line(Point::new(a.x, y), Point::new(b.x, y)),
                    stroke(dim, 1.0),
                );
                txt(
                    f,
                    &format!("s = {}", mm(s)),
                    Point::new(c.x, y + 12.0),
                    dim,
                    11.0,
                    theme::MONO,
                    A::Center,
                );
                txt(
                    f,
                    &format!("d = {}", mm(d)),
                    Point::new(b.x + r + 8.0, b.y),
                    dim,
                    11.0,
                    theme::MONO,
                    A::Left,
                );
            }
            Shape::Microstrip { w, h } => {
                let total = (w * 4.0).max(h * 6.0);
                let k = (bounds.width as f64 * 0.6) / total;
                let k = k.min(room as f64 * 0.5 / h);
                let sub_w = (total * k) as f32;
                let sub_h = (h * k) as f32;
                let tw = (w * k) as f32;
                let left = c.x - sub_w / 2.0;
                let top = c.y - sub_h / 2.0;
                f.fill_rectangle(
                    Point::new(left, top),
                    Size::new(sub_w, sub_h),
                    Color {
                        a: 0.55,
                        ..Color::from_rgb(0.45, 0.6, 0.35)
                    },
                );
                // Il piano di massa e la pista.
                f.fill_rectangle(Point::new(left, top + sub_h), Size::new(sub_w, 4.0), cu);
                f.fill_rectangle(
                    Point::new(c.x - tw / 2.0, top - 4.0),
                    Size::new(tw, 4.0),
                    cu,
                );
                // Il campo: dalla pista verso massa, con le linee di bordo nell'aria.
                for i in 0..7 {
                    let x = c.x - tw / 2.0 + tw * i as f32 / 6.0;
                    f.stroke(
                        &Path::line(Point::new(x, top), Point::new(x, top + sub_h)),
                        stroke(Color { a: 0.6, ..field }, 1.0),
                    );
                }
                for sign in [-1.0f32, 1.0] {
                    for j in 1..=3 {
                        let e = j as f32 * sub_h * 0.5;
                        let start = Point::new(c.x + sign * tw / 2.0, top - 2.0);
                        let p = Path::new(|p| {
                            p.move_to(start);
                            p.quadratic_curve_to(
                                Point::new(start.x + sign * e * 1.3, top - e * 0.9),
                                Point::new(start.x + sign * e * 1.6, top + sub_h),
                            );
                        });
                        f.stroke(&p, stroke(Color { a: 0.45, ..field }, 1.0));
                    }
                }
                txt(
                    f,
                    &format!("w = {}", mm(w)),
                    Point::new(c.x, top - 16.0),
                    dim,
                    11.0,
                    theme::MONO,
                    A::Center,
                );
                txt(
                    f,
                    &format!("h = {}", mm(h)),
                    Point::new(left + sub_w + 10.0, c.y),
                    dim,
                    11.0,
                    theme::MONO,
                    A::Left,
                );
                txt(
                    f,
                    "piano di massa",
                    Point::new(c.x, top + sub_h + 16.0),
                    dim,
                    11.0,
                    theme::SANS,
                    A::Center,
                );
            }
            Shape::Pairs { od, shielded } => {
                let r_od = room / 2.0;
                f.fill(&Path::circle(c, r_od), JACKET);
                let colors = [
                    Color::from_rgb(0.3, 0.55, 0.95),
                    Color::from_rgb(0.98, 0.6, 0.2),
                    Color::from_rgb(0.3, 0.75, 0.4),
                    Color::from_rgb(0.6, 0.42, 0.3),
                ];
                let rp = r_od * 0.5;
                for (i, col) in colors.iter().enumerate() {
                    let a = std::f32::consts::FRAC_PI_4 + i as f32 * std::f32::consts::FRAC_PI_2;
                    let pc = Point::new(c.x + a.cos() * rp, c.y + a.sin() * rp);
                    let rw = r_od * 0.12;
                    if shielded {
                        f.stroke(&Path::circle(pc, rw * 2.15), stroke(cu, 1.5));
                    }
                    for (k, white) in [(-1.0f32, false), (1.0, true)] {
                        let wc = Point::new(pc.x + k * rw, pc.y);
                        f.fill(
                            &Path::circle(wc, rw * 0.95),
                            if white {
                                Color::from_rgb(0.93, 0.93, 0.93)
                            } else {
                                *col
                            },
                        );
                        f.fill(&Path::circle(wc, rw * 0.45), cu);
                    }
                }
                // Il separatore a croce.
                f.stroke(
                    &Path::line(
                        Point::new(c.x - r_od * 0.8, c.y),
                        Point::new(c.x + r_od * 0.8, c.y),
                    ),
                    stroke(Color::from_rgb(0.75, 0.75, 0.78), 2.0),
                );
                f.stroke(
                    &Path::line(
                        Point::new(c.x, c.y - r_od * 0.8),
                        Point::new(c.x, c.y + r_od * 0.8),
                    ),
                    stroke(Color::from_rgb(0.75, 0.75, 0.78), 2.0),
                );
                txt(
                    f,
                    &format!("esterno {}", mm(od)),
                    Point::new(c.x + r_od + 14.0, c.y - r_od + 8.0),
                    dim,
                    11.0,
                    theme::MONO,
                    A::Left,
                );
                txt(
                    f,
                    "4 coppie ritorte, ognuna con un passo di torsione diverso",
                    Point::new(c.x, c.y + r_od + 16.0),
                    dim,
                    11.0,
                    theme::SANS,
                    A::Center,
                );
            }
        }
    }
}

impl canvas::Program<Message> for CrossSection {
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

crate::paintable!(CrossSection, ());

/// Un tratto del collegamento: un blocco o il cavo, con il livello all'uscita.
pub struct Stage {
    pub name: String,
    pub detail: String,
    /// Livello all'uscita del tratto (dBm o dBµV).
    pub level: f64,
}

/// Lo schizzo del collegamento: sorgente, connettori, cavo, carico, e sotto i livelli.
pub struct LinkSketch {
    pub source: String,
    pub load: String,
    pub cable: String,
    pub length: String,
    pub stages: Vec<Stage>,
    pub unit: &'static str,
    pub header: String,
    /// Un livello minimo da segnare (la sensibilità del ricevitore), con etichetta.
    pub floor: Option<(f64, String)>,
}

impl LinkSketch {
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
        let y = 92.0;
        let bw = 130.0;
        let bh = 52.0;
        let x0 = 30.0;
        let x1 = bounds.width - 30.0 - bw;
        let boxes = [(x0, &self.source), (x1, &self.load)];
        for (x, label) in boxes {
            f.fill_rectangle(Point::new(x, y - bh / 2.0), Size::new(bw, bh), t.surface);
            f.stroke_rectangle(
                Point::new(x, y - bh / 2.0),
                Size::new(bw, bh),
                stroke(t.border, 1.0),
            );
            txt(
                f,
                &crate::guide::drawings::short(label, 22),
                Point::new(x + bw / 2.0, y),
                t.text,
                12.0,
                theme::SANS_MEDIUM,
                A::Center,
            );
        }
        // Il cavo, con i connettori ai capi.
        let cu = ink(theme, COPPER);
        let ca = x0 + bw;
        let cb = x1;
        f.stroke(
            &Path::line(Point::new(ca + 10.0, y), Point::new(cb - 10.0, y)),
            stroke(JACKET, 9.0),
        );
        f.stroke(
            &Path::line(Point::new(ca + 10.0, y), Point::new(cb - 10.0, y)),
            stroke(cu, 2.0),
        );
        for x in [ca, cb - 10.0] {
            f.fill_rectangle(
                Point::new(x, y - 8.0),
                Size::new(10.0, 16.0),
                ink(theme, Color::from_rgb(0.75, 0.75, 0.8)),
            );
        }
        txt(
            f,
            &self.cable,
            Point::new((ca + cb) / 2.0, y - 20.0),
            t.text,
            12.0,
            theme::SANS_SEMIBOLD,
            A::Center,
        );
        txt(
            f,
            &self.length,
            Point::new((ca + cb) / 2.0, y + 20.0),
            t.text_2,
            11.0,
            theme::MONO,
            A::Center,
        );
        // I livelli: una scala a gradini sotto lo schizzo.
        if self.stages.len() < 2 {
            return;
        }
        let top = y + 60.0;
        let bottom = bounds.height - 30.0;
        if bottom - top < 40.0 {
            return;
        }
        let (lo, hi) = self.stages.iter().fold((f64::MAX, f64::MIN), |a, s| {
            (a.0.min(s.level), a.1.max(s.level))
        });
        let lo = self.floor.as_ref().map_or(lo, |f| lo.min(f.0));
        // Almeno 10 dB di scala: un dB perso non deve sembrare un precipizio.
        let span = (hi - lo).max(10.0);
        let yv = |v: f64| top + 16.0 + ((hi - v) / span) as f32 * (bottom - top - 32.0);
        let n = self.stages.len();
        let w = (bounds.width - 60.0) / n as f32;
        let accent = ink(theme, theme::CHANNELS[0]);
        if let Some((v, label)) = &self.floor {
            let y = yv(*v);
            let red = ink(theme, Color::from_rgb(0.98, 0.45, 0.45));
            f.stroke(
                &Path::line(Point::new(30.0, y), Point::new(bounds.width - 30.0, y)),
                dashed(red, 1.2),
            );
            txt(
                f,
                label,
                Point::new(bounds.width - 34.0, y - 10.0),
                red,
                11.0,
                theme::SANS_MEDIUM,
                A::Right,
            );
        }
        let mut prev: Option<Point> = None;
        for (i, s) in self.stages.iter().enumerate() {
            let xa = 30.0 + i as f32 * w;
            let p0 = Point::new(xa, prev.map(|p| p.y).unwrap_or(yv(s.level)));
            let p1 = Point::new(xa + w, yv(s.level));
            f.stroke(&Path::line(p0, p1), stroke(accent, 2.0));
            f.fill(&Path::circle(p1, 3.0), accent);
            txt(
                f,
                &format!("{} {}", crate::power::num(s.level, 1), self.unit),
                Point::new(p1.x - 4.0, p1.y - 12.0),
                t.text,
                11.0,
                theme::MONO,
                A::Right,
            );
            txt(
                f,
                &s.name,
                Point::new(xa + w / 2.0, bottom + 4.0),
                t.text_2,
                11.0,
                theme::SANS_MEDIUM,
                A::Center,
            );
            txt(
                f,
                &s.detail,
                Point::new(xa + w / 2.0, bottom + 18.0),
                t.text_3,
                10.0,
                theme::SANS,
                A::Center,
            );
            prev = Some(p1);
        }
    }
}

impl canvas::Program<Message> for LinkSketch {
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

crate::paintable!(LinkSketch, ());
