//! Le wavelet: lo scalogramma della trasformata continua, i livelli della trasformata
//! discreta e la pulizia dal rumore con le soglie.

use iced::widget::{canvas, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_core::units::format_si;
use electron_dsp::signal::{generate, rms, Component, Noise, Shape, TestFn};
use electron_dsp::wavelet::{
    cwt, denoise, dwt, log_freqs, max_levels, Denoised, Dwt, Family, Mother, Threshold,
};

use super::chart::{Chart, Series};
use super::levels::{LevelRow, Levels};
use super::spectrogram::Spectrogram;
use super::{hz, num_short};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::thin;
use crate::{icons, theme, widgets, Message};

/// Un segnale di prova.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Doppler,
    Blocks,
    Bumps,
    HeaviSine,
    TonesAndClick,
    Chirp,
}

impl Scene {
    pub const ALL: [Scene; 6] = [
        Scene::Doppler,
        Scene::Blocks,
        Scene::Bumps,
        Scene::HeaviSine,
        Scene::TonesAndClick,
        Scene::Chirp,
    ];

    /// Il segnale pulito e la frequenza di campionamento.
    fn clean(&self) -> (Vec<f64>, f64) {
        let fs = 1000.0;
        let c = |shape, freq, amp| Component {
            shape,
            freq,
            amp,
            phase: 0.0,
        };
        match self {
            Scene::Doppler => (TestFn::Doppler.samples(1024), fs),
            Scene::Blocks => (TestFn::Blocks.samples(1024), fs),
            Scene::Bumps => (TestFn::Bumps.samples(1024), fs),
            Scene::HeaviSine => (TestFn::HeaviSine.samples(1024), fs),
            Scene::TonesAndClick => (
                generate(
                    &[
                        c(
                            Shape::Burst {
                                start: 0.0,
                                stop: 0.5,
                            },
                            30.0,
                            1.0,
                        ),
                        c(
                            Shape::Burst {
                                start: 0.5,
                                stop: 1.0,
                            },
                            200.0,
                            1.0,
                        ),
                        c(Shape::Click { at: 0.25 }, 0.0, 4.0),
                        c(Shape::Click { at: 0.75 }, 0.0, 4.0),
                    ],
                    0.0,
                    0.0,
                    fs,
                    2048,
                ),
                fs,
            ),
            Scene::Chirp => (
                generate(
                    &[c(Shape::Chirp { to: 400.0 }, 10.0, 1.0)],
                    0.0,
                    0.0,
                    fs,
                    2048,
                ),
                fs,
            ),
        }
    }

    /// Rumore, famiglia, livelli e soglia proposti.
    fn defaults(&self) -> (&'static str, Family, usize, Option<Threshold>) {
        match self {
            Scene::Doppler => ("0,2", Family::Sym4, 6, Some(Threshold::Hard)),
            Scene::Blocks => ("0,3", Family::Haar, 6, Some(Threshold::Hard)),
            Scene::Bumps => ("0,2", Family::Sym4, 6, Some(Threshold::Hard)),
            Scene::HeaviSine => ("0,3", Family::Db4, 6, Some(Threshold::Soft)),
            Scene::TonesAndClick => ("0,02", Family::Db4, 6, None),
            Scene::Chirp => ("0", Family::Db4, 5, None),
        }
    }
}

impl std::fmt::Display for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Scene::Doppler => "Doppler: oscillazione che rallenta",
            Scene::Blocks => "Gradini con rumore",
            Scene::Bumps => "Picchi stretti con rumore",
            Scene::HeaviSine => "Sinusoide con due salti",
            Scene::TonesAndClick => "Due toni e due clic",
            Scene::Chirp => "Chirp da 10 a 400 Hz",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotherChoice(pub Mother);

impl std::fmt::Display for MotherChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Mother::Morlet(w0) => write!(f, "Morlet, ω₀ = {}", num_short(w0)),
            Mother::MexicanHat => f.write_str("Cappello messicano"),
        }
    }
}

const MOTHERS: [MotherChoice; 3] = [
    MotherChoice(Mother::Morlet(6.0)),
    MotherChoice(Mother::Morlet(12.0)),
    MotherChoice(Mother::MexicanHat),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lv(pub usize);

impl std::fmt::Display for Lv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// La soglia nel menu, con "nessuna".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thr(pub Option<Threshold>);

impl std::fmt::Display for Thr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Nessuna"),
            Some(t) => write!(f, "{t}"),
        }
    }
}

