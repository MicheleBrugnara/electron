//! Analizzatore di spettro RF: toni in ingresso, un amplificatore non lineare e un mixer,
//! con le righe d'uscita, il rumore termico e i canali BLE e Wi-Fi.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{
    button, checkbox, column, container, pick_list, row, space, text, text_input, Column,
};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Theme};

use electron_core::units::format_si;
use electron_rf::spectrum::{self, Amplifier, Line, Mixer, Tone};

use super::{field, number, positive, thin};
use crate::export::Surface;
use crate::scope::nice_step;
use crate::{icons, theme, widgets, Message};

/// Uno scenario da cui partire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scenario {
    pub label: &'static str,
    tones: &'static [(f64, f64)],
    amp: Option<(f64, f64, f64, f64)>,
    mixer: Option<(f64, f64, f64)>,
    span: (f64, f64),
}

impl std::fmt::Display for Scenario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

pub const SCENARIOS: [Scenario; 4] = [
    Scenario {
        label: "Due toni: intermodulazione di un LNA",
        tones: &[(2440e6, -30.0), (2441e6, -30.0)],
        amp: Some((15.0, -5.0, 20.0, 1.0)),
        mixer: None,
        span: (2436e6, 2445e6),
    },
    Scenario {
        label: "Due Wi-Fi forti che colpiscono il canale BLE 38",
        tones: &[(2426e6, -80.0), (2437e6, -25.0), (2448e6, -25.0)],
        amp: Some((15.0, -8.0, 15.0, 1.5)),
        mixer: None,
        span: (2395e6, 2490e6),
    },
    Scenario {
        label: "Supereterodina: mixer e frequenza immagine",
        tones: &[(2440e6, -60.0), (2360e6, -60.0)],
        amp: Some((15.0, -5.0, 20.0, 1.0)),
        mixer: Some((2400e6, -6.0, -35.0)),
        span: (0.0, 120e6),
    },
    Scenario {
        label: "Armoniche di un trasmettitore a 0 dBm",
        tones: &[(2440e6, -15.0)],
        amp: Some((15.0, 5.0, 25.0, 4.0)),
        mixer: None,
        span: (0.0, 8e9),
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Scenario(Scenario),
    ToneF(usize, String),
    ToneP(usize, String),
    AddTone,
    RemoveTone(usize),
    Amp(bool),
    Gain(String),
    Iip3(String),
    Iip2(String),
    Nf(String),
    Mixer(bool),
    Lo(String),
    ConvGain(String),
    Leak(String),
    Rbw(String),
    SpanLo(String),
    SpanHi(String),
    Fit,
    Bands(bool),
}

/// Toni, amplificatore, mixer e banda di risoluzione letti dai campi.
type Chain = (Vec<Tone>, Option<Amplifier>, Option<Mixer>, f64);

pub struct SpectrumState {
    tones: Vec<(String, String)>,
    amp_on: bool,
    gain: String,
    iip3: String,
    iip2: String,
    nf: String,
    mixer_on: bool,
    lo: String,
    conv: String,
    leak: String,
    rbw: String,
    span_lo: String,
    span_hi: String,
    bands: bool,
}

impl Default for SpectrumState {
    fn default() -> Self {
        let mut s = SpectrumState {
            tones: Vec::new(),
            amp_on: true,
            gain: String::new(),
            iip3: String::new(),
            iip2: String::new(),
            nf: String::new(),
            mixer_on: false,
            lo: "2.4G".into(),
            conv: "-6".into(),
            leak: "-35".into(),
            rbw: "100k".into(),
            span_lo: String::new(),
            span_hi: String::new(),
            bands: true,
        };
        s.apply(&SCENARIOS[1]);
        s
    }
}

/// dB con il segno, per i campi.
fn db_field(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    format!("{r}")
}

/// Un numero con il prefisso SI che può essere zero (l'inizio dello span).
fn non_negative(s: &str) -> Option<f64> {
    number(s).filter(|v| *v >= 0.0)
}

impl SpectrumState {
    fn apply(&mut self, sc: &Scenario) {
        self.tones = sc
            .tones
            .iter()
            .map(|(f, p)| (field(*f), db_field(*p)))
            .collect();
        if let Some((g, ip3, ip2, nf)) = sc.amp {
            self.amp_on = true;
            self.gain = db_field(g);
            self.iip3 = db_field(ip3);
            self.iip2 = db_field(ip2);
            self.nf = db_field(nf);
        } else {
            self.amp_on = false;
        }
        match sc.mixer {
            Some((lo, g, leak)) => {
                self.mixer_on = true;
                self.lo = field(lo);
                self.conv = db_field(g);
                self.leak = db_field(leak);
            }
            None => self.mixer_on = false,
        }
        self.span_lo = field(sc.span.0);
        self.span_hi = field(sc.span.1);
    }

    fn inputs(&self) -> Option<Chain> {
        let tones = self
            .tones
            .iter()
            .map(|(f, p)| {
                Some(Tone {
                    f: positive(f)?,
                    dbm: number(p)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let amp = if self.amp_on {
            Some(Amplifier {
                gain_db: number(&self.gain)?,
                iip3_dbm: number(&self.iip3)?,
                iip2_dbm: number(&self.iip2)?,
                nf_db: number(&self.nf).filter(|v| *v >= 0.0)?,
            })
        } else {
            None
        };
        let mixer = if self.mixer_on {
            Some(Mixer {
                lo: positive(&self.lo)?,
                gain_db: number(&self.conv)?,
                lo_leak_dbm: number(&self.leak)?,
            })
        } else {
            None
        };
        Some((tones, amp, mixer, positive(&self.rbw)?))
    }

    /// Righe d'uscita e rumore di fondo.
    fn result(&self) -> Option<(Vec<Line>, f64)> {
        let (tones, amp, mixer, rbw) = self.inputs()?;
        let gain = amp.map_or(0.0, |a| a.gain_db) + mixer.map_or(0.0, |m| m.gain_db);
        // Senza amplificatore il "rumore" è quello termico di una sorgente a 50 Ω.
        let nf = amp.map_or(0.0, |a| a.nf_db);
        let floor = spectrum::noise_floor_dbm(rbw, nf, gain);
        let lines = spectrum::output(&tones, amp.as_ref(), mixer.as_ref(), floor - 20.0);
        Some((lines, floor))
    }

    fn span(&self) -> Option<(f64, f64)> {
        let (a, b) = (non_negative(&self.span_lo)?, positive(&self.span_hi)?);
        (b > a).then_some((a, b))
    }

    pub fn update(&mut self, msg: Msg) {
        let set = |v: &mut Vec<(String, String)>, i: usize, f: &dyn Fn(&mut (String, String))| {
            if let Some(t) = v.get_mut(i) {
                f(t);
            }
        };
        match msg {
            Msg::Scenario(sc) => self.apply(&sc),
            Msg::ToneF(i, s) => set(&mut self.tones, i, &|t| t.0 = s.clone()),
            Msg::ToneP(i, s) => set(&mut self.tones, i, &|t| t.1 = s.clone()),
            Msg::AddTone => {
                if self.tones.len() < 6 {
                    let last = self
                        .tones
                        .last()
                        .and_then(|t| positive(&t.0))
                        .unwrap_or(2.44e9);
                    self.tones.push((field(last + 1e6), "-30".into()));
                }
            }
            Msg::RemoveTone(i) => {
                if i < self.tones.len() && self.tones.len() > 1 {
                    self.tones.remove(i);
                }
            }
            Msg::Amp(b) => self.amp_on = b,
            Msg::Gain(s) => self.gain = s,
            Msg::Iip3(s) => self.iip3 = s,
            Msg::Iip2(s) => self.iip2 = s,
            Msg::Nf(s) => self.nf = s,
            Msg::Mixer(b) => self.mixer_on = b,
            Msg::Lo(s) => self.lo = s,
            Msg::ConvGain(s) => self.conv = s,
            Msg::Leak(s) => self.leak = s,
            Msg::Rbw(s) => self.rbw = s,
            Msg::SpanLo(s) => self.span_lo = s,
            Msg::SpanHi(s) => self.span_hi = s,
            Msg::Fit => {
                if let Some((lines, _)) = self.result() {
                    let lo = lines.iter().map(|l| l.f).fold(f64::INFINITY, f64::min);
                    let hi = lines.iter().map(|l| l.f).fold(0.0, f64::max);
                    if lo.is_finite() {
                        let pad = ((hi - lo) * 0.05).max(1e6);
                        self.span_lo = field((lo - pad).max(0.0));
                        self.span_hi = field(hi + pad);
                    }
                }
            }
            Msg::Bands(b) => self.bands = b,
        }
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let sp = |m: Msg| Message::Rf(super::Msg::Spectrum(m));
        let field_row = |label: &'static str,
                         value: &str,
                         ok: bool,
                         unit: &'static str,
                         on: fn(String) -> Msg|
         -> Element<'_, Message> {
            row![
                text(label)
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                text_input("", value)
                    .on_input(move |s| Message::Rf(super::Msg::Spectrum(on(s))))
                    .style(theme::input(ok))
                    .padding([4, 8])
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(90),
                text(unit)
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted)
                    .width(30),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Scenario"));
        col = col.push(
            pick_list(SCENARIOS, None::<Scenario>, move |s| sp(Msg::Scenario(s)))
                .placeholder("Scegli un esempio…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );

        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Segnali in ingresso"));
        for (i, (f, p)) in self.tones.iter().enumerate() {
            col = col.push(
                row![
                    text(format!("f{}", i + 1))
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .width(22),
                    text_input("2.44G", f)
                        .on_input(move |s| sp(Msg::ToneF(i, s)))
                        .style(theme::input(positive(f).is_some()))
                        .padding([4, 6])
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .width(Length::Fill),
                    text("Hz").size(theme::TEXT_XS).style(theme::text_muted),
                    text_input("-30", p)
                        .on_input(move |s| sp(Msg::ToneP(i, s)))
                        .style(theme::input(number(p).is_some()))
                        .padding([4, 6])
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .width(56),
                    text("dBm").size(theme::TEXT_XS).style(theme::text_muted),
                    button(icons::icon(icons::Glyph::Close, 12.0, icons::Tone::Normal))
                        .padding(3)
                        .style(theme::ghost)
                        .on_press_maybe((self.tones.len() > 1).then(|| sp(Msg::RemoveTone(i)))),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        col = col.push(
            button(text("Aggiungi un tono").size(theme::TEXT_SM))
                .padding([4, 10])
                .style(theme::secondary)
                .on_press_maybe((self.tones.len() < 6).then(|| sp(Msg::AddTone))),
        );

        col = col.push(space::vertical().height(4));
        col = col.push(
            checkbox(self.amp_on)
                .label("Amplificatore")
                .on_toggle(move |b| sp(Msg::Amp(b)))
                .text_size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM),
        );
        if self.amp_on {
            col = col.push(field_row(
                "Guadagno",
                &self.gain,
                number(&self.gain).is_some(),
                "dB",
                Msg::Gain,
            ));
            col = col.push(field_row(
                "IIP3",
                &self.iip3,
                number(&self.iip3).is_some(),
                "dBm",
                Msg::Iip3,
            ));
            col = col.push(field_row(
                "IIP2",
                &self.iip2,
                number(&self.iip2).is_some(),
                "dBm",
                Msg::Iip2,
            ));
            col = col.push(field_row(
                "Cifra di rumore",
                &self.nf,
                number(&self.nf).is_some_and(|v| v >= 0.0),
                "dB",
                Msg::Nf,
            ));
        }
        col = col.push(
            checkbox(self.mixer_on)
                .label("Mixer (dopo l'amplificatore)")
                .on_toggle(move |b| sp(Msg::Mixer(b)))
                .text_size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM),
        );
        if self.mixer_on {
            col = col.push(field_row(
                "Oscillatore locale",
                &self.lo,
                positive(&self.lo).is_some(),
                "Hz",
                Msg::Lo,
            ));
            col = col.push(field_row(
                "Guadagno di conversione",
                &self.conv,
                number(&self.conv).is_some(),
                "dB",
                Msg::ConvGain,
            ));
            col = col.push(field_row(
                "Fuga dell'LO",
                &self.leak,
                number(&self.leak).is_some(),
                "dBm",
                Msg::Leak,
            ));
        }

        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Analizzatore"));
        col = col.push(field_row(
            "Da",
            &self.span_lo,
            non_negative(&self.span_lo).is_some(),
            "Hz",
            Msg::SpanLo,
        ));
        col = col.push(field_row(
            "A",
            &self.span_hi,
            self.span().is_some(),
            "Hz",
            Msg::SpanHi,
        ));
        col = col.push(field_row(
            "Banda di risoluzione",
            &self.rbw,
            positive(&self.rbw).is_some(),
            "Hz",
            Msg::Rbw,
        ));
        col = col.push(
            row![
                button(text("Mostra tutte le righe").size(theme::TEXT_SM))
                    .padding([4, 10])
                    .style(theme::secondary)
                    .on_press(sp(Msg::Fit)),
                space::horizontal(),
            ]
            .align_y(Alignment::Center),
        );
        col = col.push(
            checkbox(self.bands)
                .label("canali BLE e Wi-Fi")
                .on_toggle(move |b| sp(Msg::Bands(b)))
                .text_size(theme::TEXT_SM),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let (lines, floor) = self.result().unwrap_or((Vec::new(), -100.0));
        let (lo, hi) = self.span().unwrap_or((2.4e9, 2.4835e9));
        let toolbar = row![
            icons::icon(icons::Glyph::Antenna, 16.0, icons::Tone::Accent),
            text("Analizzatore di spettro")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Teoria",
                icons::Tone::Normal,
                Some(Message::ShowSheet("spettro-rf")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let plot = SpectrumPlot {
            lines,
            floor,
            lo,
            hi,
            bands: self.bands,
            valid: self.inputs().is_some() && self.span().is_some(),
        };
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                plot,
                "spettro",
                Length::Fill,
                Length::Fill
            ))
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0
            })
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
        let Some((lines, floor)) = self.result() else {
            col = col.push(
                text("Correggi i campi in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let kv = |k: String, v: String| -> Element<'static, Message> {
            row![
                text(k)
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                text(v).size(theme::TEXT_SM).font(theme::MONO),
            ]
            .spacing(8)
            .into()
        };
        let title = |s: &str| {
            text(s.to_string())
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD)
        };
        let (tones, amp, mixer, rbw) = self.inputs().expect("result è Some");

        // Riepilogo della catena.
        let mut card = column![title("Catena")].spacing(5);
        if let Some(a) = amp {
            let pin_max = tones
                .iter()
                .map(|t| t.dbm)
                .fold(f64::NEG_INFINITY, f64::max);
            card = card.push(kv(
                "OIP3".into(),
                format!("{:.1} dBm", a.iip3_dbm + a.gain_db),
            ));
            card = card.push(kv(
                "P1dB d'ingresso (stima)".into(),
                format!("{:.1} dBm", a.ip1db_dbm()),
            ));
            if pin_max > a.ip1db_dbm() - 3.0 {
                card = card.push(
                    text(
                        "Un ingresso è vicino alla compressione: il modello del terzo ordine \
                          qui è solo indicativo.",
                    )
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
                );
            }
        }
        if let Some(m) = mixer {
            if let Some(t) = tones.first() {
                let image = 2.0 * m.lo - t.f;
                card = card.push(kv("IF di f1".into(), freq((t.f - m.lo).abs())));
                card = card.push(kv("Frequenza immagine di f1".into(), freq(image.abs())));
            }
            // Due segnali diversi che finiscono sulla stessa IF.
            let firsts: Vec<&Line> = lines.iter().filter(|l| l.order == 1).collect();
            for (i, a) in firsts.iter().enumerate() {
                if let Some(b) = firsts[i + 1..].iter().find(|b| (b.f - a.f).abs() < 1.0) {
                    card = card.push(
                        text(format!(
                            "{} e {} escono entrambi a {}: uno è l'immagine dell'altro, e dopo \
                             il mixer non si separano più. Va filtrato prima.",
                            a.label,
                            b.label,
                            freq(a.f)
                        ))
                        .size(theme::TEXT_SM)
                        .style(theme::text_danger),
                    );
                    break;
                }
            }
        }
        card = card.push(kv(
            format!("Rumore di fondo (RBW {})", format_si(rbw, "Hz")),
            format!("{floor:.1} dBm"),
        ));
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        // Le righe più forti.
        let mut sorted = lines.clone();
        sorted.sort_by(|a, b| b.dbm.total_cmp(&a.dbm));
        let mut card = column![title("Righe d'uscita")].spacing(4);
        let top = sorted.first().map_or(0.0, |l| l.dbm);
        for l in sorted.iter().take(14) {
            card = card.push(
                row![
                    text(l.label.clone())
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .style(order_style(l.order))
                        .width(Length::Fill),
                    text(freq(l.f))
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .style(theme::text_secondary),
                    text(format!("{:.1}", l.dbm))
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .width(52)
                        .align_x(Alignment::End),
                    text(format!("{:.0} dBc", l.dbm - top))
                        .size(theme::TEXT_XS)
                        .font(theme::MONO)
                        .style(theme::text_muted)
                        .width(56)
                        .align_x(Alignment::End),
                ]
                .spacing(8),
            );
        }
        if sorted.len() > 14 {
            card = card.push(
                text(format!("… e altre {} righe più deboli", sorted.len() - 14))
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
        }
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        // Che cosa cade sui canali BLE.
        let hits: Vec<&Line> = lines
            .iter()
            .filter(|l| l.order > 1 && ble_channel(l.f).is_some() && l.dbm > floor)
            .collect();
        if !hits.is_empty() {
            let mut card = column![title("Disturbi sui canali BLE")].spacing(4);
            for l in hits.iter().take(6) {
                let (ch, adv) = ble_channel(l.f).expect("filtrato");
                card = card.push(kv(
                    format!(
                        "{} sul canale {ch}{}",
                        l.label,
                        if adv { " (advertising)" } else { "" }
                    ),
                    format!("{:.1} dBm", l.dbm),
                ));
            }
            card = card.push(
                text(
                    "Un prodotto d'intermodulazione sopra il segnale utile non si toglie con \
                      un filtro: è nella stessa banda. Serve un LNA più lineare (IIP3 più alto) \
                      o meno guadagno davanti.",
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
            col = col.push(
                container(card)
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

/// Una frequenza leggibile con tutte le cifre utili: "2426 MHz", "7,32 GHz".
pub fn freq(f: f64) -> String {
    let (v, u) = if f >= 10e9 {
        (f / 1e9, "GHz")
    } else if f >= 1e6 {
        (f / 1e6, "MHz")
    } else if f >= 1e3 {
        (f / 1e3, "kHz")
    } else {
        (f, "Hz")
    };
    let mut s = format!("{v:.3}");
    s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    format!("{} {u}", s.replace('.', ","))
}

fn order_style(order: u32) -> fn(&Theme) -> iced::widget::text::Style {
    match order {
        0 => theme::text_muted,
        1 => |_| iced::widget::text::Style::default(),
        2 => theme::text_secondary,
        _ => theme::text_danger,
    }
}

/// Il canale BLE (0–39, numerazione RF da 2402 MHz a passi di 2 MHz) entro ±1 MHz da `f`,
/// e se è un canale di advertising. Restituisce il numero di canale logico del BLE.
pub fn ble_channel(f: f64) -> Option<(u32, bool)> {
    let k = ((f - 2402e6) / 2e6).round();
    if !(0.0..=39.0).contains(&k) || (f - (2402e6 + k * 2e6)).abs() > 1e6 {
        return None;
    }
    let k = k as u32;
    // 2402 → 37, 2426 → 38, 2480 → 39; gli altri sono i canali dati 0–36.
    Some(match k {
        0 => (37, true),
        12 => (38, true),
        39 => (39, true),
        k if k < 12 => (k - 1, false),
        k => (k - 2, false),
    })
}

/// Colori per ordine del prodotto.
fn line_color(order: u32) -> Color {
    match order {
        0 => Color::from_rgb(0.6, 0.65, 0.72),
        1 => theme::CHANNELS[0],
        2 => Color::from_rgb(0.204, 0.827, 0.6),
        3 => Color::from_rgb(0.973, 0.443, 0.443),
        _ => Color::from_rgb(0.753, 0.518, 0.988),
    }
}

struct SpectrumPlot {
    lines: Vec<Line>,
    floor: f64,
    lo: f64,
    hi: f64,
    bands: bool,
    valid: bool,
}

#[derive(Default)]
struct PlotState {
    hover: Option<Point>,
}

impl SpectrumPlot {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        state: &PlotState,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        use iced::widget::text::Alignment as A;
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.65,
            ..text_color
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.14);
        let label = |frame: &mut S, s: String, p: Point, c: Color, ax, size: f32| {
            frame.fill_text(Text {
                content: s,
                position: p,
                color: c,
                size: size.into(),
                font: theme::MONO,
                align_x: ax,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        if !self.valid {
            label(
                frame,
                "Correggi i campi in rosso a sinistra.".into(),
                Point::new(14.0, 16.0),
                muted,
                A::Left,
                13.0,
            );
            return;
        }
        let plot = Rectangle {
            x: 64.0,
            y: 40.0,
            width: bounds.width - 64.0 - 30.0,
            height: bounds.height - 40.0 - 26.0,
        };
        // Asse verticale: 10 dB per divisione, dal rumore (meno un margine) alla riga più
        // alta.
        let top_line = self
            .lines
            .iter()
            .filter(|l| l.f >= self.lo && l.f <= self.hi)
            .map(|l| l.dbm)
            .fold(self.floor, f64::max);
        let y_hi = ((top_line + 5.0) / 10.0).ceil() * 10.0;
        let y_lo = ((self.floor - 15.0) / 10.0).floor() * 10.0;
        let y_lo = y_lo.max(y_hi - 160.0);
        let sy =
            |v: f64| plot.y + ((y_hi - v.clamp(y_lo, y_hi)) / (y_hi - y_lo)) as f32 * plot.height;
        let sx = |f: f64| plot.x + ((f - self.lo) / (self.hi - self.lo)) as f32 * plot.width;

        // Canali BLE e Wi-Fi.
        if self.bands {
            for (c, f, w, name) in [
                (1, 2412e6, 22e6, "Wi-Fi 1"),
                (6, 2437e6, 22e6, "Wi-Fi 6"),
                (11, 2462e6, 22e6, "Wi-Fi 11"),
            ] {
                let _ = c;
                let (a, b) = (sx(f - w / 2.0), sx(f + w / 2.0));
                if b < plot.x || a > plot.x + plot.width || b - a < 2.0 {
                    continue;
                }
                let (a, b) = (a.max(plot.x), b.min(plot.x + plot.width));
                frame.fill_rectangle(
                    Point::new(a, plot.y),
                    iced::Size::new(b - a, plot.height),
                    Color::from_rgba(0.38, 0.65, 0.98, 0.07),
                );
                if b - a > 40.0 {
                    label(
                        frame,
                        name.into(),
                        Point::new((a + b) / 2.0, plot.y + plot.height - 10.0),
                        Color::from_rgba(0.38, 0.65, 0.98, 0.8),
                        A::Center,
                        10.0,
                    );
                }
            }
            for k in 0..40 {
                let f = 2402e6 + k as f64 * 2e6;
                let x = sx(f);
                if x < plot.x || x > plot.x + plot.width {
                    continue;
                }
                let adv = matches!(k, 0 | 12 | 39);
                let half = (sx(f + 1e6) - x).max(0.5);
                frame.fill_rectangle(
                    Point::new(x - half, plot.y),
                    iced::Size::new(2.0 * half, if adv { 14.0 } else { 6.0 }),
                    if adv {
                        Color::from_rgba(0.98, 0.8, 0.08, 0.7)
                    } else {
                        Color::from_rgba(0.98, 0.8, 0.08, 0.25)
                    },
                );
                if adv && half > 1.5 {
                    let ch = match k {
                        0 => 37,
                        12 => 38,
                        _ => 39,
                    };
                    label(
                        frame,
                        format!("{ch}"),
                        Point::new(x, plot.y + 22.0),
                        Color::from_rgba(0.98, 0.8, 0.08, 0.9),
                        A::Center,
                        10.0,
                    );
                }
            }
        }

        // Griglia.
        let mut v = y_lo;
        while v <= y_hi + 1e-9 {
            let y = sy(v);
            frame.stroke(
                &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            label(
                frame,
                format!("{v:.0}"),
                Point::new(plot.x - 6.0, y),
                muted,
                A::Right,
                11.0,
            );
            v += 10.0;
        }
        label(
            frame,
            "dBm".into(),
            Point::new(plot.x - 6.0, plot.y - 14.0),
            muted,
            A::Right,
            11.0,
        );
        let step = nice_step((self.hi - self.lo) / 8.0);
        let mut f = (self.lo / step).ceil() * step;
        while f <= self.hi + step * 1e-6 {
            let x = sx(f);
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            label(
                frame,
                format_si(f, "Hz"),
                Point::new(x, plot.y + plot.height + 12.0),
                muted,
                A::Center,
                11.0,
            );
            f += step;
        }
        frame.stroke(
            &Path::rectangle(Point::new(plot.x, plot.y), plot.size()),
            Stroke::default()
                .with_color(Color::from_rgba(0.6, 0.7, 0.8, 0.3))
                .with_width(1.0),
        );

        // Rumore di fondo, con un po' di "erba".
        let floor_y = sy(self.floor);
        let grass = Path::new(|b| {
            let n = (plot.width / 3.0) as usize;
            for i in 0..=n {
                let x = plot.x + i as f32 * plot.width / n as f32;
                // Rumore pseudo-casuale ma stabile tra un disegno e l'altro.
                let r = ((i as f32 * 12.9898).sin() * 43758.547).fract().abs();
                let y = floor_y + (r - 0.5) * 6.0;
                if i == 0 {
                    b.move_to(Point::new(x, y));
                } else {
                    b.line_to(Point::new(x, y));
                }
            }
        });
        frame.stroke(
            &grass,
            Stroke::default()
                .with_color(Color::from_rgba(0.75, 0.8, 0.88, 0.45))
                .with_width(1.0),
        );
        label(
            frame,
            format!("rumore {:.0} dBm", self.floor),
            Point::new(plot.x + plot.width - 4.0, floor_y - 10.0),
            muted,
            A::Right,
            10.5,
        );

        // Le righe: picchi larghi quanto lo schermo permette.
        let mut placed: Vec<(f32, f32)> = Vec::new();
        let mut visible: Vec<&Line> = self
            .lines
            .iter()
            .filter(|l| l.f >= self.lo && l.f <= self.hi && l.dbm > y_lo)
            .collect();
        visible.sort_by(|a, b| b.dbm.total_cmp(&a.dbm));
        for l in &visible {
            let x = sx(l.f);
            let y = sy(l.dbm);
            let c = line_color(l.order);
            let peak = Path::new(|b| {
                b.move_to(Point::new(x - 4.0, floor_y));
                b.quadratic_curve_to(Point::new(x - 1.0, floor_y - 2.0), Point::new(x, y));
                b.quadratic_curve_to(
                    Point::new(x + 1.0, floor_y - 2.0),
                    Point::new(x + 4.0, floor_y),
                );
            });
            frame.fill(&peak, Color { a: 0.25, ..c });
            frame.stroke(&peak, Stroke::default().with_color(c).with_width(1.6));
            // Etichetta, se non si sovrappone a un'altra.
            // Le righe alla stessa frequenza condividono l'etichetta.
            let names: Vec<&str> = visible
                .iter()
                .filter(|o| (o.f - l.f).abs() < 1.0)
                .map(|o| o.label.as_str())
                .collect();
            let name = names.join(" · ");
            let w = name.chars().count() as f32 * 6.4 + 6.0;
            let free = placed
                .iter()
                .all(|(px, py)| (px - x).abs() > w || (py - (y - 12.0)).abs() > 13.0);
            if free && y - 12.0 > plot.y + 6.0 {
                label(frame, name, Point::new(x, y - 12.0), c, A::Center, 10.5);
                placed.push((x, y - 12.0));
            }
        }

        // Legenda.
        let mut lx = plot.x + 4.0;
        for (o, s) in [(1, "segnali"), (2, "2° ordine"), (3, "3° ordine")] {
            frame.fill(
                &Path::circle(Point::new(lx + 4.0, 16.0), 4.0),
                line_color(o),
            );
            label(
                frame,
                s.into(),
                Point::new(lx + 12.0, 16.0),
                muted,
                A::Left,
                11.0,
            );
            lx += 90.0;
        }

        // Marcatore sotto il mouse: la riga più vicina.
        if let Some(p) = state.hover.filter(|p| plot.contains(*p)) {
            let f = self.lo + ((p.x - plot.x) / plot.width) as f64 * (self.hi - self.lo);
            let near = visible
                .iter()
                .min_by(|a, b| (a.f - f).abs().total_cmp(&(b.f - f).abs()))
                .filter(|l| (sx(l.f) - p.x).abs() < 12.0);
            let content = match near {
                Some(l) => format!("{}  {}  {:.1} dBm", l.label, format_si(l.f, "Hz"), l.dbm),
                None => format_si(f, "Hz"),
            };
            frame.stroke(
                &Path::line(
                    Point::new(p.x, plot.y),
                    Point::new(p.x, plot.y + plot.height),
                ),
                Stroke::default()
                    .with_color(Color {
                        a: 0.35,
                        ..text_color
                    })
                    .with_width(1.0),
            );
            label(
                frame,
                content,
                Point::new(bounds.width - 18.0, 16.0),
                text_color,
                A::Right,
                12.0,
            );
        }
    }
}

impl canvas::Program<Message> for SpectrumPlot {
    type State = PlotState;

    fn update(
        &self,
        state: &mut PlotState,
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
        state: &PlotState,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canali_ble() {
        assert_eq!(ble_channel(2402e6), Some((37, true)));
        assert_eq!(ble_channel(2404e6), Some((0, false)));
        assert_eq!(ble_channel(2426e6), Some((38, true)));
        assert_eq!(ble_channel(2428e6), Some((11, false)));
        assert_eq!(ble_channel(2480e6), Some((39, true)));
        assert_eq!(ble_channel(2478e6), Some((36, false)));
        assert_eq!(ble_channel(2490e6), None);
    }

    #[test]
    fn lo_scenario_wifi_colpisce_il_canale_38() {
        let s = SpectrumState::default();
        let (lines, _) = s.result().unwrap();
        let im = lines
            .iter()
            .find(|l| (l.f - 2426e6).abs() < 1.0 && l.order == 3)
            .expect("c'è 2f1−f2 a 2426 MHz");
        // È più forte del segnale BLE amplificato (−65 dBm).
        assert!(im.dbm > -65.0, "{}", im.dbm);
    }
}

crate::paintable!(SpectrumPlot, PlotState);
