//! Lo schema elettrico equivalente di quello che si sta progettando nell'area RF.
//!
//! La carta di Smith e le tabelle danno numeri; qui gli stessi numeri diventano un
//! circuito a scala disegnato con i simboli IEC: il generatore a sinistra, gli elementi in
//! serie sul filo in alto, quelli in parallelo verso massa, il carico (o l'antenna, con il
//! suo modello RLC) a destra. Sopra il filo, a ogni nodo, c'è l'impedenza che si vede
//! guardando verso il carico: è il punto che la carta di Smith mostra dopo ogni elemento.
//!
//! Lo schema si ricostruisce a ogni modifica, quindi segue la progettazione dal vivo.

use iced::mouse::Cursor;
use iced::widget::canvas::{self, path, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Point, Radians, Rectangle, Renderer, Size, Theme, Vector};

use electron_core::units::format_si;
use electron_rf::equivalent::{self, Rlc, Topology};
use electron_rf::matching;
use electron_rf::network::{Element as RfElement, Kind};
use electron_rf::Complex;

use super::smith_chart::{self, complex_si};
use crate::export::Surface;
use crate::{theme, Message};

/// Il simbolo di un componente a due terminali.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sym {
    R,
    L,
    C,
}

/// Le scritte accanto a un elemento: sigla, valore e una riga in più (facoltativa).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Label {
    pub name: String,
    pub value: String,
    pub extra: String,
}

impl Label {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Label {
            name: name.into(),
            value: value.into(),
            extra: String::new(),
        }
    }

    pub fn with_extra(mut self, extra: impl Into<String>) -> Self {
        self.extra = extra.into();
        self
    }
}

/// Un tratto dello schema, da sinistra (generatore) a destra (carico).
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// Un componente sul filo in alto.
    Series(Sym, Color, Label),
    /// Un componente dal filo verso massa.
    Shunt(Sym, Color, Label),
    /// Un tratto di linea di trasmissione in serie.
    Line(Color, Label),
    /// Uno stub verso massa, chiuso in corto (vero) o aperto.
    Stub(bool, Color, Label),
    /// Un amplificatore (il transistor con la sua polarizzazione).
    Amplifier(Label),
}

/// Il carico a destra.
#[derive(Debug, Clone, PartialEq)]
pub struct Termination {
    pub title: String,
    /// Elementi in parallelo (vero) o in serie verso massa.
    pub parallel: bool,
    /// Se è vuoto il carico è un riquadro con il titolo.
    pub items: Vec<(Sym, Color, Label)>,
}

/// L'impedenza scritta sopra un nodo, con la direzione in cui si guarda.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub text: String,
    /// Vero: si guarda verso il carico (→); falso: verso il generatore (←).
    pub toward_load: bool,
}

impl Note {
    pub fn right(text: impl Into<String>) -> Option<Note> {
        Some(Note {
            text: text.into(),
            toward_load: true,
        })
    }

    pub fn left(text: impl Into<String>) -> Option<Note> {
        Some(Note {
            text: text.into(),
            toward_load: false,
        })
    }
}

/// Lo schema completo.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    pub title: String,
    /// Il nome del generatore e la sua resistenza interna.
    pub source: (String, String),
    pub parts: Vec<Part>,
    pub load: Termination,
    /// Le scritte sui nodi: la prima è tra il generatore e il primo elemento, l'ultima
    /// tra l'ultimo elemento e il carico (al massimo `parts.len() + 1`).
    pub notes: Vec<Option<Note>>,
    /// Righe di spiegazione a destra dello schema, se c'è posto.
    pub side: Vec<String>,
    /// Versione piccola, senza titolo né impedenze sui nodi (per le schede delle soluzioni).
    pub compact: bool,
}

/// Altezza dello schema completo e di quello piccolo.
pub const HEIGHT: f32 = 196.0;
pub const COMPACT_HEIGHT: f32 = 96.0;

// ---- Costruzione dello schema dai dati della rete ----

