//! Lo spettrogramma (STFT): come cambia lo spettro nel tempo, e il compromesso tra
//! risoluzione in tempo e in frequenza.

use iced::widget::{canvas, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Element, Length};

use electron_core::units::format_si;
use electron_dsp::signal::{generate, Component, Shape};
use electron_dsp::spectrum::{stft, window_info, Stft};
use electron_dsp::window::Window;

use super::chart::{Chart, Series};
use super::fftview::{Win, WINDOWS};
use super::spectrogram::Spectrogram;
use super::{hz, num_short};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::thin;
use crate::{icons, theme, widgets, Message};

/// Un segnale di prova per lo spettrogramma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Chirp,
    Fsk,
    ClickAndTone,
    Siren,
    Chord,
}

impl Scene {
    pub const ALL: [Scene; 5] = [
        Scene::Chirp,
        Scene::Fsk,
        Scene::ClickAndTone,
        Scene::Siren,
        Scene::Chord,
    ];

    /// Le componenti, la durata e la frequenza di campionamento.
    fn build(&self) -> (Vec<Component>, f64, f64) {
        let c = |shape, freq, amp| Component {
            shape,
            freq,
            amp,
            phase: 0.0,
        };
        match self {
            Scene::Chirp => (vec![c(Shape::Chirp { to: 450.0 }, 20.0, 1.0)], 4.0, 1000.0),
            Scene::Fsk => (
                vec![
                    c(
                        Shape::Burst {
                            start: 0.0,
                            stop: 0.25,
                        },
                        120.0,
                        1.0,
                    ),
                    c(
                        Shape::Burst {
                            start: 0.25,
                            stop: 0.5,
                        },
                        300.0,
                        1.0,
                    ),
                    c(
                        Shape::Burst {
                            start: 0.5,
                            stop: 0.75,
                        },
                        120.0,
                        1.0,
                    ),
                    c(
                        Shape::Burst {
                            start: 0.75,
                            stop: 1.0,
                        },
                        300.0,
                        1.0,
                    ),
                ],
                2.0,
                1000.0,
            ),
            Scene::ClickAndTone => (
                vec![
                    c(Shape::Sine, 200.0, 0.3),
                    c(Shape::Sine, 215.0, 0.3),
                    c(Shape::Click { at: 0.5 }, 0.0, 20.0),
                ],
                2.0,
                1000.0,
            ),
            Scene::Siren => (
                vec![
                    c(Shape::Chirp { to: 400.0 }, 100.0, 1.0),
                    c(Shape::Chirp { to: 100.0 }, 400.0, 0.5),
                ],
                3.0,
                1000.0,
            ),
            Scene::Chord => (
                vec![
                    c(
                        Shape::Burst {
                            start: 0.0,
                            stop: 0.6,
                        },
                        220.0,
                        1.0,
                    ),
                    c(
                        Shape::Burst {
                            start: 0.2,
                            stop: 0.8,
                        },
                        277.2,
                        0.7,
                    ),
                    c(
                        Shape::Burst {
                            start: 0.4,
                            stop: 1.0,
                        },
                        329.6,
                        0.5,
                    ),
                    c(
                        Shape::Burst {
                            start: 0.0,
                            stop: 1.0,
                        },
                        1100.0,
                        0.05,
                    ),
                ],
                2.5,
                4000.0,
            ),
        }
    }
}

impl std::fmt::Display for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Scene::Chirp => "Chirp da 20 a 450 Hz",
            Scene::Fsk => "FSK: due toni alternati",
            Scene::ClickAndTone => "Due toni vicini e un clic",
            Scene::Siren => "Due chirp che si incrociano",
            Scene::Chord => "Un accordo che si costruisce (La, Do♯, Mi)",
        })
    }
}

/// La lunghezza della finestra nel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Len(pub usize);

impl std::fmt::Display for Len {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} campioni", self.0)
    }
}

pub const LENS: [Len; 7] = [
    Len(32),
    Len(64),
    Len(128),
    Len(256),
    Len(512),
    Len(1024),
    Len(2048),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlap(pub usize);

impl std::fmt::Display for Overlap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} %", self.0)
    }
}

pub const OVERLAPS: [Overlap; 4] = [Overlap(0), Overlap(50), Overlap(75), Overlap(90)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range(pub usize);

impl std::fmt::Display for Range {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} dB", self.0)
    }
}

pub const RANGES: [Range; 4] = [Range(40), Range(60), Range(80), Range(100)];

#[derive(Debug, Clone)]
pub enum Msg {
    Scene(Scene),
    Window(Win),
    Len(Len),
    Overlap(Overlap),
    Range(Range),
    Noise(String),
}

pub struct StftState {
    scene: Scene,
    window: Window,
    len: usize,
    overlap: usize,
    range: usize,
    noise: String,
}

impl Default for StftState {
    fn default() -> Self {
        StftState {
            scene: Scene::Chirp,
            window: Window::Hann,
            len: 128,
            overlap: 75,
            range: 60,
            noise: "0,01".into(),
        }
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Stft(msg))
}

pub fn example(n: usize) -> Msg {
    Msg::Scene(Scene::ALL[n % Scene::ALL.len()])
}

fn noise(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return Some(0.0);
    }
    electron_core::units::parse_si(t).filter(|v| *v >= 0.0 && v.is_finite())
}

struct Analysis {
    x: Vec<f64>,
    fs: f64,
    dur: f64,
    stft: Stft,
    hop: usize,
}

