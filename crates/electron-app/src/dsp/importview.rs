//! Il segnale dell'utente: un file WAV o CSV, oppure le tracce dell'oscilloscopio dopo
//! una simulazione. Forma d'onda, spettro medio, righe principali e spettrogramma, con
//! il filtro progettato nella scheda Filtri applicato sopra e il risultato da salvare.

use iced::widget::{button, canvas, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length, Task};

use electron_core::units::format_si;
use electron_dsp::fft::next_pow2;
use electron_dsp::io::{read_csv, read_wav, write_csv, write_wav, Recording};
use electron_dsp::signal::{rms, Noise};
use electron_dsp::spectrum::{noise_floor_db, peaks, spectrum, stft, Peak, Spectrum, Stft};
use electron_dsp::window::Window;
use electron_dsp::Filter;

use super::chart::{Chart, Series};
use super::fftview::{Win, WINDOWS};
use super::spectrogram::Spectrogram;
use super::{hz, num_short};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

/// Oltre questa lunghezza il segnale si taglia: l'analisi resta interattiva.
const MAX_SAMPLES: usize = 1 << 21;

const FILTERED_COLOR: Color = Color::from_rgb(0.42, 0.88, 0.55);

/// Gli esempi incorporati, ciascuno con l'esempio di filtro che gli si adatta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Ecg,
    Sensor,
    Voice,
}

impl Builtin {
    pub const ALL: [Builtin; 3] = [Builtin::Ecg, Builtin::Sensor, Builtin::Voice];

    fn recording(&self) -> Recording {
        let two_pi = 2.0 * std::f64::consts::PI;
        let mut nz = Noise::new(77);
        let g = |t: f64, c: f64, w: f64| (-0.5 * ((t - c) / w).powi(2)).exp();
        match self {
            Builtin::Ecg => {
                let fs = 500.0;
                let x = (0..4000)
                    .map(|i| {
                        let t = i as f64 / fs;
                        let ph = t % 0.83;
                        let beat = 0.15 * g(ph, 0.16, 0.025) - 0.1 * g(ph, 0.25, 0.008)
                            + 1.0 * g(ph, 0.27, 0.01)
                            - 0.25 * g(ph, 0.29, 0.01)
                            + 0.3 * g(ph, 0.45, 0.04);
                        beat + 0.25 * (two_pi * 50.0 * t).sin()
                            + 0.4 * (two_pi * 0.25 * t).sin()
                            + 0.02 * nz.gauss()
                    })
                    .collect();
                Recording {
                    fs,
                    channels: vec![("ECG (mV)".into(), x)],
                }
            }
            Builtin::Sensor => {
                let fs = 1000.0;
                let x = (0..4000)
                    .map(|i| {
                        let t = i as f64 / fs;
                        (two_pi * 2.0 * t).sin()
                            + if t >= 2.0 { 0.5 } else { 0.0 }
                            + 0.3 * (two_pi * 50.0 * t).sin()
                            + 0.1 * (two_pi * 150.0 * t).sin()
                            + 0.05 * nz.gauss()
                    })
                    .collect();
                Recording {
                    fs,
                    channels: vec![("sensore (V)".into(), x)],
                }
            }
            Builtin::Voice => {
                let fs = 8000.0;
                // Una vocale "a": armoniche di 120 Hz pesate dalle formanti.
                let formant = |f: f64| {
                    g(f, 700.0, 110.0) + 0.6 * g(f, 1220.0, 120.0) + 0.25 * g(f, 2600.0, 160.0)
                };
                let x = (0..16000)
                    .map(|i| {
                        let t = i as f64 / fs;
                        let f0 = 120.0 * (1.0 + 0.03 * (two_pi * 0.7 * t).sin());
                        let mut v = 0.0;
                        let mut k = 1.0;
                        while k * f0 < 3500.0 {
                            v += 0.25 * formant(k * f0) * (two_pi * k * f0 * t).sin();
                            k += 1.0;
                        }
                        v + 0.35 * (two_pi * 50.0 * t).sin()
                            + 0.25 * (two_pi * 30.0 * t).sin()
                            + 0.01 * nz.gauss()
                    })
                    .collect();
                Recording {
                    fs,
                    channels: vec![("voce".into(), x)],
                }
            }
        }
    }

    /// L'esempio della scheda Filtri che va bene per questo segnale.
    pub fn filter_example(&self) -> usize {
        match self {
            Builtin::Ecg => 3,
            Builtin::Sensor => 2,
            Builtin::Voice => 4,
        }
    }

