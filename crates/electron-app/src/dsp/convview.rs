//! Convoluzione e correlazione: la risposta all'impulso che scorre sul segnale, passo
//! per passo, e la correlazione che ritrova un segnale noto nascosto nel rumore.

use iced::widget::{
    button, canvas, column, container, pick_list, row, slider, space, text, Column,
};
use iced::{Alignment, Color, Element, Length};

use electron_dsp::conv::{convolve, xcorr, BARKER13};
use electron_dsp::signal::Noise;

use super::chart::{Chart, Marker, Series};
use super::num_short;
use crate::power::{card, kv, num, title};
use crate::rf::{segmented, thin};
use crate::{icons, theme, widgets, Message};

const PRODUCT_COLOR: Color = Color::from_rgb(0.42, 0.88, 0.55);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Convolution,
    Correlation,
}

/// Il segnale d'ingresso della convoluzione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Pulse,
    Impulses,
    Step,
    Ramp,
    NoisySquare,
}

impl Input {
    const ALL: [Input; 5] = [
        Input::Pulse,
        Input::Impulses,
        Input::Step,
        Input::Ramp,
        Input::NoisySquare,
    ];

    fn samples(&self) -> Vec<f64> {
        match self {
            Input::Pulse => (0..24)
                .map(|k| if (4..14).contains(&k) { 1.0 } else { 0.0 })
                .collect(),
            Input::Impulses => {
                let mut x = vec![0.0; 24];
                x[2] = 1.0;
                x[9] = 0.6;
                x[16] = -0.8;
                x
            }
            Input::Step => (0..24).map(|k| if k >= 3 { 1.0 } else { 0.0 }).collect(),
            Input::Ramp => (0..20).map(|k| k as f64 / 19.0).collect(),
            Input::NoisySquare => {
                let mut nz = Noise::new(5);
                (0..40)
                    .map(|k| if (k / 10) % 2 == 0 { 1.0 } else { -1.0 } + 0.35 * nz.gauss())
                    .collect()
            }
        }
    }
}

impl std::fmt::Display for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Input::Pulse => "Impulso rettangolare",
            Input::Impulses => "Tre impulsi",
            Input::Step => "Gradino",
            Input::Ramp => "Rampa",
            Input::NoisySquare => "Onda quadra con rumore",
        })
    }
}

/// La risposta all'impulso del sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    MovingAverage,
    Rc,
    Derivative,
    Echo,
    Triangle,
}

impl System {
    const ALL: [System; 5] = [
        System::MovingAverage,
        System::Rc,
        System::Derivative,
        System::Echo,
        System::Triangle,
    ];

    fn samples(&self) -> Vec<f64> {
        match self {
            System::MovingAverage => vec![0.2; 5],
            System::Rc => (0..10).map(|k| 0.3 * 0.7f64.powi(k)).collect(),
            System::Derivative => vec![1.0, -1.0],
            System::Echo => {
                let mut h = vec![0.0; 7];
                h[0] = 1.0;
                h[6] = 0.6;
                h
            }
            System::Triangle => vec![0.0625, 0.125, 0.1875, 0.25, 0.1875, 0.125, 0.0625],
        }
    }
}

impl std::fmt::Display for System {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            System::MovingAverage => "Media mobile di 5",
            System::Rc => "Passa-basso RC (esponenziale)",
            System::Derivative => "Differenza (derivata)",
            System::Echo => "Eco dopo 6 campioni",
            System::Triangle => "Triangolo (media pesata)",
        })
    }
}

/// Le scene della correlazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Radar,
    Echo,
    Period,
}

impl Scene {
    const ALL: [Scene; 3] = [Scene::Radar, Scene::Echo, Scene::Period];

