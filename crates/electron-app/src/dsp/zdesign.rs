//! Il piano Z interattivo: si mettono e si trascinano poli e zeri e si vede subito come
//! cambiano la risposta in frequenza e quella all'impulso. È la trasformata Z "dal vivo".

use iced::widget::{button, checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Element, Length};

use electron_core::units::format_si;
use electron_dsp::filter::{db, poly_from_roots};
use electron_dsp::{Complex, Filter, Zpk};

use super::chart::{Chart, Series};
use super::hz;
use super::zplane::{Handle, ZEvent, ZPlane, POLE_COLOR, ZERO_COLOR};
use crate::plant::check_row;
use crate::power::{card, field_row, kv, num, title};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

/// Una radice: reale o una coppia di complessi coniugati (si memorizza quella con la
/// parte immaginaria positiva).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Root {
    pub z: Complex,
    pub pair: bool,
}

impl Root {
    fn real(x: f64) -> Root {
        Root {
            z: Complex::new(x, 0.0),
            pair: false,
        }
    }
    fn pair(r: f64, deg: f64) -> Root {
        Root {
            z: Complex::polar(r, deg.to_radians()),
            pair: true,
        }
    }
    fn expand(&self) -> Vec<Complex> {
        if self.pair {
            vec![self.z, self.z.conj()]
        } else {
            vec![self.z]
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Example {
    pub label: &'static str,
    zeros: &'static [(f64, f64, bool)],
    poles: &'static [(f64, f64, bool)],
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

/// (raggio, angolo in gradi, coppia?).
pub const EXAMPLES: [Example; 7] = [
    Example {
        label: "Risonatore: due poli vicini al cerchio",
        zeros: &[(1.0, 0.0, false), (1.0, 180.0, false)],
        poles: &[(0.95, 36.0, true)],
    },
    Example {
        label: "Notch: zeri sul cerchio, poli vicini",
        zeros: &[(1.0, 18.0, true)],
        poles: &[(0.92, 18.0, true)],
    },
    Example {
        label: "Media mobile di 8 campioni (FIR)",
        zeros: &[
            (1.0, 45.0, true),
            (1.0, 90.0, true),
            (1.0, 135.0, true),
            (1.0, 180.0, false),
        ],
        poles: &[],
    },
    Example {
        label: "Passa basso del primo ordine (EMA)",
        zeros: &[],
        poles: &[(0.85, 0.0, false)],
    },
    Example {
        label: "Passa tutto: polo e zero speculari",
        zeros: &[(1.0 / 0.7, 60.0, true)],
        poles: &[(0.7, 60.0, true)],
    },
    Example {
        label: "Oscillatore: poli sul cerchio",
        zeros: &[],
        poles: &[(1.0, 20.0, true)],
    },
    Example {
        label: "Instabile: poli fuori dal cerchio",
        zeros: &[(1.0, 180.0, false)],
        poles: &[(1.04, 30.0, true)],
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    Plane(ZEvent),
    AddPolePair,
    AddZeroPair,
    AddPole,
    AddZero,
    Remove,
    Clear,
    Fs(String),
    Heat(bool),
    Normalize(bool),
}

pub struct ZDesignState {
    zeros: Vec<Root>,
    poles: Vec<Root>,
    selected: Option<(bool, usize)>,
    fs: String,
    heat: bool,
    normalize: bool,
}

impl Default for ZDesignState {
    fn default() -> Self {
        let mut s = ZDesignState {
            zeros: Vec::new(),
            poles: Vec::new(),
            selected: None,
            fs: "1000".into(),
            heat: true,
            normalize: true,
        };
        s.apply(&EXAMPLES[0]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::ZPlane(msg))
}

fn on_plane(e: ZEvent) -> Message {
    m(Msg::Plane(e))
}

pub fn example(n: usize) -> Msg {
    Msg::Example(EXAMPLES[n % EXAMPLES.len()])
}

impl ZDesignState {
    fn apply(&mut self, e: &Example) {
        let conv = |v: &[(f64, f64, bool)]| -> Vec<Root> {
            v.iter()
                .map(|(r, a, p)| {
                    if *p {
                        Root::pair(*r, *a)
                    } else {
                        Root::real(r * a.to_radians().cos())
                    }
                })
                .collect()
        };
        self.zeros = conv(e.zeros);
        self.poles = conv(e.poles);
        self.selected = None;
    }

    fn fs(&self) -> f64 {
        positive(&self.fs).unwrap_or(1000.0)
    }

    fn zpk(&self) -> Zpk {
        let z = Zpk {
            zeros: self.zeros.iter().flat_map(|r| r.expand()).collect(),
            poles: self.poles.iter().flat_map(|r| r.expand()).collect(),
            gain: 1.0,
        }
        .causal();
        if self.normalize {
            z.normalized_peak()
        } else {
            z
        }
    }

    fn list(&mut self, pole: bool) -> &mut Vec<Root> {
        if pole {
            &mut self.poles
        } else {
            &mut self.zeros
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Example(e) => self.apply(&e),
            Msg::Plane(ZEvent::Select(p, i)) => self.selected = Some((p, i)),
            Msg::Plane(ZEvent::Deselect) => self.selected = None,
            Msg::Plane(ZEvent::Move(p, i, re, im)) => {
                if let Some(r) = self.list(p).get_mut(i) {
                    let z = Complex::new(re.clamp(-2.5, 2.5), im.clamp(-2.5, 2.5));
                    if r.pair {
                        r.z = Complex::new(z.re, z.im.abs());
                    } else {
                        r.z = Complex::new(z.re, 0.0);
                    }
                }
            }
            Msg::Plane(ZEvent::Remove(p, i)) => {
                let l = self.list(p);
                if i < l.len() {
                    l.remove(i);
                }
                self.selected = None;
            }
            Msg::AddPolePair => {
                self.poles.push(Root::pair(0.8, 60.0));
                self.selected = Some((true, self.poles.len() - 1));
            }
            Msg::AddZeroPair => {
                self.zeros.push(Root::pair(1.0, 120.0));
                self.selected = Some((false, self.zeros.len() - 1));
            }
            Msg::AddPole => {
                self.poles.push(Root::real(0.5));
                self.selected = Some((true, self.poles.len() - 1));
            }
            Msg::AddZero => {
                self.zeros.push(Root::real(-0.5));
                self.selected = Some((false, self.zeros.len() - 1));
            }
            Msg::Remove => {
                if let Some((p, i)) = self.selected.take() {
                    let l = self.list(p);
                    if i < l.len() {
                        l.remove(i);
                    }
                }
            }
            Msg::Clear => {
                self.zeros.clear();
                self.poles.clear();
                self.selected = None;
            }
            Msg::Fs(s) => self.fs = s,
            Msg::Heat(b) => self.heat = b,
            Msg::Normalize(b) => self.normalize = b,
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Piano Z"));
        col = col.push(
            pick_list(EXAMPLES, None::<Example>, |e| m(Msg::Example(e)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        let add = |label: &'static str, msg: Msg| {
            button(text(label).size(theme::TEXT_SM))
                .width(Length::Fill)
                .padding([5, 8])
                .style(theme::secondary)
                .on_press(m(msg))
        };
        col = col.push(
            row![
                add("+ Coppia di poli", Msg::AddPolePair),
                add("+ Coppia di zeri", Msg::AddZeroPair)
            ]
            .spacing(6),
        );
        col = col.push(
            row![
                add("+ Polo reale", Msg::AddPole),
                add("+ Zero reale", Msg::AddZero)
            ]
            .spacing(6),
        );
        col = col.push(
            row![
                button(text("Togli il selezionato").size(theme::TEXT_SM))
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(theme::secondary)
                    .on_press_maybe(self.selected.map(|_| m(Msg::Remove))),
                button(text("Svuota").size(theme::TEXT_SM))
                    .padding([5, 8])
                    .style(theme::ghost)
                    .on_press(m(Msg::Clear)),
            ]
            .spacing(6),
        );
        col = col.push(
            text("Trascina poli (×) e zeri (○) nel piano; tasto destro per toglierli. Le coppie si muovono con il loro coniugato.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Radici"));
        let fs = self.fs();
        let line =
            |pole: bool, i: usize, r: &Root| -> Element<'static, Message> {
                let sel = self.selected == Some((pole, i));
                let f = r.z.arg().abs() / std::f64::consts::TAU * fs;
                let desc = if r.pair {
                    format!(
                        "{} {} ∠ ±{}° · {}",
                        if pole { "×" } else { "○" },
                        num(r.z.abs(), 3),
                        num(r.z.arg().to_degrees(), 1),
                        hz(f)
                    )
                } else {
                    format!("{} {}", if pole { "×" } else { "○" }, num(r.z.re, 3))
                };
                button(text(desc).size(theme::TEXT_SM).font(theme::MONO).style(
                    super::colored_text(if pole { POLE_COLOR } else { ZERO_COLOR }),
                ))
                .width(Length::Fill)
                .padding([3, 8])
                .style(theme::list_item(sel))
                .on_press(m(Msg::Plane(ZEvent::Select(pole, i))))
                .into()
            };
        for (i, r) in self.poles.iter().enumerate() {
            col = col.push(line(true, i, r));
        }
        for (i, r) in self.zeros.iter().enumerate() {
            col = col.push(line(false, i, r));
        }
        if self.poles.is_empty() && self.zeros.is_empty() {
            col = col.push(
                text("Nessuna radice: H(z) = 1.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted),
            );
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Vista"));
        col = col.push(field_row(
            "Campionamento fs",
            &self.fs,
            positive(&self.fs).is_some(),
            "Hz",
            |s| m(Msg::Fs(s)),
        ));
        col = col.push(
            checkbox(self.heat)
                .label("Colora il piano con |H(z)|")
                .on_toggle(|b| m(Msg::Heat(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.normalize)
                .label("Guadagno: picco a 0 dB")
                .on_toggle(|b| m(Msg::Normalize(b)))
                .text_size(theme::TEXT_SM),
        );
        col.into()
    }

    fn handles(&self) -> Vec<Handle> {
        let mut h = Vec::new();
        for (pole, list) in [(true, &self.poles), (false, &self.zeros)] {
            for (i, r) in list.iter().enumerate() {
                h.push(Handle {
                    pole,
                    index: i,
                    mirror: false,
                    z: r.z,
                });
                if r.pair {
                    h.push(Handle {
                        pole,
                        index: i,
                        mirror: true,
                        z: r.z.conj(),
                    });
                }
            }
        }
        h
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Poli, zeri e trasformata Z")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Trasformata Z",
                icons::Tone::Normal,
                Some(Message::ShowSheet("trasformata-z")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let fs = self.fs();
        let zpk = self.zpk();
        let mut plane = ZPlane::new(zpk.zeros.clone(), zpk.poles.clone(), fs);
        plane.heat = self.heat.then(|| zpk.clone());
        plane.roc = Some(zpk.max_pole_radius());
        plane.handles = self.handles();
        plane.selected = self.selected;
        plane.on_event = Some(on_plane);
        plane.header = if self.heat {
            "|H(z)| sul piano · sulla circonferenza: la risposta in frequenza".into()
        } else {
            "Piano z · la zona verde è la regione di convergenza".into()
        };

        let n = 800;
        let mag: Vec<(f64, f64)> = (0..=n)
            .map(|k| {
                let f = 0.5 * k as f64 / n as f64;
                (f * fs, db(zpk.response(f).abs()))
            })
            .collect();
        let mut mc = Chart::new((0.0, fs / 2.0), (-60.0, 6.0));
        mc.series.push(Series::line("|H|", theme::CHANNELS[1], mag));
        let top = mc
            .series
            .iter()
            .flat_map(|s| s.points.iter().map(|p| p.1))
            .filter(|v| v.is_finite())
            .fold(f64::MIN, f64::max);
        mc.y_range = ((top - 60.0).min(-20.0), top.max(0.0) + 6.0);
        mc.x_fmt = hz;
        mc.y_fmt = |v| format!("{} dB", v.round());
        mc.header = "|H| lungo la circonferenza, da 0 a fs/2".into();

        let filter = Filter::iir(zpk.clone());
        let imp = filter.impulse(64);
        let mut ic = Chart::new((0.0, 63.0), (-1.0, 1.0));
        ic.series.push(Series::stem(
            "",
            theme::CHANNELS[0],
            imp.iter()
                .enumerate()
                .map(|(k, v)| (k as f64, v.clamp(-1e6, 1e6)))
                .collect(),
        ));
        ic = ic.fit_y();
        ic.x_fmt = |v| format!("{}", v.round());
        ic.header = if zpk.is_stable() {
            "h[n]: si spegne, è stabile".into()
        } else if zpk.max_pole_radius() < 1.0 + 1e-9 {
            "h[n]: non si spegne mai (al limite)".into()
        } else {
            "h[n]: cresce senza limite, è instabile".into()
        };

        let pad = iced::Padding {
            top: 0.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        };
        column![
            container(toolbar).padding([8, 12]),
            container(
                row![
                    container(crate::export::chart(
                        plane,
                        "piano-z",
                        Length::Fill,
                        Length::Fill
                    ))
                    .width(Length::FillPortion(1)),
                    column![
                        crate::export::chart(mc, "piano-z-modulo", Length::Fill, Length::Fill),
                        crate::export::chart(
                            ic,
                            "piano-z-risposta-impulsiva",
                            Length::Fill,
                            Length::Fill
                        ),
                    ]
                    .spacing(12)
                    .width(Length::FillPortion(1)),
                ]
                .spacing(12)
            )
            .padding(pad)
            .height(Length::Fill),
        ]
        .into()
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        let mut col = Column::new()
            .spacing(theme::SPACE_MD)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            });
        let zpk = self.zpk();
        let fs = self.fs();
        let b: Vec<f64> = poly_from_roots(&zpk.zeros)
            .iter()
            .map(|c| c.re * zpk.gain)
            .collect();
        let a: Vec<f64> = poly_from_roots(&zpk.poles).iter().map(|c| c.re).collect();
        // Allinea le potenze di z⁻¹: H(z) = z^(np−nz) · B/A.
        let shift = zpk.poles.len() - zpk.zeros.len();
        let mut bz = vec![0.0; shift];
        bz.extend(b.iter().copied());

        let poly = |c: &[f64], var: &str| -> String {
            let mut s = String::new();
            for (k, v) in c.iter().enumerate() {
                if v.abs() < 1e-12 && k > 0 {
                    continue;
                }
                let sign = if v < &0.0 { "−" } else { "+" };
                let mag = num(v.abs(), 4);
                let term = match k {
                    0 => String::new(),
                    1 => format!(" {var}⁻¹"),
                    _ => format!(" {var}⁻{}", sup(k)),
                };
                if s.is_empty() {
                    s = format!("{}{mag}{term}", if v < &0.0 { "−" } else { "" });
                } else {
                    s.push_str(&format!(" {sign} {mag}{term}"));
                }
            }
            if s.is_empty() {
                "0".into()
            } else {
                s
            }
        };

        let mut k = column![title("Funzione di trasferimento".into())].spacing(6);
        k = k.push(
            text("H(z) = B(z) / A(z)")
                .size(theme::TEXT_SM)
                .font(theme::MONO),
        );
        k = k.push(
            text(format!("B = {}", poly(&bz, "z")))
                .size(theme::TEXT_XS)
                .font(theme::MONO)
                .style(theme::text_secondary),
        );
        k = k.push(
            text(format!("A = {}", poly(&a, "z")))
                .size(theme::TEXT_XS)
                .font(theme::MONO)
                .style(theme::text_secondary),
        );
        k = k.push(
            text(
                "Equazione alle differenze: y[n] = Σ bₖ x[n−k] − Σ aₖ y[n−k], con k ≥ 1 per le a.",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(card(k));

        let r = zpk.max_pole_radius();
        let mut k = column![title("Stabilità e convergenza".into())].spacing(8);
        k = k.push(check_row(
            zpk.is_stable(),
            if zpk.is_stable() {
                "Stabile".into()
            } else if r < 1.0 + 1e-9 {
                "Al limite della stabilità".into()
            } else {
                "Instabile".into()
            },
            format!("il polo più esterno ha |p| = {}", num(r, 4)),
        ));
        k = k.push(kv("Regione di convergenza", format!("|z| > {}", num(r, 3))));
        k = k.push(
            text("Per un sistema causale la trasformata converge fuori dal polo più esterno: se la regione contiene la circonferenza unitaria, esiste la risposta in frequenza e il sistema è stabile.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        if !self.poles.is_empty() {
            let mut k = column![title("I poli".into())].spacing(5);
            for p in self.poles.iter().filter(|p| p.pair) {
                let f = p.z.arg() / std::f64::consts::TAU * fs;
                let rr = p.z.abs();
                // Smorzamento: la costante di tempo in campioni è −1/ln r.
                let tau = if rr > 0.0 && rr < 1.0 {
                    -1.0 / rr.ln()
                } else {
                    f64::INFINITY
                };
                let bw = if rr > 0.0 {
                    -rr.ln() / std::f64::consts::PI * fs
                } else {
                    0.0
                };
                k = k.push(kv(
                    &format!("{} ∠ {}°", num(rr, 3), num(p.z.arg().to_degrees(), 1)),
                    format!("risuona a {}", hz(f)),
                ));
                if tau.is_finite() {
                    k = k.push(
                        text(format!(
                            "si spegne in ~{} campioni ({}), banda ≈ {}",
                            num(tau, 1),
                            format_si(tau / fs, "s"),
                            hz(2.0 * bw.abs())
                        ))
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                    );
                }
            }
            for p in self.poles.iter().filter(|p| !p.pair) {
                k = k.push(kv(
                    &format!("polo reale {}", num(p.z.re, 3)),
                    if p.z.re >= 0.0 {
                        "passa basso".into()
                    } else {
                        "alterna il segno".into()
                    },
                ));
            }
            k = k.push(
                text("Più un polo è vicino alla circonferenza, più la risonanza è stretta e alta.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
            col = col.push(card(k));
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

/// Un numero in apice: 2 → ², 12 → ¹².
fn sup(n: usize) -> String {
    const D: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    n.to_string()
        .chars()
        .map(|c| D[c.to_digit(10).unwrap_or(0) as usize])
        .collect()
}