    fn hint(&self) -> &'static str {
        match self {
            Builtin::Ecg => "Il battito è sporcato dai 50 Hz della rete e dal respiro che fa ondeggiare la linea di base. Un passa banda 0,7–40 Hz toglie entrambi.",
            Builtin::Sensor => "Un sensore lento con il ronzio di rete e la sua terza armonica. Il notch a 50 Hz toglie la riga principale; i 150 Hz restano.",
            Builtin::Voice => "Una vocale con un rombo a 30 e 50 Hz sotto. Nello spettrogramma si vedono le armoniche della voce e le formanti; un passa alto a 300 Hz toglie il rombo.",
        }
    }
}

impl std::fmt::Display for Builtin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Builtin::Ecg => "ECG con ronzio di rete (500 Hz)",
            Builtin::Sensor => "Sensore con ronzio a 50 Hz (1 kHz)",
            Builtin::Voice => "Voce con rombo (8 kHz)",
        })
    }
}

/// Il nome di un canale nel menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chan(pub usize, pub String);

impl std::fmt::Display for Chan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Len(pub usize);

impl std::fmt::Display for Len {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} campioni", self.0)
    }
}

const LENS: [Len; 6] = [Len(64), Len(128), Len(256), Len(512), Len(1024), Len(2048)];

#[derive(Debug, Clone)]
pub enum Msg {
    Builtin(Builtin),
    Open,
    /// Il file letto: nome e contenuto, o l'errore.
    Loaded(Result<(String, Recording), String>),
    Channel(Chan),
    Fs(String),
    Window(Win),
    Len(Len),
    Filter(bool),
    /// Carica nella scheda Filtri l'esempio adatto al segnale.
    SuggestFilter,
    SaveWav,
    SaveCsv,
    Saved(Option<String>),
}

/// I calcoli sul segnale, rifatti solo quando cambia qualcosa.
struct Cache {
    fs: f64,
    x: Vec<f64>,
    y: Option<Vec<f64>>,
    filter_note: Option<String>,
    spec_x: Spectrum,
    spec_y: Option<Spectrum>,
    lines: Vec<Peak>,
    floor_db: f64,
    stft: Stft,
    segments: usize,
}

pub struct ImportState {
    name: String,
    rec: Option<Recording>,
    builtin: Option<Builtin>,
    truncated: bool,
    channel: usize,
    fs: String,
    window: Window,
    len: usize,
    filter_on: bool,
    note: Option<String>,
    /// Il filtro dell'ultima volta: descrizione e frequenza di progetto.
    filter_key: Option<(String, f64)>,
    cache: Option<Cache>,
}

impl Default for ImportState {
    fn default() -> Self {
        let mut s = ImportState {
            name: String::new(),
            rec: None,
            builtin: None,
            truncated: false,
            channel: 0,
            fs: String::new(),
            window: Window::Hann,
            len: 256,
            filter_on: false,
            note: None,
            filter_key: None,
            cache: None,
        };
        s.load(Builtin::Ecg.to_string(), Builtin::Ecg.recording());
        s.builtin = Some(Builtin::Ecg);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Import(msg))
}

pub fn example(n: usize) -> Msg {
    Msg::Builtin(Builtin::ALL[n % Builtin::ALL.len()])
}

/// Un segnale dall'oscilloscopio: tempi della simulazione e tracce, riportati a passo
/// regolare.
pub fn from_scope(
    time: &[f64],
    traces: &[(String, Vec<f64>)],
) -> Result<(String, Recording), String> {
    if time.len() < 16 || traces.is_empty() {
        return Err(
            "Nessuna traccia: metti almeno una sonda nello schema e avvia il transitorio.".into(),
        );
    }
    let mut dts: Vec<f64> = time
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|d| *d > 0.0)
        .collect();
    dts.sort_by(|a, b| a.total_cmp(b));
    let dt = dts.get(dts.len() / 2).copied().ok_or("tempi non validi")?;
    let fs = 1.0 / dt;
    let channels = traces
        .iter()
        .map(|(n, v)| (n.clone(), electron_dsp::io::resample(time, v, fs)))
        .collect();
    Ok((
        "Simulazione (oscilloscopio)".into(),
        Recording { fs, channels },
    ))
}