const THRS: [Thr; 3] = [
    Thr(None),
    Thr(Some(Threshold::Hard)),
    Thr(Some(Threshold::Soft)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range(pub usize);

impl std::fmt::Display for Range {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} dB", self.0)
    }
}

const RANGES: [Range; 4] = [Range(20), Range(30), Range(40), Range(60)];

#[derive(Debug, Clone)]
pub enum Msg {
    Scene(Scene),
    Noise(String),
    Mother(MotherChoice),
    Range(Range),
    Family(Family),
    Levels(Lv),
    Threshold(Thr),
}

pub struct WaveletState {
    scene: Scene,
    noise: String,
    mother: Mother,
    range: usize,
    family: Family,
    levels: usize,
    threshold: Option<Threshold>,
}

impl Default for WaveletState {
    fn default() -> Self {
        let mut s = WaveletState {
            scene: Scene::Doppler,
            noise: String::new(),
            mother: Mother::Morlet(6.0),
            range: 40,
            family: Family::Db4,
            levels: 6,
            threshold: None,
        };
        s.update(Msg::Scene(Scene::Doppler));
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Wavelet(msg))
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
    clean: Vec<f64>,
    noisy: Vec<f64>,
    fs: f64,
    dur: f64,
    /// Lo scalogramma: frequenze in Hz e |W| per riga.
    freqs: Vec<f64>,
    mag: Vec<Vec<f64>>,
    dwt: Dwt,
    levels: usize,
    denoised: Option<Denoised>,
}