impl StftState {
    fn analysis(&self) -> Option<Analysis> {
        let (comps, dur, fs) = self.scene.build();
        let n = (dur * fs) as usize;
        let x = generate(&comps, 0.0, noise(&self.noise)?, fs, n);
        let hop = ((self.len * (100 - self.overlap)) / 100).max(1);
        let s = stft(&x, self.window, self.len, hop, self.len.max(256));
        Some(Analysis {
            x,
            fs,
            dur,
            stft: s,
            hop,
        })
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Scene(s) => {
                self.scene = s;
                // Per il clic serve una finestra corta, per gli altri una media.
                if s == Scene::ClickAndTone {
                    self.len = 64;
                }
            }
            Msg::Window(w) => self.window = w.0,
            Msg::Len(l) => self.len = l.0,
            Msg::Overlap(o) => self.overlap = o.0,
            Msg::Range(r) => self.range = r.0,
            Msg::Noise(s) => self.noise = s,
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
        col = col.push(widgets::section("Segnale"));
        col = col.push(
            pick_list(Scene::ALL, Some(self.scene), |s| m(Msg::Scene(s)))
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(field_row(
            "Rumore (valore efficace)",
            &self.noise,
            noise(&self.noise).is_some(),
            "V",
            |s| m(Msg::Noise(s)),
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("STFT"));
        col = col.push(pick_row(
            "Finestra",
            pick_list(WINDOWS.map(Win), Some(Win(self.window)), |w| {
                m(Msg::Window(w))
            })
            .width(170)
            .padding([4, 8])
            .text_size(theme::TEXT_SM)
            .into(),
        ));
        col = col.push(pick_row(
            "Lunghezza",
            pick_list(LENS, Some(Len(self.len)), |l| m(Msg::Len(l)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));
        col = col.push(pick_row(
            "Sovrapposizione",
            pick_list(OVERLAPS, Some(Overlap(self.overlap)), |o| {
                m(Msg::Overlap(o))
            })
            .width(170)
            .padding([4, 8])
            .text_size(theme::TEXT_SM)
            .into(),
        ));
        col = col.push(pick_row(
            "Gamma dei colori",
            pick_list(RANGES, Some(Range(self.range)), |r| m(Msg::Range(r)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));
        col = col.push(
            text("Finestra lunga: righe sottili ma sfocate nel tempo. Finestra corta: il clic è netto ma le righe si allargano. Non si possono avere entrambe.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Spettrogramma")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Analisi spettrale",
                icons::Tone::Normal,
                Some(Message::ShowSheet("analisi-spettrale")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let Some(a) = self.analysis() else {
            return column![
                container(toolbar).padding([8, 12]),
                container(
                    text("Correggi il rumore.")
                        .size(theme::TEXT_MD)
                        .style(theme::text_secondary)
                )
                .center(Length::Fill)
            ]
            .into();
        };
        let n = a.x.len();
        let step = (n / 2500).max(1);
        let mut tc = Chart::new((0.0, a.dur), (-1.0, 1.0));
        tc.series.push(Series::line(
            "",
            theme::CHANNELS[1],
            (0..n)
                .step_by(step)
                .map(|i| (i as f64 / a.fs, a.x[i]))
                .collect(),
        ));
        tc = tc.fit_y();
        tc.x_fmt = |v| format!("{} s", num_short(v));
        tc.header = "Il segnale nel tempo".into();
        let sg = Spectrogram {
            stft: a.stft,
            fs: a.fs,
            duration: a.dur,
            range_db: self.range as f64,
            header: format!(
                "Spettrogramma · finestra {} di {} campioni ({}), passo {}",
                Win(self.window),
                self.len,
                format_si(self.len as f64 / a.fs, "s"),
                a.hop
            ),
        };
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
                .height(Length::FillPortion(1)),
            container(canvas(sg).width(Length::Fill).height(Length::Fill))
                .padding(pad)
                .height(Length::FillPortion(3)),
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
        let Some(a) = self.analysis() else {
            return thin(iced::widget::scrollable(col)).into();
        };
        let wi = window_info(self.window, self.len);
        let dt = self.len as f64 / a.fs;
        let df = wi.width_3db * a.fs / self.len as f64;
        let mut k = column![title("Tempo e frequenza".into())].spacing(5);
        k = k.push(kv("Durata di un tratto", format_si(dt, "s")));
        k = k.push(kv(
            "Passo tra i tratti",
            format_si(a.hop as f64 / a.fs, "s"),
        ));
        k = k.push(kv("Tratti calcolati", format!("{}", a.stft.frames.len())));
        k = k.push(kv("Risoluzione in frequenza", hz(df)));
        k = k.push(kv("Prodotto Δt · Δf", num(dt * df, 2)));
        k = k.push(
            text("Il prodotto non scende sotto un valore minimo che dipende solo dalla finestra: è il principio di indeterminazione della analisi tempo-frequenza.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        let mut k = column![title("Cosa guardare".into())].spacing(5);
        k = k.push(
            text(match self.scene {
                Scene::Chirp => "La frequenza sale in linea retta. Con tratti lunghi la retta si sfuma a gradini; con tratti corti diventa spessa.",
                Scene::Fsk => "Due toni che si alternano, come nei modem. Ai cambi di tono il tratto vede entrambi e si colora su due righe.",
                Scene::ClickAndTone => "Due toni a 15 Hz di distanza e un clic a metà. Con 64 campioni il clic è una riga verticale netta, ma i toni si fondono; prova 1024.",
                Scene::Siren => "Due chirp in versi opposti. Dove si incrociano lo spettro da solo non basta: serve il tempo.",
                Scene::Chord => "Le note entrano una dopo l'altra; la riga a 1,1 kHz è 26 dB sotto: alza la gamma dei colori per vederla.",
            })
            .size(theme::TEXT_SM)
            .style(theme::text_secondary),
        );
        col = col.push(card(k));
        thin(iced::widget::scrollable(col)).into()
    }
}