impl ImportState {
    fn load(&mut self, name: String, mut rec: Recording) {
        self.truncated = false;
        for c in rec.channels.iter_mut() {
            if c.1.len() > MAX_SAMPLES {
                c.1.truncate(MAX_SAMPLES);
                self.truncated = true;
            }
        }
        self.fs = num_short(rec.fs);
        self.name = name;
        self.rec = Some(rec);
        self.channel = 0;
        self.builtin = None;
        self.cache = None;
        self.filter_key = None;
    }

    /// Ricalcola se serve. `filter` è il progetto della scheda Filtri.
    pub fn refresh(&mut self, filter: Option<(f64, String, Filter)>) {
        let key = filter.as_ref().map(|(fs, d, _)| (d.clone(), *fs));
        if self.cache.is_some() && key == self.filter_key {
            return;
        }
        self.filter_key = key;
        self.cache = self.compute(filter);
    }

    fn compute(&self, filter: Option<(f64, String, Filter)>) -> Option<Cache> {
        let rec = self.rec.as_ref()?;
        let fs = positive(&self.fs)?;
        let x = rec.channels.get(self.channel)?.1.clone();
        if x.len() < 16 {
            return None;
        }
        let (y, filter_note) = match (self.filter_on, filter) {
            (true, Some((ffs, desc, f))) => {
                let note = if (ffs - fs).abs() > 1e-6 * fs {
                    format!(
                        "{desc}. Progettato per fs = {}, il segnale è a {}: le frequenze scalano di {}.",
                        hz(ffs),
                        hz(fs),
                        num(fs / ffs, 3)
                    )
                } else {
                    desc
                };
                (Some(f.run(&x)), Some(note))
            }
            (true, None) => (
                None,
                Some("La scheda Filtri non ha un progetto valido.".into()),
            ),
            _ => (None, None),
        };
        // Spettro medio: tratti fino a 16384 campioni, al più 32, mediati in ampiezza.
        let seg = x.len().min(16384);
        let avg = |s: &[f64]| -> (Spectrum, usize) {
            let count = if s.len() > seg {
                (2 * s.len() / seg).clamp(2, 32)
            } else {
                1
            };
            let step = if count > 1 {
                (s.len() - seg) / (count - 1)
            } else {
                0
            };
            let nfft = next_pow2(seg);
            let mut acc: Option<Spectrum> = None;
            for k in 0..count {
                let sp = spectrum(&s[k * step..k * step + seg], self.window, nfft);
                acc = Some(match acc {
                    None => sp,
                    Some(mut a) => {
                        for (u, v) in a.amp.iter_mut().zip(&sp.amp) {
                            *u += v;
                        }
                        a
                    }
                });
            }
            let mut a = acc.expect("almeno un tratto");
            for u in a.amp.iter_mut() {
                *u /= count as f64;
            }
            (a, count)
        };
        let (spec_x, segments) = avg(&x);
        let spec_y = y.as_ref().map(|y| avg(y).0);
        let shown = spec_y.as_ref().unwrap_or(&spec_x);
        let floor_db = noise_floor_db(shown);
        // Righe distinte: si scartano quelle a ridosso di una più alta (vibrato, rumore).
        let bin = 1.0 / shown.nfft as f64;
        let mut lines: Vec<Peak> = Vec::new();
        for p in peaks(shown, 40, floor_db + 20.0) {
            let near = lines
                .iter()
                .any(|q| (q.freq - p.freq).abs() < (8.0 * bin).max(0.03 * q.freq));
            if !near && lines.len() < 6 {
                lines.push(p);
            }
        }
        let src = y.as_ref().unwrap_or(&x);
        let len = self.len.min(src.len() / 2).max(16);
        let hop = (len / 2).max(src.len() / 1500).max(1);
        let st = stft(src, self.window, len, hop, len.max(256));
        Some(Cache {
            fs,
            x,
            y,
            filter_note,
            spec_x,
            spec_y,
            lines,
            floor_db,
            stft: st,
            segments,
        })
    }

