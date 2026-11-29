//! Campionamento e quantizzazione: il teorema di Nyquist, l'aliasing, la ricostruzione
//! dai campioni e il rumore di un convertitore a N bit.

use iced::widget::{canvas, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_core::units::{format_si, parse_si};
use electron_dsp::sampling::{
    alias, enob, nyquist_zone, reconstruct, sqnr_db, Quantizer, Reconstruction,
};
use electron_dsp::signal::{generate, Component, Shape};
use electron_dsp::spectrum::spectrum;
use electron_dsp::window::Window;

use super::chart::{Chart, Marker, Region, Series};
use super::{hz, num_short};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::thin;
use crate::{icons, theme, widgets, Message};

const RECON_COLOR: Color = Color::from_rgb(0.42, 0.88, 0.55);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
}

impl std::fmt::Display for Wave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Wave::Sine => "Sinusoide",
            Wave::Square => "Onda quadra",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recon(pub Reconstruction);

impl std::fmt::Display for Recon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Reconstruction::ZeroOrderHold => "Mantenimento (DAC)",
            Reconstruction::Linear => "Lineare",
            Reconstruction::Sinc => "Sinc ideale",
        })
    }
}

const RECONS: [Recon; 3] = [
    Recon(Reconstruction::Sinc),
    Recon(Reconstruction::ZeroOrderHold),
    Recon(Reconstruction::Linear),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bits(pub Option<u32>);

impl std::fmt::Display for Bits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Nessuna"),
            Some(b) => write!(f, "{b} bit"),
        }
    }
}