    /// Il segnale ricevuto e il modello da cercare.
    fn build(&self, noise: f64) -> (Vec<f64>, Vec<f64>) {
        let mut nz = Noise::new(21);
        match self {
            Scene::Radar => {
                // Ogni elemento del codice dura 3 campioni; l'eco torna dopo 140.
                let tpl: Vec<f64> = BARKER13.iter().flat_map(|b| [*b; 3]).collect();
                let mut x: Vec<f64> = (0..400).map(|_| noise * nz.gauss()).collect();
                for (k, v) in tpl.iter().enumerate() {
                    x[140 + k] += 0.5 * v;
                }
                (x, tpl)
            }
            Scene::Echo => {
                let src: Vec<f64> = (0..300).map(|_| nz.gauss()).collect();
                let mut x = src.clone();
                for k in 60..300 {
                    x[k] += 0.5 * src[k - 60];
                }
                for v in x.iter_mut() {
                    *v += noise * nz.gauss();
                }
                (x.clone(), x)
            }
            Scene::Period => {
                let x: Vec<f64> = (0..300)
                    .map(|k| {
                        (2.0 * std::f64::consts::PI * k as f64 / 25.0).sin() + noise * nz.gauss()
                    })
                    .collect();
                (x.clone(), x)
            }
        }
    }

    fn default_noise(&self) -> f64 {
        match self {
            Scene::Radar => 0.5,
            Scene::Echo => 0.3,
            Scene::Period => 2.0,
        }
    }
}

impl std::fmt::Display for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Scene::Radar => "Radar: codice di Barker nel rumore",
            Scene::Echo => "Un'eco nascosta (autocorrelazione)",
            Scene::Period => "Un periodo nel rumore (autocorrelazione)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseLevel(pub f64);

impl std::fmt::Display for NoiseLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", num_short(self.0))
    }
}

const NOISES: [NoiseLevel; 8] = [
    NoiseLevel(0.0),
    NoiseLevel(0.3),
    NoiseLevel(0.5),
    NoiseLevel(0.8),
    NoiseLevel(1.5),
    NoiseLevel(2.0),
    NoiseLevel(3.0),
    NoiseLevel(5.0),
];

#[derive(Debug, Clone)]
pub enum Msg {
    Mode(Mode),
    Input(Input),
    System(System),
    Shift(f64),
    Scene(Scene),
    Noise(NoiseLevel),
}

pub struct ConvState {
    mode: Mode,
    input: Input,
    system: System,
    shift: usize,
    scene: Scene,
    noise: f64,
}

impl Default for ConvState {
    fn default() -> Self {
        ConvState {
            mode: Mode::Convolution,
            input: Input::Pulse,
            system: System::Rc,
            shift: 12,
            scene: Scene::Radar,
            noise: Scene::Radar.default_noise(),
        }
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Conv(msg))
}

/// Gli esempi: prima le convoluzioni, poi le correlazioni.
pub fn example(n: usize) -> Msg {
    match n % 8 {
        0 => Msg::Input(Input::Pulse),
        1 => Msg::System(System::Echo),
        2 => Msg::System(System::Derivative),
        3 => Msg::Input(Input::NoisySquare),
        4 => Msg::Mode(Mode::Correlation),
        5 => Msg::Scene(Scene::Radar),
        6 => Msg::Scene(Scene::Echo),
        _ => Msg::Scene(Scene::Period),
    }
}