impl WaveletState {
    fn analysis(&self) -> Option<Analysis> {
        let (clean, fs) = self.scene.clean();
        let sigma = noise(&self.noise)?;
        let mut nz = Noise::new(99);
        let noisy: Vec<f64> = clean.iter().map(|v| v + sigma * nz.gauss()).collect();
        let n = noisy.len();
        let f_lo = 8.0 * fs / n as f64;
        let f_hi = 0.45 * fs;
        let freqs_n = log_freqs(f_lo / fs, f_hi / fs, 96);
        let c = cwt(&noisy, self.mother, &freqs_n);
        let levels = self.levels.min(max_levels(n, self.family)).max(1);
        let w = dwt(&noisy, self.family, levels);
        let denoised = self
            .threshold
            .map(|t| denoise(&noisy, self.family, levels, t, 1.0));
        Some(Analysis {
            dur: n as f64 / fs,
            clean,
            noisy,
            fs,
            freqs: c.freqs.iter().map(|f| f * fs).collect(),
            mag: c.mag,
            dwt: w,
            levels,
            denoised,
        })
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Scene(s) => {
                self.scene = s;
                let (nz, fam, lv, thr) = s.defaults();
                self.noise = nz.into();
                self.family = fam;
                self.levels = lv;
                self.threshold = thr;
            }
            Msg::Noise(s) => self.noise = s,
            Msg::Mother(mo) => self.mother = mo.0,
            Msg::Range(r) => self.range = r.0,
            Msg::Family(f) => self.family = f,
            Msg::Levels(l) => self.levels = l.0,
            Msg::Threshold(t) => self.threshold = t.0,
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
        col = col.push(widgets::section("Trasformata continua"));
        col = col.push(pick_row(
            "Wavelet madre",
            pick_list(MOTHERS, Some(MotherChoice(self.mother)), |w| {
                m(Msg::Mother(w))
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

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Trasformata discreta"));
        col = col.push(pick_row(
            "Famiglia",
            pick_list(Family::ALL, Some(self.family), |f| m(Msg::Family(f)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));
        let n = self.scene.clean().0.len();
        let max = max_levels(n, self.family).max(1);
        let lvs: Vec<Lv> = (1..=max).map(Lv).collect();
        col = col.push(pick_row(
            "Livelli",
            pick_list(lvs, Some(Lv(self.levels.min(max))), |l| m(Msg::Levels(l)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));
        col = col.push(pick_row(
            "Soglia sul rumore",
            pick_list(THRS, Some(Thr(self.threshold)), |t| m(Msg::Threshold(t)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));
        col = col.push(
            text("Ogni livello dimezza la banda: i dettagli D1 sono le frequenze più alte. La soglia azzera i coefficienti piccoli, che sono quasi tutti rumore, e tiene i pochi grandi che portano il segnale.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Wavelet")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Wavelet",
                icons::Tone::Normal,
                Some(Message::ShowSheet("wavelet")),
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
        let n = a.noisy.len();
        let t = |i: usize| i as f64 / a.fs;
        let mut tc = Chart::new((0.0, a.dur), (-1.0, 1.0));
        tc.series.push(Series::line(
            "con rumore",
            Color {
                a: 0.75,
                ..theme::CHANNELS[1]
            },
            (0..n).map(|i| (t(i), a.noisy[i])).collect(),
        ));
        if let Some(d) = &a.denoised {
            tc.series.push(Series::line(
                "ripulito",
                theme::CHANNELS[0],
                (0..n).map(|i| (t(i), d.signal[i])).collect(),
            ));
        }
        tc = tc.fit_y();
        tc.x_fmt = |v| format!("{} s", num_short(v));
        tc.header = "Il segnale nel tempo".into();

        // Lo scalogramma: una colonna per campione, in dB.
        let frames: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                a.mag
                    .iter()
                    .map(|r| 20.0 * r[i].max(1e-12).log10())
                    .collect()
            })
            .collect();
        let coi = a
            .freqs
            .iter()
            .map(|f| self.mother.half_width(f / a.fs) / a.fs)
            .collect();
        let sg = Spectrogram {
            frames,
            times: (0..n).map(t).collect(),
            f_range: (a.freqs[0], *a.freqs.last().unwrap_or(&a.freqs[0])),
            freqs: a.freqs.clone(),
            log_f: true,
            duration: a.dur,
            range_db: self.range as f64,
            coi: Some(coi),
            header: format!(
                "Scalogramma (CWT) · {} · velati i bordi fuori dal cono d'influenza",
                MotherChoice(self.mother)
            ),
        };

        let fs = a.fs;
        let thr = a.denoised.as_ref().map(|d| d.threshold);
        let mut rows: Vec<LevelRow> = a
            .dwt
            .details
            .iter()
            .enumerate()
            .map(|(j, d)| {
                let hi = fs / 2f64.powi(j as i32 + 1);
                LevelRow {
                    label: format!("D{}", j + 1),
                    band: format!("{}–{}", num_short(hi / 2.0), hz(hi)),
                    coeffs: d.clone(),
                    threshold: thr,
                }
            })
            .collect();
        rows.push(LevelRow {
            label: format!("A{}", a.levels),
            band: format!("0–{}", hz(fs / 2f64.powi(a.levels as i32 + 1))),
            coeffs: a.dwt.approx.clone(),
            threshold: None,
        });
        let lv = Levels {
            rows,
            duration: a.dur,
            header: format!(
                "Coefficienti della DWT · {} · {}",
                self.family,
                if thr.is_some() {
                    "in giallo quelli sopra soglia, che restano"
                } else {
                    "un livello per ottava"
                }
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
                .height(Length::FillPortion(2)),
            container(canvas(sg).width(Length::Fill).height(Length::Fill))
                .padding(pad)
                .height(Length::FillPortion(3)),
            container(canvas(lv).width(Length::Fill).height(Length::Fill))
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

        // La risoluzione della CWT a due frequenze.
        let q = self.mother.relative_bandwidth();
        let mut k = column![title("Trasformata continua".into())].spacing(5);
        k = k.push(kv(
            "Banda relativa Δf/f",
            format!("{} %", num(100.0 * q, 0)),
        ));
        for f in [20.0, 200.0] {
            let dt = 2.0 * self.mother.half_width(f / a.fs) / a.fs;
            k = k.push(kv(
                &format!("A {}", hz(f)),
                format!("Δt {} · Δf {}", format_si(dt, "s"), hz(q * f)),
            ));
        }
        k = k.push(
            text("La banda cresce con la frequenza: in alto la wavelet è corta e vede bene gli istanti, in basso è lunga e vede bene le frequenze. Lo spettrogramma invece usa la stessa finestra ovunque.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        // L'energia per livello.
        let total: f64 = a
            .dwt
            .details
            .iter()
            .flatten()
            .chain(a.dwt.approx.iter())
            .map(|v| v * v)
            .sum::<f64>()
            .max(1e-30);
        let mut k = column![title(format!("Energia per livello · {}", self.family))].spacing(5);
        for (j, d) in a.dwt.details.iter().enumerate() {
            let e: f64 = d.iter().map(|v| v * v).sum();
            let hi = a.fs / 2f64.powi(j as i32 + 1);
            k = k.push(kv(
                &format!("D{}  {}–{}", j + 1, num_short(hi / 2.0), hz(hi)),
                format!("{} %", num(100.0 * e / total, 1)),
            ));
        }
        let e: f64 = a.dwt.approx.iter().map(|v| v * v).sum();
        k = k.push(kv(
            &format!(
                "A{}  sotto {}",
                a.levels,
                hz(a.fs / 2f64.powi(a.levels as i32 + 1))
            ),
            format!("{} %", num(100.0 * e / total, 1)),
        ));
        k = k.push(
            text(format!(
                "{} ha {}: i tratti che somigliano a un polinomio di grado minore danno dettagli nulli.",
                self.family,
                match self.family.vanishing_moments() {
                    1 => "un momento nullo".to_string(),
                    k => format!("{k} momenti nulli"),
                }
            ))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(card(k));

        if let Some(d) = &a.denoised {
            let err = |y: &[f64]| {
                let diff: Vec<f64> = y.iter().zip(&a.clean).map(|(p, q)| p - q).collect();
                rms(&diff)
            };
            let before = err(&a.noisy);
            let after = err(&d.signal);
            let mut k = column![title("Pulizia dal rumore".into())].spacing(5);
            k = k.push(kv(
                "Rumore stimato σ",
                format!("{} (vero {})", num(d.sigma, 3), self.noise.trim()),
            ));
            k = k.push(kv("Soglia σ·√(2 ln N)", num(d.threshold, 3)));
            k = k.push(kv(
                "Coefficienti tenuti",
                format!(
                    "{} su {} ({} %)",
                    d.kept,
                    d.total,
                    num(100.0 * d.kept as f64 / d.total.max(1) as f64, 1)
                ),
            ));
            k = k.push(kv("Errore efficace prima", num(before, 3)));
            k = k.push(kv("Errore efficace dopo", num(after, 3)));
            if after > 0.0 && before > 0.0 {
                k = k.push(kv(
                    "Miglioramento",
                    format!("{} dB", num(20.0 * (before / after).log10(), 1)),
                ));
            }
            k = k.push(
                text("σ si stima dalla mediana dei dettagli D1, che contengono quasi solo rumore. La soglia netta tiene i gradini nitidi; quella morbida dà curve più lisce ma abbassa un po' i picchi.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
            col = col.push(card(k));
        }

        let mut k = column![title("Cosa guardare".into())].spacing(5);
        k = k.push(
            text(match self.scene {
                Scene::Doppler => "Nello scalogramma la frequenza scende nel tempo come un fischio che si allontana. In una FFT si vedrebbe solo una macchia larga.",
                Scene::Blocks => "Con Haar i gradini si descrivono con pochissimi coefficienti: la pulizia li restituisce dritti. Prova Daubechies 4 e guarda le piccole oscillazioni ai salti.",
                Scene::Bumps => "Ogni picco è un'alta frequenza in un istante preciso: lo scalogramma li mostra come colonne. Una FFT li sparpaglierebbe su tutto lo spettro.",
                Scene::HeaviSine => "I due salti accendono i dettagli fini proprio lì. Con la soglia morbida la sinusoide torna liscia.",
                Scene::TonesAndClick => "I clic sono linee verticali sottili in alto e larghe in basso: è la risoluzione che cambia con la scala. In scala logaritmica i due toni hanno lo stesso spessore: la banda relativa è costante.",
                Scene::Chirp => "In scala logaritmica il chirp lineare diventa una curva. L'energia passa da un livello della DWT al successivo, un'ottava alla volta.",
            })
            .size(theme::TEXT_SM)
            .style(theme::text_secondary),
        );
        col = col.push(card(k));
        thin(iced::widget::scrollable(col)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pulizia_aiuta_negli_esempi() {
        for s in [
            Scene::Doppler,
            Scene::Blocks,
            Scene::Bumps,
            Scene::HeaviSine,
        ] {
            let mut st = WaveletState::default();
            st.update(Msg::Scene(s));
            let a = st.analysis().expect("analisi");
            let d = a.denoised.expect("pulizia");
            let err = |y: &[f64]| {
                let diff: Vec<f64> = y.iter().zip(&a.clean).map(|(p, q)| p - q).collect();
                rms(&diff)
            };
            assert!(err(&d.signal) < 0.7 * err(&a.noisy), "{s}");
        }
    }
}