    /// Per DspState: carica nella scheda Filtri l'esempio adatto, se c'è.
    pub fn suggested_filter(&self) -> Option<usize> {
        self.builtin.map(|b| b.filter_example())
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Builtin(b) => {
                self.load(b.to_string(), b.recording());
                self.builtin = Some(b);
                // Per la voce serve una finestra lunga: le armoniche distano 120 Hz.
                self.len = if b == Builtin::Voice { 1024 } else { 256 };
                self.note = None;
            }
            Msg::Open => {
                return Task::perform(
                    async {
                        let handle = rfd::AsyncFileDialog::new()
                            .add_filter("Segnali", &["wav", "csv", "txt"])
                            .pick_file()
                            .await?;
                        let name = handle.file_name();
                        let bytes = handle.read().await;
                        Some((name, bytes))
                    },
                    |r| match r {
                        None => m(Msg::Saved(None)),
                        Some((name, bytes)) => {
                            let lower = name.to_lowercase();
                            let parsed = if lower.ends_with(".wav") {
                                read_wav(&bytes)
                            } else {
                                match String::from_utf8(bytes) {
                                    Ok(t) => read_csv(&t, 1000.0),
                                    Err(_) => Err("il file non è testo UTF-8".into()),
                                }
                            };
                            m(Msg::Loaded(parsed.map(|r| (name, r))))
                        }
                    },
                );
            }
            Msg::Loaded(Ok((name, rec))) => {
                self.note = None;
                self.load(name, rec);
            }
            Msg::Loaded(Err(e)) => self.note = Some(format!("Non riesco a leggerlo: {e}")),
            Msg::Channel(c) => {
                self.channel = c.0;
                self.cache = None;
            }
            Msg::Fs(s) => {
                self.fs = s;
                self.cache = None;
            }
            Msg::Window(w) => {
                self.window = w.0;
                self.cache = None;
            }
            Msg::Len(l) => {
                self.len = l.0;
                self.cache = None;
            }
            Msg::Filter(on) => {
                self.filter_on = on;
                self.cache = None;
            }
            Msg::SuggestFilter => {
                self.filter_on = true;
                self.cache = None;
            }
            Msg::SaveWav | Msg::SaveCsv => {
                let Some(c) = &self.cache else {
                    return Task::none();
                };
                let fs = c.fs;
                let base = self
                    .name
                    .rsplit_once('.')
                    .map_or(self.name.as_str(), |(a, _)| a)
                    .replace(['/', '\\', ' ', '(', ')'], "_");
                let (bytes, file, filter_name, ext) = if matches!(msg, Msg::SaveWav) {
                    let src = c.y.as_ref().unwrap_or(&c.x);
                    let peak = src.iter().fold(0.0f64, |a, v| a.max(v.abs()));
                    let scale = if peak > 1.0 { 1.0 / peak } else { 1.0 };
                    let scaled: Vec<f64> = src.iter().map(|v| v * scale).collect();
                    (
                        write_wav(fs, &scaled),
                        format!("{base}{}.wav", if c.y.is_some() { "_filtrato" } else { "" }),
                        "Audio WAV",
                        "wav",
                    )
                } else {
                    let mut cols: Vec<(&str, &[f64])> = vec![("ingresso", &c.x)];
                    if let Some(y) = &c.y {
                        cols.push(("filtrato", y));
                    }
                    (
                        write_csv(fs, &cols).into_bytes(),
                        format!("{base}.csv"),
                        "Tabella CSV",
                        "csv",
                    )
                };
                return Task::perform(
                    async move {
                        let handle = rfd::AsyncFileDialog::new()
                            .add_filter(filter_name, &[ext])
                            .set_file_name(&file)
                            .save_file()
                            .await?;
                        let path = handle.path().to_path_buf();
                        std::fs::write(&path, bytes).ok()?;
                        Some(path.display().to_string())
                    },
                    |r| m(Msg::Saved(r)),
                );
            }
            Msg::Saved(r) => {
                if let Some(p) = r {
                    self.note = Some(format!("Salvato in {p}"));
                }
            }
        }
        Task::none()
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
        col = col.push(widgets::section("Sorgente"));
        col = col.push(
            row![
                widgets::labeled_button(
                    icons::Glyph::Open,
                    "Apri WAV o CSV",
                    icons::Tone::OnAccent,
                    Some(m(Msg::Open)),
                    theme::primary,
                ),
                widgets::labeled_button(
                    icons::Glyph::Play,
                    "Simulazione",
                    icons::Tone::Normal,
                    Some(Message::DspFromScope),
                    theme::ghost,
                ),
            ]
            .spacing(6),
        );
        col = col.push(
            pick_list(Builtin::ALL, self.builtin, |b| m(Msg::Builtin(b)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        if let Some(n) = &self.note {
            col = col.push(
                text(n.clone())
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
        }
        if let Some(rec) = &self.rec {
            col = col.push(
                text(self.name.clone())
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM),
            );
            if rec.channels.len() > 1 {
                let chans: Vec<Chan> = rec
                    .channels
                    .iter()
                    .enumerate()
                    .map(|(i, c)| Chan(i, c.0.clone()))
                    .collect();
                let cur = chans.get(self.channel).cloned();
                col = col.push(pick_row(
                    "Canale",
                    pick_list(chans, cur, |c| m(Msg::Channel(c)))
                        .width(170)
                        .padding([4, 8])
                        .text_size(theme::TEXT_SM)
                        .into(),
                ));
            }
            col = col.push(field_row(
                "Campionamento fs",
                &self.fs,
                positive(&self.fs).is_some(),
                "Hz",
                |s| m(Msg::Fs(s)),
            ));
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Analisi"));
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
            "Spettrogramma",
            pick_list(LENS, Some(Len(self.len)), |l| m(Msg::Len(l)))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM)
                .into(),
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Filtro"));
        let tab = |label: &'static str, on: bool| -> Element<'static, Message> {
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .padding([5, 8])
                .style(theme::tab(self.filter_on == on))
                .on_press(m(Msg::Filter(on)))
                .into()
        };
        col = col.push(crate::rf::segmented(vec![
            tab("Originale", false),
            tab("Con il filtro di Filtri", true),
        ]));
        if let Some(b) = self.builtin {
            col = col.push(
                button(
                    text("Usa il filtro consigliato")
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM),
                )
                .padding([5, 10])
                .style(theme::ghost)
                .on_press(m(Msg::SuggestFilter)),
            );
            col = col.push(text(b.hint()).size(theme::TEXT_XS).style(theme::text_muted));
        } else {
            col = col.push(
                text("Progetta il filtro nella scheda Filtri con la stessa fs del segnale, poi torna qui.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Salva"));
        let can = self.cache.is_some();
        col = col.push(
            row![
                widgets::labeled_button(
                    icons::Glyph::Save,
                    "WAV",
                    icons::Tone::Normal,
                    can.then(|| m(Msg::SaveWav)),
                    theme::ghost,
                ),
                widgets::labeled_button(
                    icons::Glyph::Save,
                    "CSV",
                    icons::Tone::Normal,
                    can.then(|| m(Msg::SaveCsv)),
                    theme::ghost,
                ),
            ]
            .spacing(6),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Il tuo segnale")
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
        let Some(c) = &self.cache else {
            return column![
                container(toolbar).padding([8, 12]),
                container(
                    text("Apri un file WAV o CSV, scegli un esempio o prendi le tracce dalla simulazione.")
                        .size(theme::TEXT_MD)
                        .style(theme::text_secondary)
                )
                .center(Length::Fill)
            ]
            .into();
        };
        let n = c.x.len();
        let dur = n as f64 / c.fs;
        // Inviluppo minimo/massimo: due punti per colonna.
        let envelope = |v: &[f64]| -> Vec<(f64, f64)> {
            let cols = 1200.min(v.len());
            let mut pts = Vec::with_capacity(2 * cols);
            for k in 0..cols {
                let a = k * v.len() / cols;
                let b = ((k + 1) * v.len() / cols).max(a + 1);
                let (lo, hi) = v[a..b]
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
                let t = a as f64 / c.fs;
                pts.push((t, lo));
                if b - a > 1 {
                    pts.push((t, hi));
                }
            }
            pts
        };
        let mut tc = Chart::new((0.0, dur), (-1.0, 1.0));
        tc.series.push(Series::line(
            "originale",
            Color {
                a: if c.y.is_some() { 0.45 } else { 1.0 },
                ..theme::CHANNELS[1]
            },
            envelope(&c.x),
        ));
        if let Some(y) = &c.y {
            tc.series
                .push(Series::line("filtrato", FILTERED_COLOR, envelope(y)));
        }
        tc = tc.fit_y();
        tc.x_fmt = |v| format!("{} s", num_short(v));
        tc.header = format!("{} · {} campioni · {}", self.name, n, format_si(dur, "s"));

        let to_db = |s: &Spectrum| -> Vec<(f64, f64)> {
            s.freqs
                .iter()
                .zip(&s.amp)
                .map(|(f, a)| (f * c.fs, 20.0 * a.max(1e-12).log10()))
                .collect()
        };
        let dx = to_db(&c.spec_x);
        let top = dx.iter().fold(f64::MIN, |m, v| m.max(v.1));
        let mut sc = Chart::new(
            (0.0, c.fs / 2.0),
            ((c.floor_db - 20.0).max(top - 140.0), top + 10.0),
        );
        sc.series.push(Series::line(
            "originale",
            Color {
                a: if c.spec_y.is_some() { 0.45 } else { 1.0 },
                ..theme::CHANNELS[1]
            },
            dx,
        ));
        if let Some(sy) = &c.spec_y {
            sc.series
                .push(Series::line("filtrato", FILTERED_COLOR, to_db(sy)));
        }
        sc.x_fmt = hz;
        sc.y_fmt = |v| format!("{} dB", num_short(v));
        sc.header = format!(
            "Spettro medio · {} di {} campioni · {}",
            if c.segments == 1 {
                "un tratto".to_string()
            } else {
                format!("{} tratti", c.segments)
            },
            c.spec_x.n,
            Win(self.window)
        );

        let sg = Spectrogram::from_stft(
            c.stft.clone(),
            c.fs,
            dur,
            70.0,
            format!(
                "Spettrogramma{} · tratti di {} campioni",
                if c.y.is_some() { " del filtrato" } else { "" },
                self.len
            ),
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
                .height(Length::FillPortion(2)),
            container(canvas(sc).width(Length::Fill).height(Length::Fill))
                .padding(pad)
                .height(Length::FillPortion(2)),
            container(canvas(sg).width(Length::Fill).height(Length::Fill))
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
        let Some(c) = &self.cache else {
            return thin(iced::widget::scrollable(col)).into();
        };
        let stats = |v: &[f64]| {
            let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
            let (lo, hi) = v
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
            (mean, rms(v), lo, hi)
        };
        let (mean, r, lo, hi) = stats(&c.x);
        let mut k = column![title("Segnale".into())].spacing(5);
        k = k.push(kv("Campionamento", hz(c.fs)));
        k = k.push(kv("Durata", format_si(c.x.len() as f64 / c.fs, "s")));
        k = k.push(kv("Campioni", format!("{}", c.x.len())));
        k = k.push(kv("Valor medio", num_short(mean)));
        k = k.push(kv("Valore efficace", num_short(r)));
        k = k.push(kv(
            "Minimo · massimo",
            format!("{} · {}", num_short(lo), num_short(hi)),
        ));
        if r > 0.0 {
            k = k.push(kv("Fattore di cresta", num(lo.abs().max(hi.abs()) / r, 2)));
        }
        k = k.push(kv(
            "Risoluzione dello spettro",
            hz(c.fs / c.spec_x.n as f64),
        ));
        if self.truncated {
            k = k.push(
                text(format!(
                    "Il file è lungo: analizzo i primi {} campioni.",
                    MAX_SAMPLES
                ))
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
        }
        col = col.push(card(k));

        let mut k = column![title(if c.y.is_some() {
            "Righe principali dopo il filtro".to_string()
        } else {
            "Righe principali".to_string()
        })]
        .spacing(5);
        if c.lines.is_empty() {
            k = k.push(
                text("Nessuna riga sopra il rumore.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
            );
        }
        for p in &c.lines {
            k = k.push(kv(
                &hz(p.freq * c.fs),
                format!("{} dB", num(20.0 * p.amp.max(1e-12).log10(), 1)),
            ));
        }
        k = k.push(kv(
            "Pavimento (mediana)",
            format!("{} dB", num(c.floor_db, 1)),
        ));
        col = col.push(card(k));

        if let Some(note) = &c.filter_note {
            let mut k = column![title("Filtro".into())].spacing(5);
            k = k.push(
                text(note.clone())
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
            );
            if let Some(y) = &c.y {
                let (_, ry, _, _) = stats(y);
                k = k.push(kv("Valore efficace dopo", num_short(ry)));
                if r > 0.0 && ry > 0.0 {
                    k = k.push(kv(
                        "Variazione",
                        format!("{} dB", num(20.0 * (ry / r).log10(), 1)),
                    ));
                }
            }
            col = col.push(card(k));
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gli_esempi_si_analizzano() {
        for b in Builtin::ALL {
            let mut st = ImportState::default();
            let _ = st.update(Msg::Builtin(b));
            st.refresh(None);
            let c = st.cache.as_ref().expect("analisi");
            assert!(!c.lines.is_empty(), "{b}");
        }
    }

    #[test]
    fn dalla_simulazione() {
        let t: Vec<f64> = (0..100).map(|i| i as f64 * 1e-5).collect();
        let v: Vec<f64> = t.iter().map(|x| (x * 1e4).sin()).collect();
        let (_, r) = from_scope(&t, &[("CH1".into(), v)]).unwrap();
        assert!((r.fs - 1e5).abs() < 1.0);
        assert_eq!(r.channels[0].1.len(), 100);
        assert!(from_scope(&t, &[]).is_err());
    }
}