/// Numera gli elementi per tipo: L1, L2, C1…
#[derive(Default)]
pub struct Names {
    l: usize,
    c: usize,
    r: usize,
    tl: usize,
}

impl Names {
    fn next(&mut self, kind: Kind) -> String {
        let (prefix, n) = match kind {
            Kind::SeriesL | Kind::ShuntL => ("L", &mut self.l),
            Kind::SeriesC | Kind::ShuntC => ("C", &mut self.c),
            Kind::SeriesR | Kind::ShuntR => ("R", &mut self.r),
            Kind::Line | Kind::ShortStub | Kind::OpenStub => ("TL", &mut self.tl),
        };
        *n += 1;
        format!("{prefix}{n}")
    }
}

/// Il colore di un elemento, un po' più scuro sul tema chiaro perché si legga sul bianco.
pub fn ink_for(theme: &Theme, c: Color) -> Color {
    if theme.extended_palette().is_dark {
        c
    } else {
        Color::from_rgb(c.r * 0.72, c.g * 0.72, c.b * 0.72)
    }
}

/// Lo schema di un elemento della rete. `ideal` è il valore calcolato, se l'elemento è
/// stato arrotondato a quello di commercio (per scriverlo sotto, in piccolo).
pub fn part(e: &RfElement, names: &mut Names, ideal: Option<f64>) -> Part {
    let name = names.next(e.kind);
    let color = smith_chart::kind_color(e.kind);
    let value = format_si(e.value, e.kind.unit());
    let sym = match e.kind {
        Kind::SeriesL | Kind::ShuntL => Sym::L,
        Kind::SeriesC | Kind::ShuntC => Sym::C,
        _ => Sym::R,
    };
    // Sotto il valore: quello di commercio più vicino, o quello ideale da cui viene.
    let extra = match (matching::series_for(e.kind), ideal) {
        (Some(_), Some(i)) if (i / e.value - 1.0).abs() > 1e-3 => {
            format!("ideale {}", format_si(i, e.kind.unit()))
        }
        (Some(s), None) => {
            let n = s.nearest(e.value);
            if (n / e.value - 1.0).abs() > 5e-3 {
                format!("comm. {}", format_si(n, e.kind.unit()))
            } else {
                "di commercio".into()
            }
        }
        _ => String::new(),
    };
    match e.kind {
        Kind::Line => Part::Line(
            color,
            Label::new(name, format!("Z0 {}", format_si(e.z0, "Ω"))).with_extra(format!(
                "{:.0}° · {} λ",
                e.value,
                lambda_fraction(e.value)
            )),
        ),
        Kind::ShortStub | Kind::OpenStub => Part::Stub(
            e.kind == Kind::ShortStub,
            color,
            Label::new(name, format!("Z0 {}", format_si(e.z0, "Ω"))).with_extra(format!(
                "{:.0}° {}",
                e.value,
                if e.kind == Kind::ShortStub {
                    "in corto"
                } else {
                    "aperto"
                }
            )),
        ),
        k if k.is_shunt() => Part::Shunt(sym, color, Label::new(name, value).with_extra(extra)),
        _ => Part::Series(sym, color, Label::new(name, value).with_extra(extra)),
    }
}

