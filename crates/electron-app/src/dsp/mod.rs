//! L'area "Segnali": elaborazione numerica dei segnali. Il progetto dei filtri digitali
//! (FIR e IIR), il piano Z interattivo, l'analizzatore FFT, lo spettrogramma e le
//! wavelet.
//!
//! I calcoli sono nel crate `electron-dsp`.

pub(crate) mod chart;
mod convview;
mod fftview;
mod filters;
mod importview;
pub use importview::from_scope;
mod levels;
mod samplingview;
mod spectrogram;
mod stftview;
mod waveletview;
mod zdesign;
mod zplane;

use iced::widget::{button, column, container, scrollable, text};
use iced::{Element, Length, Task};

use electron_core::units::format_si;

use crate::rf::{segmented, thin};
use crate::{theme, Message};

/// Lo strumento dell'area segnali.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DspTool {
    #[default]
    Filters,
    ZPlane,
    Fft,
    Stft,
    Wavelet,
    Sampling,
    Conv,
    Import,
}

impl DspTool {
    pub const ALL: [DspTool; 8] = [
        DspTool::Filters,
        DspTool::ZPlane,
        DspTool::Fft,
        DspTool::Stft,
        DspTool::Wavelet,
        DspTool::Sampling,
        DspTool::Conv,
        DspTool::Import,
    ];
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(DspTool),
    Filters(filters::Msg),
    ZPlane(zdesign::Msg),
    Fft(fftview::Msg),
    Stft(stftview::Msg),
    Wavelet(waveletview::Msg),
    Sampling(samplingview::Msg),
    Conv(convview::Msg),
    Import(importview::Msg),
    /// Un esempio dello strumento aperto (per l'ambiente di sviluppo).
    Example(usize),
}

#[derive(Default)]
pub struct DspState {
    tool: DspTool,
    filters: filters::FiltersState,
    zplane: zdesign::ZDesignState,
    fft: fftview::FftState,
    stft: stftview::StftState,
    wavelet: waveletview::WaveletState,
    sampling: samplingview::SamplingState,
    conv: convview::ConvState,
    import: importview::ImportState,
}

/// Le schede di teoria dell'area.
pub const SHEETS: &[&str] = &[
    "filtri-digitali",
    "trasformata-z",
    "analisi-spettrale",
    "wavelet",
    "campionamento",
    "convoluzione",
    "segnali-reali",
];