const BITS: [Bits; 10] = [
    Bits(None),
    Bits(Some(1)),
    Bits(Some(2)),
    Bits(Some(3)),
    Bits(Some(4)),
    Bits(Some(6)),
    Bits(Some(8)),
    Bits(Some(12)),
    Bits(Some(16)),
    Bits(Some(24)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dither(pub bool);

impl std::fmt::Display for Dither {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0 { "Triangolare ±1 LSB" } else { "No" })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example(usize);

/// Nome, forma, frequenza, fs, bit, dither.
type ExampleDef = (&'static str, Wave, f64, f64, Option<u32>, bool);

const EXAMPLES: [ExampleDef; 8] = [
    (
        "Sotto Nyquist: 3 kHz a 20 kHz",
        Wave::Sine,
        3000.0,
        20000.0,
        None,
        false,
    ),
    (
        "Ruota del carro: 9,5 kHz a 10 kHz",
        Wave::Sine,
        9500.0,
        10000.0,
        None,
        false,
    ),
    (
        "Esattamente a fs/2",
        Wave::Sine,
        5000.0,
        10000.0,
        None,
        false,
    ),
    (
        "Oltre fs: 11 kHz a 10 kHz",
        Wave::Sine,
        11000.0,
        10000.0,
        None,
        false,
    ),
    (
        "Onda quadra: armoniche ripiegate",
        Wave::Square,
        1500.0,
        20000.0,
        None,
        false,
    ),
    (
        "Convertitore a 3 bit",
        Wave::Sine,
        1000.0,
        48000.0,
        Some(3),
        false,
    ),
    (
        "3 bit con dither",
        Wave::Sine,
        1000.0,
        48000.0,
        Some(3),
        true,
    ),
    (
        "Audio CD: 16 bit a 44,1 kHz",
        Wave::Sine,
        1000.0,
        44100.0,
        Some(16),
        false,
    ),
];

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(EXAMPLES[self.0].0)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    Wave(Wave),
    Freq(String),
    Amp(String),
    Fs(String),
    Recon(Recon),
    Bits(Bits),
    Dither(Dither),
}

pub struct SamplingState {
    wave: Wave,
    freq: String,
    amp: String,
    fs: String,
    recon: Reconstruction,
    bits: Option<u32>,
    dither: bool,
}

impl Default for SamplingState {
    fn default() -> Self {
        let mut s = SamplingState {
            wave: Wave::Sine,
            freq: String::new(),
            amp: "0,9".into(),
            fs: String::new(),
            recon: Reconstruction::Sinc,
            bits: None,
            dither: false,
        };
        s.update(Msg::Example(Example(1)));
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Sampling(msg))
}

pub fn example(n: usize) -> Msg {
    Msg::Example(Example(n % EXAMPLES.len()))
}

fn pos(s: &str) -> Option<f64> {
    parse_si(s.trim()).filter(|v| *v > 0.0 && v.is_finite())
}

/// Le righe dello spettro del segnale analogico: frequenza e ampiezza di picco.
fn lines(wave: Wave, f: f64, amp: f64, up_to: f64) -> Vec<(f64, f64)> {
    match wave {
        Wave::Sine => vec![(f, amp)],
        Wave::Square => (1..)
            .step_by(2)
            .map(|k| (k as f64 * f, 4.0 * amp / (std::f64::consts::PI * k as f64)))
            .take_while(|(fk, _)| *fk <= up_to)
            .take(40)
            .collect(),
    }
}

struct Params {
    f: f64,
    amp: f64,
    fs: f64,
}

impl SamplingState {
    fn params(&self) -> Option<Params> {
        let f = pos(&self.freq)?;
        let amp = pos(&self.amp)?.min(10.0);
        let fs = pos(&self.fs)?;
        (f < 1e9 && fs < 1e9).then_some(Params { f, amp, fs })
    }

    fn component(&self, p: &Params) -> Component {
        Component {
            shape: match self.wave {
                Wave::Sine => Shape::Sine,
                Wave::Square => Shape::Square,
            },
            freq: p.f,
            amp: p.amp,
            phase: 0.0,
        }
    }

    fn quantizer(&self) -> Option<Quantizer> {
        self.bits.map(|bits| Quantizer {
            bits,
            full_scale: 1.0,
            dither: self.dither,
        })
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Example(e) => {
                let (_, wave, f, fs, bits, dither) = EXAMPLES[e.0];
                self.wave = wave;
                self.freq = num_short(f);
                self.fs = num_short(fs);
                // Il livello più alto è un LSB sotto il fondo scala: con pochi bit si resta
                // sotto per non tosare.
                self.amp = match bits {
                    Some(b) if b <= 6 => "0,7",
                    Some(_) => "0,99",
                    None => "0,9",
                }
                .into();
                self.bits = bits;
                self.dither = dither;
                self.recon = Reconstruction::Sinc;
            }
            Msg::Wave(w) => self.wave = w,
            Msg::Freq(s) => self.freq = s,
            Msg::Amp(s) => self.amp = s,
            Msg::Fs(s) => self.fs = s,
            Msg::Recon(r) => self.recon = r.0,
            Msg::Bits(b) => self.bits = b.0,
            Msg::Dither(d) => self.dither = d.0,
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let pick_row =
            |label: &'static str, el: Element<'static, Message>| -> Element<'static, Message> {
                row![
                    text(label)
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary)
                        .width(Length::Fill),
                    el,
                ]
                .align_y(Alignment::Center)
                .into()
            };
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Segnale analogico"));
        col = col.push(
            pick_list(
                (0..EXAMPLES.len()).map(Example).collect::<Vec<_>>(),
                None::<Example>,
                |e| m(Msg::Example(e)),
            )
            .placeholder("Esempi…")
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(pick_row(
            "Forma",
            pick_list([Wave::Sine, Wave::Square], Some(self.wave), |w| {
                m(Msg::Wave(w))
            })
            .width(170)
            .padding([4, 8])
            .text_size(theme::TEXT_SM)
            .into(),
        ));
        col = col.push(field_row(
            "Frequenza",
            &self.freq,
            pos(&self.freq).is_some(),
            "Hz",
            |s| m(Msg::Freq(s)),
        ));
        col = col.push(field_row(
            "Ampiezza di picco",
            &self.amp,
            pos(&self.amp).is_some(),
            "V",
            |s| m(Msg::Amp(s)),
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Campionamento"));
        col = col.push(field_row(
            "Frequenza fs",
            &self.fs,
            pos(&self.fs).is_some(),
            "Hz",
            |s| m(Msg::Fs(s)),
        ));
        col = col.push(pick_row(
            "Ricostruzione",
            pick_list(RECONS, Some(Recon(self.recon)), |r| m(Msg::Recon(r)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Quantizzazione"));
        col = col.push(pick_row(
            "Convertitore",
            pick_list(BITS, Some(Bits(self.bits)), |b| m(Msg::Bits(b)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));
        col = col.push(pick_row(
            "Dither",
            pick_list(
                [Dither(false), Dither(true)],
                Some(Dither(self.dither)),
                |d| m(Msg::Dither(d)),
            )
            .width(170)
            .padding([4, 8])
            .text_size(theme::TEXT_SM)
            .into(),
        ));
        col = col.push(
            text("Fondo scala ±1 V. Una frequenza sopra fs/2 non sparisce: ricade sotto fs/2 come se fosse un'altra. Per questo davanti a ogni convertitore c'è un filtro anti-aliasing.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Campionamento e quantizzazione")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Campionamento",
                icons::Tone::Normal,
                Some(Message::ShowSheet("campionamento")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let Some(p) = self.params() else {
            return column![
                container(toolbar).padding([8, 12]),
                container(
                    text("Correggi i valori in rosso.")
                        .size(theme::TEXT_MD)
                        .style(theme::text_secondary)
                )
                .center(Length::Fill)
            ]
            .into();
        };
        let comp = self.component(&p);
        let fa = alias(p.f, p.fs).max(p.fs * 1e-3);
        let n_show = ((2.2 * p.fs / fa).ceil() as usize).clamp(24, 160);
        let t_show = n_show as f64 / p.fs;

        // Il segnale analogico, fitto.
        let dense = 1500;
        let analog_at = |t: f64| {
            let c = comp;
            let cyc = c.freq * t;
            let frac = cyc - cyc.floor();
            c.amp
                * match c.shape {
                    Shape::Square => {
                        if frac < 0.5 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    _ => (2.0 * std::f64::consts::PI * cyc).sin(),
                }
        };
        // I campioni, con un margine per la ricostruzione sinc.
        let margin = 200usize;
        let raw: Vec<f64> = (0..n_show + 2 * margin)
            .map(|k| analog_at((k as f64 - margin as f64) / p.fs))
            .collect();
        let quant = self.quantizer();
        let samples = match quant {
            Some(q) => q.quantize(&raw),
            None => raw,
        };
        let mut tc = Chart::new((0.0, t_show * 1e3), (-1.0, 1.0));
        tc.series.push(Series::line(
            "analogico",
            Color {
                a: 0.55,
                ..theme::CHANNELS[1]
            },
            (0..=dense)
                .map(|i| {
                    let t = t_show * i as f64 / dense as f64;
                    (t * 1e3, analog_at(t))
                })
                .collect(),
        ));
        tc.series.push(Series::line(
            "ricostruito",
            RECON_COLOR,
            (0..=dense)
                .map(|i| {
                    let t = t_show * i as f64 / dense as f64;
                    let ti = t * p.fs + margin as f64;
                    (t * 1e3, reconstruct(&samples, ti, self.recon))
                })
                .collect(),
        ));
        tc.series.push(Series::stem(
            "campioni",
            theme::CHANNELS[0],
            (0..=n_show)
                .map(|k| (k as f64 / p.fs * 1e3, samples[k + margin]))
                .collect(),
        ));
        tc = tc.fit_y();
        tc.x_fmt = |v| format!("{} ms", num_short(v));
        tc.header = format!(
            "Nel tempo · {} campioni a {} · in verde il segnale ricostruito",
            n_show,
            hz(p.fs)
        );

        // Dove finiscono le frequenze.
        let x_max = (p.f * 1.15).max(1.6 * p.fs);
        let lns = lines(self.wave, p.f, p.amp, x_max);
        let mut fc = Chart::new(
            (0.0, x_max),
            (0.0, lns.iter().fold(0.0f64, |m, l| m.max(l.1)) * 1.15),
        );
        fc.regions.push(Region {
            x: (0.0, p.fs / 2.0),
            y: (f64::NEG_INFINITY, f64::INFINITY),
            color: Color::from_rgba(0.3, 0.85, 0.45, 0.08),
        });
        let mut k = 1;
        while k as f64 * p.fs / 2.0 <= x_max {
            fc.markers.push(Marker {
                x: k as f64 * p.fs / 2.0,
                label: match k {
                    1 => "fs/2".into(),
                    2 => "fs".into(),
                    k if k % 2 == 0 => format!("{}fs", k / 2),
                    k => format!("{k}fs/2"),
                },
                color: Color::from_rgba(0.85, 0.9, 1.0, 0.4),
            });
            k += 1;
        }
        fc.series
            .push(Series::stem("analogico", theme::CHANNELS[1], lns.clone()));
        fc.series.push(Series::stem(
            "dopo il campionamento",
            theme::CHANNELS[0],
            lns.iter()
                .filter(|(f, _)| *f > p.fs / 2.0)
                .map(|(f, a)| (alias(*f, p.fs), *a))
                .collect(),
        ));
        fc.x_fmt = hz;
        fc.header = "Dove finiscono le frequenze · in verde la banda fino a fs/2".into();

        // Lo spettro dei campioni veri (con quantizzazione).
        let n = 4096;
        let x = generate(&[comp], 0.0, 0.0, p.fs, n);
        let xq = match quant {
            Some(q) => q.quantize(&x),
            None => x.clone(),
        };
        let s = spectrum(&xq, Window::BlackmanHarris, n);
        let db: Vec<(f64, f64)> = s
            .freqs
            .iter()
            .zip(&s.amp)
            .map(|(f, a)| (f * p.fs, 20.0 * a.max(1e-9).log10()))
            .collect();
        let floor = db.iter().fold(0.0f64, |m, v| m.min(v.1)).max(-180.0);
        let mut sc = Chart::new((0.0, p.fs / 2.0), ((floor - 10.0).min(-60.0), 10.0));
        sc.series.push(Series::line("", theme::CHANNELS[0], db));
        sc.x_fmt = hz;
        sc.y_fmt = |v| format!("{} dB", num_short(v));
        sc.header = format!(
            "Spettro dei campioni · {} punti · Blackman-Harris{}",
            n,
            match quant {
                Some(q) => format!(" · {} bit", q.bits),
                None => String::new(),
            }
        );

        let pad = iced::Padding {
            top: 0.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        };
        column![
            container(toolbar).padding([8, 12]),
            container(canvas(tc).width(Length::Fill).height(Length::Fill))
                .padding(pad)
                .height(Length::FillPortion(3)),
            container(canvas(fc).width(Length::Fill).height(Length::Fill))
                .padding(pad)
                .height(Length::FillPortion(2)),
            container(canvas(sc).width(Length::Fill).height(Length::Fill))
                .padding(pad)
                .height(Length::FillPortion(2)),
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
        let Some(p) = self.params() else {
            return thin(iced::widget::scrollable(col)).into();
        };
        let fa = alias(p.f, p.fs);
        let mut k = column![title("Campionamento".into())].spacing(5);
        k = k.push(kv("Frequenza di Nyquist fs/2", hz(p.fs / 2.0)));
        k = k.push(kv("Frequenza del segnale", hz(p.f)));
        k = k.push(kv(
            "Zona di Nyquist",
            format!("{}", nyquist_zone(p.f, p.fs)),
        ));
        k = k.push(kv("Frequenza apparente", hz(fa)));
        let msg = if (p.f - p.fs / 2.0).abs() < 1e-9 * p.fs {
            "Esattamente a fs/2: i campioni cadono dove capita (qui sugli zeri) e l'ampiezza non si può ricostruire. Serve fs strettamente maggiore di 2f.".to_string()
        } else if p.f < p.fs / 2.0 {
            "Nyquist è rispettato: dai campioni si ricostruisce il segnale esatto.".to_string()
        } else {
            format!(
                "Aliasing: i campioni sono identici a quelli di un tono a {}. Dopo il convertitore non c'è modo di distinguerli.",
                hz(fa)
            )
        };
        k = k.push(text(msg).size(theme::TEXT_XS).style(theme::text_muted));
        col = col.push(card(k));

        if self.wave == Wave::Square {
            let lns = lines(self.wave, p.f, p.amp, 20.0 * p.fs);
            let mut k = column![title("Armoniche dell'onda quadra".into())].spacing(5);
            for (i, (f, a)) in lns.iter().take(8).enumerate() {
                k = k.push(kv(
                    &format!("{}ª  {}", 2 * i + 1, hz(*f)),
                    if *f < p.fs / 2.0 {
                        format!("{} V", num(*a, 3))
                    } else {
                        format!("→ {}", hz(alias(*f, p.fs)))
                    },
                ));
            }
            k = k.push(
                text("L'onda quadra ha armoniche dispari infinite: quelle sopra fs/2 ricadono in mezzo alle altre, a frequenze che non sono multiple della fondamentale.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
            col = col.push(card(k));
        }

        if let Some(q) = self.quantizer() {
            let n = 4096;
            let x = generate(&[self.component(&p)], 0.0, 0.0, p.fs, n);
            let s = sqnr_db(&x, &q.quantize(&x));
            let mut k = column![title(format!("Convertitore a {} bit", q.bits))].spacing(5);
            k = k.push(kv("Livelli", format!("{}", 1u64 << q.bits.min(62))));
            k = k.push(kv("Passo (LSB)", format_si(q.lsb(), "V")));
            k = k.push(kv(
                "SQNR ideale 6,02·N + 1,76",
                format!("{} dB", num(q.ideal_sqnr_db(), 1)),
            ));
            k = k.push(kv("SQNR misurato", format!("{} dB", num(s, 1))));
            k = k.push(kv("Bit effettivi (ENOB)", num(enob(s), 2)));
            k = k.push(
                text(if q.dither {
                    "Il dither aggiunge un po' di rumore prima di arrotondare: l'errore diventa rumore piatto, scorrelato dal segnale, e le armoniche spariscono. Si perdono circa 4,8 dB."
                } else if q.bits <= 6 {
                    "Con pochi bit l'errore segue il segnale: non è rumore ma distorsione, con armoniche ben visibili nello spettro. Prova il dither."
                } else {
                    "Ogni bit in più vale 6 dB. La formula vale per una sinusoide a fondo scala: un segnale più piccolo perde bit effettivi."
                })
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
            col = col.push(card(k));
        }

        let mut k = column![title("Ricostruzione".into())].spacing(5);
        k = k.push(
            text(match self.recon {
                Reconstruction::Sinc => "La somma di sinc centrate sui campioni è il filtro passa-basso ideale a fs/2: ridà il segnale esatto se rispetta Nyquist, altrimenti ridà il suo alias.",
                Reconstruction::ZeroOrderHold => "Il DAC tiene ogni valore fino al successivo: a gradini. Le copie dello spettro attorno a fs restano, attenuate dal sinc del mantenimento: serve un filtro dopo il DAC.",
                Reconstruction::Linear => "Unire i punti con segmenti è comodo ma non esatto: vicino a fs/2 l'ampiezza cala e la forma si deforma.",
            })
            .size(theme::TEXT_SM)
            .style(theme::text_secondary),
        );
        col = col.push(card(k));
        thin(iced::widget::scrollable(col)).into()
    }
}