impl ConvState {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Mode(md) => self.mode = md,
            Msg::Input(i) => {
                self.mode = Mode::Convolution;
                self.input = i;
                self.shift = self.shift.min(self.y_len() - 1);
            }
            Msg::System(s) => {
                self.mode = Mode::Convolution;
                self.system = s;
                self.shift = self.shift.min(self.y_len() - 1);
            }
            Msg::Shift(v) => self.shift = v.max(0.0) as usize,
            Msg::Scene(s) => {
                self.mode = Mode::Correlation;
                self.scene = s;
                self.noise = s.default_noise();
            }
            Msg::Noise(n) => self.noise = n.0,
        }
    }

    fn y_len(&self) -> usize {
        self.input.samples().len() + self.system.samples().len() - 1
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
        let tab = |label: &'static str, md: Mode| -> Element<'static, Message> {
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .padding([5, 8])
                .style(theme::tab(self.mode == md))
                .on_press(m(Msg::Mode(md)))
                .into()
        };
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(segmented(vec![
            tab("Convoluzione", Mode::Convolution),
            tab("Correlazione", Mode::Correlation),
        ]));
        match self.mode {
            Mode::Convolution => {
                col = col.push(widgets::section("Ingresso"));
                col = col.push(
                    pick_list(Input::ALL, Some(self.input), |i| m(Msg::Input(i)))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .text_size(theme::TEXT_SM),
                );
                col = col.push(widgets::section("Risposta all'impulso"));
                col = col.push(
                    pick_list(System::ALL, Some(self.system), |s| m(Msg::System(s)))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .text_size(theme::TEXT_SM),
                );
                col = col.push(space::vertical().height(6));
                col = col.push(widgets::section("Istante"));
                let last = (self.y_len() - 1) as f64;
                col = col.push(
                    row![
                        slider(0.0..=last, self.shift as f64, |v| m(Msg::Shift(v))).step(1.0),
                        text(format!("n = {}", self.shift))
                            .size(theme::TEXT_SM)
                            .font(theme::MONO)
                            .width(64),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                );
                col = col.push(
                    text("y[n] = Σ x[k]·h[n−k]: si ribalta h, la si sposta di n, si moltiplica campione per campione e si somma. Muovi n e guarda l'uscita crescere un punto alla volta.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
            }
            Mode::Correlation => {
                col = col.push(widgets::section("Scena"));
                col = col.push(
                    pick_list(Scene::ALL, Some(self.scene), |s| m(Msg::Scene(s)))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .text_size(theme::TEXT_SM),
                );
                col = col.push(pick_row(
                    "Rumore (valore efficace)",
                    pick_list(NOISES, Some(NoiseLevel(self.noise)), |n| m(Msg::Noise(n)))
                        .width(110)
                        .padding([4, 8])
                        .text_size(theme::TEXT_SM)
                        .into(),
                ));
                col = col.push(
                    text("La correlazione fa scorrere un segnale sull'altro senza ribaltarlo: dove si somigliano la somma dei prodotti cresce. Il picco dice il ritardo.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
            }
        }
        col.into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text(match self.mode {
                Mode::Convolution => "Convoluzione",
                Mode::Correlation => "Correlazione",
            })
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Convoluzione",
                icons::Tone::Normal,
                Some(Message::ShowSheet("convoluzione")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let pad = iced::Padding {
            top: 0.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        };
        let charts = match self.mode {
            Mode::Convolution => self.conv_charts(),
            Mode::Correlation => self.corr_charts(),
        };
        let mut col = column![container(self.toolbar()).padding([8, 12])];
        for c in charts {
            col = col.push(
                container(canvas(c).width(Length::Fill).height(Length::Fill))
                    .padding(pad)
                    .height(Length::FillPortion(1)),
            );
        }
        col.into()
    }

    fn conv_charts(&self) -> Vec<Chart> {
        let x = self.input.samples();
        let h = self.system.samples();
        let y = convolve(&x, &h);
        let n = self.shift.min(y.len() - 1) as i64;
        let lo = -(h.len() as f64) - 1.0;
        let hi = y.len() as f64 + 1.0;
        let flipped: Vec<(f64, f64)> = h
            .iter()
            .enumerate()
            .map(|(j, v)| ((n - j as i64) as f64, *v))
            .collect();
        let mut a = Chart::new((lo, hi), (-1.0, 1.0));
        a.series.push(Series::stem(
            "x[k]",
            theme::CHANNELS[1],
            x.iter().enumerate().map(|(k, v)| (k as f64, *v)).collect(),
        ));
        a.series
            .push(Series::stem("h[n−k]", theme::CHANNELS[0], flipped));
        a = a.fit_y();
        a.x_fmt = |v| format!("{}", v.round());
        a.header = format!("L'ingresso e la risposta ribaltata e spostata di n = {n}");

        let prod: Vec<(f64, f64)> = h
            .iter()
            .enumerate()
            .filter_map(|(j, hv)| {
                let k = n - j as i64;
                (k >= 0 && (k as usize) < x.len()).then(|| (k as f64, x[k as usize] * hv))
            })
            .collect();
        let sum: f64 = prod.iter().map(|p| p.1).sum();
        let mut b = Chart::new((lo, hi), (-1.0, 1.0));
        b.series
            .push(Series::stem("x[k]·h[n−k]", PRODUCT_COLOR, prod));
        b = b.fit_y();
        b.x_fmt = |v| format!("{}", v.round());
        b.header = format!(
            "Il prodotto campione per campione · somma = {}",
            num(sum, 3)
        );

        let mut c = Chart::new((lo, hi), (-1.0, 1.0));
        c.series.push(Series::stem(
            "y già calcolata",
            theme::CHANNELS[0],
            y.iter()
                .enumerate()
                .take(n as usize + 1)
                .map(|(k, v)| (k as f64, *v))
                .collect(),
        ));
        c.series.push(Series::stem(
            "ancora da calcolare",
            Color {
                a: 0.25,
                ..theme::CHANNELS[0]
            },
            y.iter()
                .enumerate()
                .skip(n as usize + 1)
                .map(|(k, v)| (k as f64, *v))
                .collect(),
        ));
        c.markers.push(Marker {
            x: n as f64,
            label: format!("n = {n}"),
            color: Color::from_rgba(0.85, 0.9, 1.0, 0.5),
        });
        c = c.fit_y();
        c.x_fmt = |v| format!("{}", v.round());
        c.header = format!("L'uscita y[n] = x * h, lunga {} campioni", y.len());
        vec![a, b, c]
    }

    fn corr_charts(&self) -> Vec<Chart> {
        let (x, tpl) = self.scene.build(self.noise);
        let r = xcorr(&x, &tpl);
        let auto = self.scene != Scene::Radar;
        let mut a = Chart::new((0.0, x.len() as f64), (-1.0, 1.0));
        a.series.push(Series::line(
            "ricevuto",
            theme::CHANNELS[1],
            x.iter().enumerate().map(|(k, v)| (k as f64, *v)).collect(),
        ));
        a = a.fit_y();
        a.x_fmt = |v| format!("{}", v.round());
        a.header = "Il segnale ricevuto".into();

        let mut b = Chart::new((0.0, tpl.len().max(2) as f64), (-1.0, 1.0));
        b.series.push(Series::stem(
            "modello",
            theme::CHANNELS[0],
            tpl.iter()
                .enumerate()
                .map(|(k, v)| (k as f64, *v))
                .collect(),
        ));
        b = b.fit_y();
        b.x_fmt = |v| format!("{}", v.round());
        b.header = if auto {
            "Il modello è il segnale stesso: autocorrelazione".into()
        } else {
            "Il modello: codice di Barker a 13 elementi, 3 campioni ciascuno".into()
        };

        // Per l'autocorrelazione solo i ritardi positivi, escluso lo zero ovvio.
        let pts: Vec<(f64, f64)> = r
            .lags
            .iter()
            .zip(&r.values)
            .filter(|(l, _)| !auto || **l >= 0)
            .map(|(l, v)| (*l as f64, *v))
            .collect();
        let (lo, hi) = if auto {
            (0.0, x.len() as f64 / 2.0)
        } else {
            (0.0, x.len() as f64)
        };
        let mut c = Chart::new((lo, hi), (-1.0, 1.0));
        c.series
            .push(Series::line("correlazione", PRODUCT_COLOR, pts));
        if let Some((lag, _)) = self.found(&r.lags, &r.values) {
            c.markers.push(Marker {
                x: lag as f64,
                label: format!("ritardo {lag}"),
                color: Color::from_rgba(0.98, 0.8, 0.08, 0.6),
            });
        }
        c = c.fit_y();
        c.x_fmt = |v| format!("{}", v.round());
        c.header = "La correlazione al variare del ritardo (in campioni)".into();
        vec![a, b, c]
    }

    /// Il picco cercato: il massimo per il radar; per l'autocorrelazione il primo
    /// massimo dopo che la curva è scesa dal picco a ritardo zero.
    fn found(&self, lags: &[i64], values: &[f64]) -> Option<(i64, f64)> {
        if self.scene == Scene::Radar {
            return lags
                .iter()
                .zip(values)
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(l, v)| (*l, *v));
        }
        let start = lags.iter().position(|l| *l == 0)?;
        let mut i = start;
        while i + 1 < values.len() && values[i + 1] < values[i] {
            i += 1;
        }
        let half = start + (values.len() - start) / 2;
        (i..half)
            .max_by(|a, b| values[*a].total_cmp(&values[*b]))
            .map(|k| (lags[k], values[k]))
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
        match self.mode {
            Mode::Convolution => {
                let x = self.input.samples();
                let h = self.system.samples();
                let y = convolve(&x, &h);
                let n = self.shift.min(y.len() - 1);
                let mut k = column![title("Convoluzione".into())].spacing(5);
                k = k.push(kv("Lunghezza di x", format!("{}", x.len())));
                k = k.push(kv("Lunghezza di h", format!("{}", h.len())));
                k = k.push(kv("Lunghezza di y = Lx + Lh − 1", format!("{}", y.len())));
                k = k.push(kv(&format!("y[{n}]"), num(y[n], 4)));
                k = k.push(kv(
                    "Moltiplicazioni in tutto",
                    format!("{}", x.len() * h.len()),
                ));
                k = k.push(kv(
                    "Somma di h (guadagno in continua)",
                    num(h.iter().sum(), 3),
                ));
                k = k.push(
                    text("Per sequenze lunghe conviene la FFT: la convoluzione nel tempo è un prodotto in frequenza, e N·M moltiplicazioni diventano circa N·log N.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
                col = col.push(card(k));
                let mut k = column![title("Cosa guardare".into())].spacing(5);
                k = k.push(
                    text(match self.system {
                        System::MovingAverage => "Ogni uscita è la media degli ultimi 5 ingressi: i fronti diventano rampe e il rumore si attenua.",
                        System::Rc => "La risposta di un circuito RC campionato: i fronti si arrotondano con la stessa costante di tempo dell'esponenziale.",
                        System::Derivative => "y[n] = x[n] − x[n−1]: è zero dove l'ingresso è costante e dà un colpo a ogni fronte. Un rivelatore di bordi.",
                        System::Echo => "La risposta all'impulso ha due colpi: l'uscita è l'ingresso più una sua copia ritardata e attenuata.",
                        System::Triangle => "Un triangolo è la convoluzione di due rettangoli: applicarlo è come fare due medie mobili di fila.",
                    })
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
                );
                col = col.push(card(k));
            }
            Mode::Correlation => {
                let (x, tpl) = self.scene.build(self.noise);
                let r = xcorr(&x, &tpl);
                let mut k = column![title("Correlazione".into())].spacing(5);
                if let Some((lag, v)) = self.found(&r.lags, &r.values) {
                    k = k.push(kv("Ritardo trovato", format!("{lag} campioni")));
                    k = k.push(kv("Valore del picco", num(v, 3)));
                }
                k = k.push(kv(
                    match self.scene {
                        Scene::Radar => "Ritardo vero",
                        Scene::Echo => "Ritardo dell'eco",
                        Scene::Period => "Periodo vero",
                    },
                    match self.scene {
                        Scene::Radar => "140 campioni".into(),
                        Scene::Echo => "60 campioni".into(),
                        Scene::Period => "25 campioni".to_string(),
                    },
                ));
                if self.scene == Scene::Radar {
                    let ps = 0.25;
                    let snr = 10.0 * (ps / (self.noise * self.noise).max(1e-12)).log10();
                    k = k.push(kv(
                        "SNR del singolo campione",
                        format!("{} dB", num(snr, 1)),
                    ));
                    k = k.push(kv(
                        "Guadagno della correlazione",
                        format!("{} dB", num(10.0 * (tpl.len() as f64).log10(), 1)),
                    ));
                }
                col = col.push(card(k));
                let mut k = column![title("Cosa guardare".into())].spacing(5);
                k = k.push(
                    text(match self.scene {
                        Scene::Radar => "L'eco è debole quanto il rumore e a occhio non si vede. La correlazione somma 39 campioni in fase: il picco emerge. È il filtro adattato di radar, sonar e GPS.",
                        Scene::Echo => "Il segnale è rumore, quindi l'autocorrelazione è un picco stretto a zero; l'eco ne aggiunge un secondo al suo ritardo, alto la metà circa.",
                        Scene::Period => "Il rumore è il doppio del segnale, ma l'autocorrelazione di una sinusoide è una sinusoide: i picchi cadono ogni periodo.",
                    })
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
                );
                col = col.push(card(k));
            }
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_scene_trovano_il_ritardo() {
        let mut st = ConvState::default();
        for (s, want) in [(Scene::Radar, 140), (Scene::Echo, 60), (Scene::Period, 25)] {
            st.update(Msg::Scene(s));
            let (x, tpl) = s.build(st.noise);
            let r = xcorr(&x, &tpl);
            let (lag, _) = st.found(&r.lags, &r.values).expect("picco");
            assert!((lag - want).abs() <= 1, "{s}: {lag}");
        }
    }
}