impl DspState {
    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Filters(m) => return self.filters.update(m),
            Msg::ZPlane(m) => self.zplane.update(m),
            Msg::Fft(m) => self.fft.update(m),
            Msg::Stft(m) => self.stft.update(m),
            Msg::Wavelet(m) => self.wavelet.update(m),
            Msg::Sampling(m) => self.sampling.update(m),
            Msg::Conv(m) => self.conv.update(m),
            Msg::Import(importview::Msg::SuggestFilter) => {
                if let Some(k) = self.import.suggested_filter() {
                    let _ = self.filters.update(filters::example(k));
                }
                let _ = self.import.update(importview::Msg::SuggestFilter);
                self.import.refresh(self.filters.designed());
            }
            Msg::Import(m) => {
                let t = self.import.update(m);
                self.import.refresh(self.filters.designed());
                return t;
            }
            Msg::Example(n) => match self.tool {
                DspTool::Filters => return self.filters.update(filters::example(n)),
                DspTool::ZPlane => self.zplane.update(zdesign::example(n)),
                DspTool::Fft => self.fft.update(fftview::example(n)),
                DspTool::Stft => self.stft.update(stftview::example(n)),
                DspTool::Wavelet => self.wavelet.update(waveletview::example(n)),
                DspTool::Sampling => self.sampling.update(samplingview::example(n)),
                DspTool::Conv => self.conv.update(convview::example(n)),
                DspTool::Import => {
                    let _ = self.import.update(importview::example(n));
                }
            },
        }
        if self.tool == DspTool::Import {
            self.import.refresh(self.filters.designed());
        }
        Task::none()
    }

    /// Carica nello strumento "Il tuo segnale" un segnale arrivato da fuori (le tracce
    /// dell'oscilloscopio) e lo apre.
    pub fn import(&mut self, r: Result<(String, electron_dsp::io::Recording), String>) {
        self.tool = DspTool::Import;
        let _ = self.import.update(importview::Msg::Loaded(r));
        self.import.refresh(self.filters.designed());
    }

    /// La scheda di teoria dello strumento aperto.
    pub fn sheet(&self) -> &'static str {
        match self.tool {
            DspTool::Filters => "filtri-digitali",
            DspTool::ZPlane => "trasformata-z",
            DspTool::Fft | DspTool::Stft => "analisi-spettrale",
            DspTool::Wavelet => "wavelet",
            DspTool::Sampling => "campionamento",
            DspTool::Conv => "convoluzione",
            DspTool::Import => "segnali-reali",
        }
    }

    /// Il titolo nella barra in alto.
    pub fn title(&self) -> &'static str {
        match self.tool {
            DspTool::Filters => "Segnali · progetto di filtri digitali",
            DspTool::ZPlane => "Segnali · piano Z e trasformata Z",
            DspTool::Fft => "Segnali · analizzatore FFT",
            DspTool::Stft => "Segnali · spettrogramma",
            DspTool::Wavelet => "Segnali · wavelet",
            DspTool::Sampling => "Segnali · campionamento e quantizzazione",
            DspTool::Conv => "Segnali · convoluzione e correlazione",
            DspTool::Import => "Segnali · il tuo segnale",
        }
    }

    /// Il suggerimento nella barra di stato.
    pub fn hint(&self) -> &'static str {
        match self.tool {
            DspTool::Filters => {
                "Scegli un esempio o scrivi le specifiche · la curva deve restare nella fascia \
                 verde e fuori dalla zona rossa · \"Copia\" mette il codice C negli appunti"
            }
            DspTool::ZPlane => {
                "Trascina poli e zeri · avvicina un polo alla circonferenza per una \
                 risonanza stretta · tasto destro per toglierlo"
            }
            DspTool::Fft => {
                "Passa sopra lo spettro per leggere i valori · sposta una frequenza di mezzo \
                 bin e guarda il leakage · cambia finestra per contenerlo"
            }
            DspTool::Stft => {
                "Allunga o accorcia la finestra: guadagni in frequenza quello che perdi nel tempo"
            }
            DspTool::Wavelet => {
                "Passa sopra lo scalogramma per leggere tempo e frequenza · cambia famiglia e \
                 soglia e guarda quanti coefficienti restano"
            }
            DspTool::Sampling => {
                "Alza la frequenza oltre fs/2 e guarda dove ricade · cambia i bit del \
                 convertitore e prova il dither"
            }
            DspTool::Conv => {
                "Trascina n: la risposta all'impulso scorre sull'ingresso e l'uscita si \
                 costruisce un campione alla volta"
            }
            DspTool::Import => {
                "Apri un WAV o un CSV, o prendi le tracce dell'oscilloscopio · il filtro della \
                 scheda Filtri si applica sopra"
            }
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, t: DspTool| -> Element<'static, Message> {
            let active = self.tool == t;
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .width(Length::Shrink)
                .padding([5, 8])
                .style(theme::tab(active))
                .on_press(Message::Dsp(Msg::Tool(t)))
                .into()
        };
        let tabs = column![
            segmented(vec![
                tab("Filtri", DspTool::Filters),
                tab("Piano Z", DspTool::ZPlane),
                tab("Campioni", DspTool::Sampling),
                tab("Convoluzione", DspTool::Conv),
            ]),
            segmented(vec![
                tab("FFT", DspTool::Fft),
                tab("STFT", DspTool::Stft),
                tab("Wavelet", DspTool::Wavelet),
                tab("Il tuo segnale", DspTool::Import),
            ]),
        ]
        .spacing(4);
        let body = match self.tool {
            DspTool::Filters => self.filters.view_left(),
            DspTool::ZPlane => self.zplane.view_left(),
            DspTool::Fft => self.fft.view_left(),
            DspTool::Stft => self.stft.view_left(),
            DspTool::Wavelet => self.wavelet.view_left(),
            DspTool::Sampling => self.sampling.view_left(),
            DspTool::Conv => self.conv.view_left(),
            DspTool::Import => self.import.view_left(),
        };
        container(
            column![
                container(tabs).padding(iced::Padding {
                    top: 10.0,
                    right: 10.0,
                    bottom: 0.0,
                    left: 10.0
                }),
                thin(scrollable(container(body).padding(iced::Padding {
                    top: 4.0,
                    right: 16.0,
                    bottom: 16.0,
                    left: 14.0,
                }))),
            ]
            .spacing(8),
        )
        .width(330)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        match self.tool {
            DspTool::Filters => self.filters.view_center(),
            DspTool::ZPlane => self.zplane.view_center(),
            DspTool::Fft => self.fft.view_center(),
            DspTool::Stft => self.stft.view_center(),
            DspTool::Wavelet => self.wavelet.view_center(),
            DspTool::Sampling => self.sampling.view_center(),
            DspTool::Conv => self.conv.view_center(),
            DspTool::Import => self.import.view_center(),
        }
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        match self.tool {
            DspTool::Filters => self.filters.view_results(),
            DspTool::ZPlane => self.zplane.view_results(),
            DspTool::Fft => self.fft.view_results(),
            DspTool::Stft => self.stft.view_results(),
            DspTool::Wavelet => self.wavelet.view_results(),
            DspTool::Sampling => self.sampling.view_results(),
            DspTool::Conv => self.conv.view_results(),
            DspTool::Import => self.import.view_results(),
        }
    }
}