/// La lunghezza elettrica in frazioni d'onda, scritta corta (90° → "0,25").
fn lambda_fraction(deg: f64) -> String {
    let f = deg / 360.0;
    let s = format!("{f:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

/// Un carico R + jX disegnato come resistenza in serie a un induttore o a un condensatore
/// (con i valori che hanno quella reattanza a `f0`).
pub fn load_rx(z: Complex, f0: f64, title: &str) -> Termination {
    rlc(&equivalent::simple(z, f0), title, ["RL", "LL", "CL"])
}

/// Un circuito RLC equivalente come carico, con le sigle date (R, L, C).
pub fn rlc(m: &Rlc, title: &str, names: [&str; 3]) -> Termination {
    let color = smith_chart::LOAD_COLOR;
    let mut items = vec![(Sym::R, color, Label::new(names[0], format_si(m.r, "Ω")))];
    if let Some(l) = m.l {
        items.push((Sym::L, color, Label::new(names[1], format_si(l, "H"))));
    }
    if let Some(c) = m.c {
        items.push((Sym::C, color, Label::new(names[2], format_si(c, "F"))));
    }
    Termination {
        title: title.into(),
        parallel: m.topology == Topology::Parallel,
        items,
    }
}

/// Un coefficiente di riflessione scritto in modulo e fase.
pub fn polar(g: Complex) -> String {
    format!("{:.2} ∠ {:.0}°", g.abs(), g.arg().to_degrees()).replace('.', ",")
}

/// Le impedenze sui nodi di una rete (dal generatore al carico) davanti al carico: `zs`
/// sono quelle della rete dal carico al generatore, come le dà `Network::impedances`.
pub fn node_notes(zs: &[Complex]) -> Vec<Option<Note>> {
    let n = zs.len();
    (0..n)
        .map(|k| {
            let z = zs[n - 1 - k];
            let tag = if k == 0 {
                "Zin "
            } else if k == n - 1 {
                "ZL "
            } else {
                ""
            };
            Note::right(format!("{tag}{}", complex_si(z, "Ω")))
        })
        .collect()
}

/// Il fattore di merito e la risonanza di un modello RLC, in una riga.
pub fn rlc_summary(m: &Rlc) -> Option<String> {
    Some(
        format!(
            "Risuona a {} · Q {:.1} (banda ≈ {:.1} %)",
            format_si(m.resonance()?, "Hz"),
            m.q()?,
            100.0 / m.q()?
        )
        .replace('.', ","),
    )
}

/// |Γ|, return loss e VSWR in una riga (con la virgola).
pub fn match_summary(g: f64) -> String {
    let rl = electron_rf::smith::return_loss_db(g);
    let rl = if rl > 60.0 {
        "> 60 dB".to_string()
    } else {
        format!("{rl:.1} dB")
    };
    format!(
        "|Γ| {:.2} · RL {rl} · VSWR {:.2}",
        g,
        electron_rf::smith::vswr(g)
    )
    .replace('.', ",")
}

// ---- Disegno ----

struct Style {
    ink: Color,
    text: Color,
    text_2: Color,
    text_3: Color,
    bg: Color,
    accent: Color,
    width: f32,
    small: bool,
}

impl Style {
    fn stroke(&self, c: Color) -> Stroke<'static> {
        Stroke::default().with_color(c).with_width(self.width)
    }
}

/// Lunghezza del corpo di un simbolo, in pixel.
const BODY: f32 = 28.0;

fn text_at<S: Surface>(
    f: &mut S,
    s: &str,
    p: Point,
    color: Color,
    size: f32,
    font: iced::Font,
    ax: iced::widget::text::Alignment,
) {
    if s.is_empty() {
        return;
    }
    f.fill_text(Text {
        content: s.to_string(),
        position: p,
        color,
        size: size.into(),
        font,
        align_x: ax,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

/// Un simbolo tra i terminali `a` e `b` (orizzontali o verticali), con i fili fino al corpo.
fn symbol<S: Surface>(f: &mut S, a: Point, b: Point, sym: Sym, color: Color, st: &Style) {
    let v = b - a;
    let len = (v.x * v.x + v.y * v.y).sqrt().max(1.0);
    let d = Vector::new(v.x / len, v.y / len);
    let n = Vector::new(-d.y, d.x);
    let mid = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let at = |t: f32, s: f32| mid + d * t + n * s;
    let body = match sym {
        Sym::C => 6.0,
        _ => BODY,
    };
    let wire = st.stroke(st.ink);
    let s = st.stroke(color);
    f.stroke(&Path::line(a, at(-body / 2.0, 0.0)), wire);
    f.stroke(&Path::line(at(body / 2.0, 0.0), b), wire);
    match sym {
        Sym::R => {
            let h = 5.0;
            let p = Path::new(|bd| {
                bd.move_to(at(-body / 2.0, -h));
                bd.line_to(at(body / 2.0, -h));
                bd.line_to(at(body / 2.0, h));
                bd.line_to(at(-body / 2.0, h));
                bd.close();
            });
            f.fill(&p, st.bg);
            f.stroke(&p, s);
        }
        Sym::C => {
            let h = 9.0;
            let thick = Stroke {
                width: st.width * 1.7,
                ..s
            };
            for t in [-body / 2.0, body / 2.0] {
                f.stroke(&Path::line(at(t, -h), at(t, h)), thick);
            }
        }
        Sym::L => {
            let r = body / 8.0;
            let base = d.y.atan2(d.x);
            for i in 0..4 {
                let c = at(-body / 2.0 + r + i as f32 * 2.0 * r, 0.0);
                let arc = Path::new(|bd| {
                    bd.arc(path::Arc {
                        center: c,
                        radius: r,
                        start_angle: Radians(std::f32::consts::PI + base),
                        end_angle: Radians(2.0 * std::f32::consts::PI + base),
                    })
                });
                f.stroke(&arc, s);
            }
        }
    }
}

fn ground<S: Surface>(f: &mut S, p: Point, st: &Style) {
    let s = st.stroke(st.ink);
    for (i, w) in [8.0, 5.0, 2.0].into_iter().enumerate() {
        let y = p.y + i as f32 * 3.5;
        f.stroke(
            &Path::line(Point::new(p.x - w, y), Point::new(p.x + w, y)),
            s,
        );
    }
}

fn dot<S: Surface>(f: &mut S, p: Point, st: &Style) {
    f.fill(&Path::circle(p, 2.6), st.ink);
}

/// Sigla, valore e riga in più, in colonna a partire da `p`.
fn labels<S: Surface>(
    f: &mut S,
    l: &Label,
    p: Point,
    st: &Style,
    ax: iced::widget::text::Alignment,
) {
    let (s1, s2, gap) = if st.small {
        (10.0, 10.0, 11.0)
    } else {
        (11.0, 10.5, 13.0)
    };
    if st.small {
        // Nello schema piccolo basta una riga: sigla e valore.
        text_at(
            f,
            &format!("{} {}", l.name, l.value),
            p,
            st.text_2,
            s1,
            theme::MONO,
            ax,
        );
        return;
    }
    text_at(f, &l.name, p, st.text, s1, theme::SANS_SEMIBOLD, ax);
    text_at(
        f,
        &l.value,
        Point::new(p.x, p.y + gap),
        st.text_2,
        s2,
        theme::MONO,
        ax,
    );
    text_at(
        f,
        &l.extra,
        Point::new(p.x, p.y + 2.0 * gap),
        st.text_3,
        s2 - 0.5,
        theme::SANS,
        ax,
    );
}

impl Diagram {
    /// Quanti pixel prende ogni tratto e quanti il carico.
    fn slots(&self, width: f32) -> (f32, f32) {
        let n = self.parts.len() as f32 + 1.0;
        let load = if self.load.parallel { 1.5 } else { 1.15 };
        let max = if self.compact { 92.0 } else { 140.0 };
        let min = if self.compact { 62.0 } else { 84.0 };
        let w = ((width - 24.0) / (n + load)).clamp(min, max);
        (w, w * load)
    }

    /// Vero se il nodo `k` tocca l'amplificatore.
    fn near_amplifier(&self, k: usize) -> bool {
        [Some(k), k.checked_sub(1)]
            .into_iter()
            .flatten()
            .filter_map(|i| self.parts.get(i))
            .any(|p| matches!(p, Part::Amplifier(_)))
    }

    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        use iced::widget::text::Alignment as A;
        let t = theme::tokens(theme);
        let st = Style {
            ink: t.ink,
            text: t.text,
            text_2: t.text_2,
            text_3: t.text_3,
            bg: t.canvas,
            accent: t.accent,
            width: 1.5,
            small: self.compact,
        };
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        let tint = |c: Color| ink_for(theme, c);

        let (rail, gnd) = if self.compact {
            (30.0, bounds.height - 14.0)
        } else {
            (62.0, bounds.height - 18.0)
        };
        if !self.compact && !self.title.is_empty() {
            text_at(
                f,
                &self.title,
                Point::new(14.0, 14.0),
                st.text,
                12.0,
                theme::SANS_SEMIBOLD,
                A::Left,
            );
            if !self.notes.is_empty() {
                // Circa 6,6 px per carattere nel corpo 12.
                let x = 14.0 + self.title.chars().count() as f32 * 6.6 + 14.0;
                let both = self.notes.iter().flatten().any(|n| !n.toward_load);
                text_at(
                    f,
                    if both {
                        "→ guardando verso il carico · ← guardando verso il generatore"
                    } else {
                        "→ impedenza vista guardando verso il carico"
                    },
                    Point::new(x, 14.5),
                    st.text_3,
                    10.5,
                    theme::SANS,
                    A::Left,
                );
            }
        }
        let (slot, load_w) = self.slots(bounds.width);
        let x0 = 12.0;
        let mid_y = (rail + gnd) / 2.0;
        let half = ((gnd - rail) / 2.0 - 4.0).min(26.0);

        // Il generatore, con la sua resistenza interna sul filo.
        let gx = x0 + 16.0;
        let gr = if self.compact { 9.0 } else { 12.0 };
        let gc = Point::new(gx, mid_y);
        f.stroke(
            &Path::line(Point::new(gx, rail), Point::new(gx, gc.y - gr)),
            st.stroke(st.ink),
        );
        f.stroke(
            &Path::line(Point::new(gx, gc.y + gr), Point::new(gx, gnd)),
            st.stroke(st.ink),
        );
        f.stroke(&Path::circle(gc, gr), st.stroke(st.ink));
        // Una piccola sinusoide dentro il cerchio.
        let wave = Path::new(|b| {
            for i in 0..=16 {
                let u = i as f32 / 16.0;
                let p = Point::new(
                    gc.x - gr * 0.6 + u * gr * 1.2,
                    gc.y - (u * 2.0 * std::f32::consts::PI).sin() * gr * 0.35,
                );
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
        });
        f.stroke(&wave, st.stroke(st.ink));
        ground(f, Point::new(gx, gnd), &st);
        let src_end = x0 + slot;
        if self.compact {
            f.stroke(
                &Path::line(Point::new(gx, rail), Point::new(src_end, rail)),
                st.stroke(st.ink),
            );
            text_at(
                f,
                &self.source.1,
                Point::new(gx + gr + 5.0, mid_y),
                st.text_2,
                10.0,
                theme::MONO,
                A::Left,
            );
        } else {
            let rx = gx + (src_end - gx) * 0.55;
            symbol(
                f,
                Point::new(gx, rail),
                Point::new(src_end, rail),
                Sym::R,
                st.ink,
                &st,
            );
            labels(
                f,
                &Label::new("Rs", self.source.1.clone()),
                Point::new(rx, rail + 15.0),
                &st,
                A::Center,
            );
            text_at(
                f,
                &self.source.0,
                Point::new(gx + gr + 5.0, gnd - 2.0),
                st.text_3,
                10.0,
                theme::SANS,
                A::Left,
            );
        }

        // Gli elementi, uno per tratto.
        for (i, p) in self.parts.iter().enumerate() {
            let a = x0 + slot * (i as f32 + 1.0);
            let b = a + slot;
            let cx = (a + b) / 2.0;
            let pa = Point::new(a, rail);
            let pb = Point::new(b, rail);
            match p {
                Part::Series(sym, color, l) => {
                    let s = BODY / 2.0 + 8.0;
                    f.stroke(&Path::line(pa, Point::new(cx - s, rail)), st.stroke(st.ink));
                    f.stroke(&Path::line(Point::new(cx + s, rail), pb), st.stroke(st.ink));
                    symbol(
                        f,
                        Point::new(cx - s, rail),
                        Point::new(cx + s, rail),
                        *sym,
                        tint(*color),
                        &st,
                    );
                    let y = if st.small { rail - 13.0 } else { rail + 16.0 };
                    labels(f, l, Point::new(cx, y), &st, A::Center);
                }
                Part::Shunt(sym, color, l) => {
                    f.stroke(&Path::line(pa, pb), st.stroke(st.ink));
                    let x = cx - slot * 0.18;
                    dot(f, Point::new(x, rail), &st);
                    symbol(
                        f,
                        Point::new(x, rail),
                        Point::new(x, gnd),
                        *sym,
                        tint(*color),
                        &st,
                    );
                    ground(f, Point::new(x, gnd), &st);
                    labels(
                        f,
                        l,
                        Point::new(x + 13.0, mid_y - if st.small { 0.0 } else { 13.0 }),
                        &st,
                        A::Left,
                    );
                }
                Part::Line(color, l) => {
                    let w = slot * 0.62;
                    let h = 9.0;
                    f.stroke(
                        &Path::line(pa, Point::new(cx - w / 2.0, rail)),
                        st.stroke(st.ink),
                    );
                    f.stroke(
                        &Path::line(Point::new(cx + w / 2.0, rail), pb),
                        st.stroke(st.ink),
                    );
                    let r =
                        Path::rectangle(Point::new(cx - w / 2.0, rail - h / 2.0), Size::new(w, h));
                    let c = tint(*color);
                    f.fill(&r, Color { a: 0.22, ..c });
                    f.stroke(&r, st.stroke(c));
                    labels(f, l, Point::new(cx, rail + 16.0), &st, A::Center);
                }
                Part::Stub(short, color, l) => {
                    f.stroke(&Path::line(pa, pb), st.stroke(st.ink));
                    let x = cx - slot * 0.18;
                    dot(f, Point::new(x, rail), &st);
                    let w = 9.0;
                    let top = rail + 8.0;
                    let bottom = if *short { gnd - 8.0 } else { gnd - 14.0 };
                    f.stroke(
                        &Path::line(Point::new(x, rail), Point::new(x, top)),
                        st.stroke(st.ink),
                    );
                    let r =
                        Path::rectangle(Point::new(x - w / 2.0, top), Size::new(w, bottom - top));
                    let c = tint(*color);
                    f.fill(&r, Color { a: 0.22, ..c });
                    f.stroke(&r, st.stroke(c));
                    if *short {
                        f.stroke(
                            &Path::line(Point::new(x, bottom), Point::new(x, gnd)),
                            st.stroke(st.ink),
                        );
                        ground(f, Point::new(x, gnd), &st);
                    }
                    labels(f, l, Point::new(x + 12.0, mid_y - 13.0), &st, A::Left);
                }
                Part::Amplifier(l) => {
                    let w = (slot * 0.5).min(48.0);
                    let h = w * 0.9;
                    let left = cx - w / 2.0;
                    f.stroke(&Path::line(pa, Point::new(left, rail)), st.stroke(st.ink));
                    f.stroke(
                        &Path::line(Point::new(left + w, rail), pb),
                        st.stroke(st.ink),
                    );
                    let tri = Path::new(|bd| {
                        bd.move_to(Point::new(left, rail - h / 2.0));
                        bd.line_to(Point::new(left + w, rail));
                        bd.line_to(Point::new(left, rail + h / 2.0));
                        bd.close();
                    });
                    f.fill(
                        &tri,
                        Color {
                            a: 0.12,
                            ..st.accent
                        },
                    );
                    f.stroke(&tri, st.stroke(st.accent));
                    // Il terminale comune (emettitore) a massa.
                    let ex = left + w * 0.4;
                    let ey = rail + h / 2.0 * 0.6;
                    f.stroke(
                        &Path::line(Point::new(ex, ey), Point::new(ex, gnd)),
                        st.stroke(st.ink),
                    );
                    ground(f, Point::new(ex, gnd), &st);
                    labels(
                        f,
                        l,
                        Point::new(ex + 8.0, rail + h / 2.0 + 12.0),
                        &st,
                        A::Left,
                    );
                }
            }
        }

        // Il carico.
        let la = x0 + slot * (self.parts.len() as f32 + 1.0);
        let lx = la + slot * 0.35;
        f.stroke(
            &Path::line(Point::new(la, rail), Point::new(lx, rail)),
            st.stroke(st.ink),
        );
        let items = &self.load.items;
        if items.is_empty() {
            // Un riquadro con il nome.
            let w = 30.0;
            let r = Path::rectangle(
                Point::new(lx - w / 2.0, mid_y - half * 0.7),
                Size::new(w, half * 1.4),
            );
            f.stroke(
                &Path::line(Point::new(lx, rail), Point::new(lx, mid_y - half * 0.7)),
                st.stroke(st.ink),
            );
            f.stroke(
                &Path::line(Point::new(lx, mid_y + half * 0.7), Point::new(lx, gnd)),
                st.stroke(st.ink),
            );
            let c = tint(smith_chart::LOAD_COLOR);
            f.fill(&r, Color { a: 0.14, ..c });
            f.stroke(&r, st.stroke(c));
            text_at(
                f,
                &self.load.title,
                Point::new(lx, mid_y),
                st.text,
                10.0,
                theme::SANS_SEMIBOLD,
                A::Center,
            );
            ground(f, Point::new(lx, gnd), &st);
        } else if self.load.parallel {
            // Rami affiancati tra il filo e massa.
            let step = 30.0;
            let last = lx + step * (items.len() as f32 - 1.0);
            f.stroke(
                &Path::line(Point::new(lx, rail), Point::new(last, rail)),
                st.stroke(st.ink),
            );
            f.stroke(
                &Path::line(Point::new(lx, gnd - 6.0), Point::new(last, gnd - 6.0)),
                st.stroke(st.ink),
            );
            for (k, (sym, color, _)) in items.iter().enumerate() {
                let x = lx + step * k as f32;
                if k > 0 {
                    dot(f, Point::new(x, rail), &st);
                }
                symbol(
                    f,
                    Point::new(x, rail),
                    Point::new(x, gnd - 6.0),
                    *sym,
                    tint(*color),
                    &st,
                );
            }
            f.stroke(
                &Path::line(Point::new(lx, gnd - 6.0), Point::new(lx, gnd)),
                st.stroke(st.ink),
            );
            ground(f, Point::new(lx, gnd), &st);
            let tx = last + 14.0;
            for (k, (_, _, l)) in items.iter().enumerate() {
                let y = rail + 8.0 + k as f32 * 15.0;
                text_at(
                    f,
                    &format!("{}  {}", l.name, l.value),
                    Point::new(tx, y),
                    st.text_2,
                    10.5,
                    theme::MONO,
                    A::Left,
                );
            }
        } else {
            // In serie verso massa, uno sotto l'altro.
            let n = items.len() as f32;
            let seg = (gnd - rail) / n;
            for (k, (sym, color, l)) in items.iter().enumerate() {
                let a = Point::new(lx, rail + seg * k as f32);
                let b = Point::new(lx, rail + seg * (k as f32 + 1.0));
                symbol(f, a, b, *sym, tint(*color), &st);
                text_at(
                    f,
                    &format!("{}  {}", l.name, l.value),
                    Point::new(lx + 14.0, (a.y + b.y) / 2.0),
                    st.text_2,
                    10.5,
                    theme::MONO,
                    A::Left,
                );
            }
            ground(f, Point::new(lx, gnd), &st);
        }
        if !items.is_empty() {
            let tx = if self.load.parallel {
                lx + 30.0 * (items.len() as f32 - 1.0) + 14.0
            } else {
                lx + 14.0
            };
            text_at(
                f,
                &self.load.title,
                Point::new(tx, gnd - 2.0),
                st.text_3,
                10.0,
                theme::SANS,
                A::Left,
            );
        }

        // Le impedenze sui nodi, sopra il filo.
        if !self.compact {
            let dash = Stroke {
                line_dash: LineDash {
                    segments: &[2.0, 3.0],
                    offset: 0,
                },
                ..st.stroke(st.text_3)
            };
            for (k, note) in self.notes.iter().enumerate() {
                let Some(note) = note else { continue };
                let x = x0 + slot * (k as f32 + 1.0);
                // Se i tratti sono stretti si alternano due altezze.
                let lift = if slot < 118.0 && k % 2 == 1 && !self.near_amplifier(k) {
                    13.0
                } else {
                    0.0
                };
                let y = rail - 18.0 - lift;
                f.stroke(
                    &Path::line(Point::new(x, y + 6.0), Point::new(x, rail - 3.0)),
                    Stroke { width: 1.0, ..dash },
                );
                let arrow = if note.toward_load { "→" } else { "←" };
                // Accanto all'amplificatore la scritta va dalla parte opposta, per non
                // coprire il triangolo.
                let amp = |i: Option<usize>| {
                    i.and_then(|i| self.parts.get(i))
                        .is_some_and(|p| matches!(p, Part::Amplifier(_)))
                };

                let (ax, x) = if amp(Some(k)) {
                    (A::Right, x + 6.0)
                } else if amp(k.checked_sub(1)) {
                    (A::Left, x - 6.0)
                } else {
                    (A::Center, x)
                };
                text_at(
                    f,
                    &format!("{arrow} {}", note.text),
                    Point::new(x, y),
                    st.accent,
                    10.5,
                    theme::MONO,
                    ax,
                );
            }
        }

        // La spiegazione a destra, se c'è posto.
        let end = la + load_w + if self.load.parallel { 60.0 } else { 70.0 };
        if !self.compact && bounds.width - end > 190.0 {
            let mut y = rail - 6.0;
            for line in &self.side {
                text_at(
                    f,
                    line,
                    Point::new(end + 10.0, y),
                    st.text_2,
                    11.0,
                    theme::SANS,
                    A::Left,
                );
                y += 17.0;
            }
        }
    }
}

impl canvas::Program<Message> for Diagram {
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

crate::paintable!(Diagram, ());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_sigle_si_contano_per_tipo() {
        let mut n = Names::default();
        let els = [
            RfElement::new(Kind::SeriesL, 2e-9),
            RfElement::new(Kind::ShuntC, 1e-12),
            RfElement::new(Kind::ShuntL, 3e-9),
            RfElement::new(Kind::Line, 90.0),
        ];
        let names: Vec<String> = els
            .iter()
            .map(|e| match part(e, &mut n, None) {
                Part::Series(_, _, l) | Part::Shunt(_, _, l) | Part::Line(_, l) => l.name,
                _ => String::new(),
            })
            .collect();
        assert_eq!(names, ["L1", "C1", "L2", "TL1"]);
    }

    #[test]
    fn il_carico_capacitivo_e_r_piu_c() {
        let t = load_rx(Complex::new(12.0, -150.0), 2.44e9, "carico");
        assert_eq!(t.items.len(), 2);
        assert_eq!(t.items[1].0, Sym::C);
        // 150 Ω di reattanza capacitiva a 2,44 GHz sono circa 0,43 pF.
        assert_eq!(t.items[1].2.value, "435 fF");
    }

    #[test]
    fn i_nodi_vanno_dal_generatore_al_carico() {
        let zs = [Complex::new(10.0, 15.0), Complex::new(50.0, 0.0)];
        let notes = node_notes(&zs);
        assert!(notes[0].as_ref().unwrap().text.starts_with("Zin 50"));
        assert!(notes[1].as_ref().unwrap().text.starts_with("ZL 10"));
    }

    #[test]
    fn il_valore_di_commercio_si_riconosce() {
        let mut n = Names::default();
        let Part::Series(_, _, l) = part(&RfElement::new(Kind::SeriesL, 2.2e-9), &mut n, None)
        else {
            panic!()
        };
        assert_eq!(l.extra, "di commercio");
        let Part::Series(_, _, l) = part(&RfElement::new(Kind::SeriesL, 2.23e-9), &mut n, None)
        else {
            panic!()
        };
        assert_eq!(l.extra, "comm. 2,2 nH");
    }
}