/// Per le schermate: lo strumento `n` (0 filtri, 1 piano Z, 2 FFT, 3 spettrogramma, 4 wavelet,
/// 5 campionamento, 6 convoluzione, 7 il tuo segnale).
pub fn tool(n: usize) -> Msg {
    Msg::Tool(DspTool::ALL[n % DspTool::ALL.len()])
}

/// Nel "tuo segnale", carica e applica il filtro consigliato per l'esempio.
pub fn suggest_filter() -> Msg {
    Msg::Import(importview::Msg::SuggestFilter)
}

/// Sceglie l'esempio `n` dello strumento aperto.
pub fn example(n: usize) -> Msg {
    Msg::Example(n)
}

// ---- Pezzi comuni ----

/// Una frequenza leggibile: "50 Hz", "1,2 kHz".
pub(crate) fn hz(v: f64) -> String {
    format_si(v, "Hz")
}

/// Un numero corto per gli assi: tre cifre significative, la virgola all'italiana.
pub(crate) fn num_short(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    let d = if a >= 100.0 {
        0
    } else if a >= 10.0 {
        1
    } else if a >= 1.0 {
        2
    } else {
        3
    };
    let s = format!("{v:.d$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    s.replace('.', ",")
}

/// Taglia un testo in carattere fisso perché stia in `width` pixel, con i puntini.
pub(crate) fn fit(s: &str, width: f32) -> String {
    let max = (width / 7.2).floor().max(4.0) as usize;
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

/// La fase "srotolata": toglie i salti di 2π tra campioni vicini.
pub(crate) fn unwrap_phase(ph: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut offset = 0.0;
    let mut prev: Option<f64> = None;
    for p in ph {
        if let Some(q) = prev {
            let mut d = p - q;
            while d > std::f64::consts::PI {
                offset -= std::f64::consts::TAU;
                d -= std::f64::consts::TAU;
            }
            while d < -std::f64::consts::PI {
                offset += std::f64::consts::TAU;
                d += std::f64::consts::TAU;
            }
        }
        prev = Some(p);
        out.push(p + offset);
    }
    out
}

/// Testo nel colore di un poli o di uno zero, più scuro nel tema chiaro.
pub(crate) fn colored_text(c: iced::Color) -> impl Fn(&iced::Theme) -> iced::widget::text::Style {
    crate::power::colored(c)
}
