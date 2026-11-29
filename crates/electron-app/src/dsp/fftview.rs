//! L'analizzatore FFT: un segnale di prova, la finestra, lo zero-padding e lo spettro,
//! per vedere dal vivo leakage, risoluzione e pavimento di rumore.

use iced::widget::{button, canvas, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_core::units::format_si;
use electron_dsp::filter::db;
use electron_dsp::signal::{generate, rms, Component, Shape};
use electron_dsp::spectrum::{fft_len, noise_floor_db, peaks, spectrum, window_info};
use electron_dsp::window::Window;

use super::chart::{Chart, Marker, Series};
use super::{hz, num_short};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

/// La finestra nel menu (Kaiser con il suo β).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Win(pub Window);

impl std::fmt::Display for Win {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Window::Kaiser(b) => write!(f, "Kaiser β = {}", num_short(b)),
            w => f.write_str(w.name()),
        }
    }
}

pub const WINDOWS: [Window; 8] = [
    Window::Rectangular,
    Window::Hann,
    Window::Hamming,
    Window::Blackman,
    Window::BlackmanHarris,
    Window::FlatTop,
    Window::Kaiser(6.0),
    Window::Kaiser(12.0),
];

/// La forma di una componente nel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Off,
    Sine,
    Square,
    Triangle,
    Sawtooth,
}

impl Form {
    pub const ALL: [Form; 5] = [
        Form::Off,
        Form::Sine,
        Form::Square,
        Form::Triangle,
        Form::Sawtooth,
    ];
    fn shape(&self) -> Option<Shape> {
        match self {
            Form::Off => None,
            Form::Sine => Some(Shape::Sine),
            Form::Square => Some(Shape::Square),
            Form::Triangle => Some(Shape::Triangle),
            Form::Sawtooth => Some(Shape::Sawtooth),
        }
    }
}

impl std::fmt::Display for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Form::Off => "Spenta",
            Form::Sine => "Sinusoide",
            Form::Square => "Quadra",
            Form::Triangle => "Triangolare",
            Form::Sawtooth => "Dente di sega",
        })
    }
}

/// Il fattore di zero-padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pad(pub usize);

impl std::fmt::Display for Pad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 == 1 {
            f.write_str("Nessuno")
        } else {
            write!(f, "× {}", self.0)
        }
    }
}

pub const PADS: [Pad; 6] = [Pad(1), Pad(2), Pad(4), Pad(8), Pad(16), Pad(32)];

/// Una componente come si scrive nei campi.
#[derive(Debug, Clone, PartialEq)]
pub struct Comp {
    form: Form,
    freq: String,
    amp: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Example {
    pub label: &'static str,
    fs: f64,
    n: usize,
    window: Window,
    pad: usize,
    comps: [(Form, f64, f64); 3],
    noise: f64,
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

const OFF: (Form, f64, f64) = (Form::Off, 0.0, 0.0);

pub const EXAMPLES: [Example; 7] = [
    Example {
        label: "Sinusoide su un bin: nessun leakage",
        fs: 1000.0,
        n: 100,
        window: Window::Rectangular,
        pad: 1,
        comps: [(Form::Sine, 50.0, 1.0), OFF, OFF],
        noise: 0.0,
    },
    Example {
        label: "Sinusoide tra due bin: leakage",
        fs: 1000.0,
        n: 100,
        window: Window::Rectangular,
        pad: 1,
        comps: [(Form::Sine, 55.0, 1.0), OFF, OFF],
        noise: 0.0,
    },
    Example {
        label: "Tono debole vicino a uno forte",
        fs: 1000.0,
        n: 512,
        window: Window::BlackmanHarris,
        pad: 4,
        comps: [(Form::Sine, 100.3, 1.0), (Form::Sine, 140.0, 0.001), OFF],
        noise: 0.0,
    },
    Example {
        label: "Due toni vicini: la risoluzione",
        fs: 1000.0,
        n: 128,
        window: Window::Hann,
        pad: 8,
        comps: [(Form::Sine, 100.0, 1.0), (Form::Sine, 112.0, 1.0), OFF],
        noise: 0.0,
    },
    Example {
        label: "Zero-padding: più punti, non più risoluzione",
        fs: 1000.0,
        n: 32,
        window: Window::Rectangular,
        pad: 16,
        comps: [(Form::Sine, 100.0, 1.0), (Form::Sine, 130.0, 0.7), OFF],
        noise: 0.0,
    },
    Example {
        label: "Onda quadra: armoniche dispari",
        fs: 8000.0,
        n: 2048,
        window: Window::Hann,
        pad: 1,
        comps: [(Form::Square, 250.0, 1.0), OFF, OFF],
        noise: 0.0,
    },
    Example {
        label: "Un tono sepolto nel rumore",
        fs: 1000.0,
        n: 8192,
        window: Window::Hann,
        pad: 1,
        comps: [(Form::Sine, 123.0, 0.05), OFF, OFF],
        noise: 1.0,
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    Fs(String),
    N(String),
    Window(Win),
    Pad(Pad),
    Form(usize, Form),
    Freq(usize, String),
    Amp(usize, String),
    Noise(String),
    Db(bool),
}

pub struct FftState {
    fs: String,
    n: String,
    window: Window,
    pad: usize,
    comps: Vec<Comp>,
    noise: String,
    db: bool,
}

impl Default for FftState {
    fn default() -> Self {
        let mut s = FftState {
            fs: String::new(),
            n: String::new(),
            window: Window::Hann,
            pad: 1,
            comps: Vec::new(),
            noise: String::new(),
            db: true,
        };
        s.apply(&EXAMPLES[1]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Fft(msg))
}

pub fn example(n: usize) -> Msg {
    Msg::Example(EXAMPLES[n % EXAMPLES.len()])
}

fn field(v: f64) -> String {
    num_short(v)
}

/// I campioni: da 8 a 65536.
fn samples(s: &str) -> Option<usize> {
    s.trim()
        .parse::<usize>()
        .ok()
        .filter(|n| (8..=65536).contains(n))
}

/// Un numero ≥ 0.
fn non_negative(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return Some(0.0);
    }
    electron_core::units::parse_si(t).filter(|v| *v >= 0.0 && v.is_finite())
}

struct Analysis {
    fs: f64,
    x: Vec<f64>,
    spec: electron_dsp::spectrum::Spectrum,
    comps: Vec<Component>,
    noise: f64,
}

impl FftState {
    fn apply(&mut self, e: &Example) {
        self.fs = field(e.fs);
        self.n = e.n.to_string();
        self.window = e.window;
        self.pad = e.pad;
        self.comps = e
            .comps
            .iter()
            .map(|(f, fr, a)| Comp {
                form: *f,
                freq: if *f == Form::Off {
                    "200".into()
                } else {
                    field(*fr)
                },
                amp: if *f == Form::Off {
                    "0,5".into()
                } else {
                    field(*a)
                },
            })
            .collect();
        self.noise = field(e.noise);
    }

    fn analysis(&self) -> Option<Analysis> {
        let fs = positive(&self.fs)?;
        let n = samples(&self.n)?;
        let noise = non_negative(&self.noise)?;
        let mut comps = Vec::new();
        for c in &self.comps {
            if let Some(shape) = c.form.shape() {
                comps.push(Component {
                    shape,
                    freq: positive(&c.freq)?,
                    amp: non_negative(&c.amp)?,
                    phase: 0.0,
                });
            }
        }
        let x = generate(&comps, 0.0, noise, fs, n);
        let nfft = fft_len(n, self.pad, false);
        let spec = spectrum(&x, self.window, nfft);
        Some(Analysis {
            fs,
            x,
            spec,
            comps,
            noise,
        })
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Example(e) => self.apply(&e),
            Msg::Fs(s) => self.fs = s,
            Msg::N(s) => self.n = s,
            Msg::Window(w) => self.window = w.0,
            Msg::Pad(p) => self.pad = p.0,
            Msg::Form(i, f) => {
                if let Some(c) = self.comps.get_mut(i) {
                    c.form = f;
                }
            }
            Msg::Freq(i, s) => {
                if let Some(c) = self.comps.get_mut(i) {
                    c.freq = s;
                }
            }
            Msg::Amp(i, s) => {
                if let Some(c) = self.comps.get_mut(i) {
                    c.amp = s;
                }
            }
            Msg::Noise(s) => self.noise = s,
            Msg::Db(b) => self.db = b,
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Segnale"));
        col = col.push(
            pick_list(EXAMPLES, None::<Example>, |e| m(Msg::Example(e)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        for (i, c) in self.comps.iter().enumerate() {
            col = col.push(
                row![
                    text(format!("{}", i + 1))
                        .size(theme::TEXT_SM)
                        .font(theme::MONO)
                        .style(theme::text_muted)
                        .width(12),
                    pick_list(Form::ALL, Some(c.form), move |f| m(Msg::Form(i, f)))
                        .width(Length::Fill)
                        .padding([4, 8])
                        .text_size(theme::TEXT_SM),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
            if c.form != Form::Off {
                col = col.push(field_row(
                    "   frequenza",
                    &c.freq,
                    positive(&c.freq).is_some(),
                    "Hz",
                    move |s| m(Msg::Freq(i, s)),
                ));
                col = col.push(field_row(
                    "   ampiezza di picco",
                    &c.amp,
                    non_negative(&c.amp).is_some(),
                    "V",
                    move |s| m(Msg::Amp(i, s)),
                ));
            }
        }
        col = col.push(field_row(
            "Rumore (valore efficace)",
            &self.noise,
            non_negative(&self.noise).is_some(),
            "V",
            |s| m(Msg::Noise(s)),
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Acquisizione"));
        col = col.push(field_row(
            "Campionamento fs",
            &self.fs,
            positive(&self.fs).is_some(),
            "Hz",
            |s| m(Msg::Fs(s)),
        ));
        col = col.push(field_row(
            "Campioni N",
            &self.n,
            samples(&self.n).is_some(),
            "",
            |s| m(Msg::N(s)),
        ));
        col = col.push(
            text("La durata N/fs decide la risoluzione: due righe si separano solo se distano più di fs/N.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("FFT"));
        col = col.push(
            row![
                text("Finestra")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                pick_list(WINDOWS.map(Win), Some(Win(self.window)), |w| m(
                    Msg::Window(w)
                ))
                .width(170)
                .padding([4, 8])
                .text_size(theme::TEXT_SM),
            ]
            .align_y(Alignment::Center),
        );
        col = col.push(
            row![
                text("Zero-padding")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                pick_list(PADS, Some(Pad(self.pad)), |p| m(Msg::Pad(p)))
                    .width(170)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
            ]
            .align_y(Alignment::Center),
        );
        col = col.push(
            text("Gli zeri in coda infittiscono i punti dello spettro (i pallini restano i bin veri), ma non separano righe più vicine.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let seg = |label: &'static str, on: bool| -> Element<'static, Message> {
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .padding([4, 10])
                .style(theme::tab(self.db == on))
                .on_press(m(Msg::Db(on)))
                .into()
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Analizzatore FFT")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal().width(8),
            row![seg("dB", true), seg("Lineare", false)].spacing(2),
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
                    text("Correggi i campi in rosso.")
                        .size(theme::TEXT_MD)
                        .style(theme::text_secondary)
                )
                .center(Length::Fill)
            ]
            .into();
        };
        let n = a.x.len();
        // Il segnale nel tempo con la finestra sovrapposta.
        let t_ms = |i: usize| i as f64 / a.fs * 1000.0;
        let peak = a.x.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-12);
        let w = self.window.periodic(n);
        let step = (n / 2000).max(1);
        let mut tc = Chart::new((0.0, t_ms(n.saturating_sub(1)).max(1e-9)), (-1.0, 1.0));
        tc.series.push(Series::line(
            "segnale",
            theme::CHANNELS[1],
            (0..n).step_by(step).map(|i| (t_ms(i), a.x[i])).collect(),
        ));
        tc.series.push(
            Series::line(
                "finestra",
                theme::CHANNELS[0],
                (0..n)
                    .step_by(step)
                    .map(|i| (t_ms(i), w[i] * peak))
                    .collect(),
            )
            .dashed(),
        );
        tc = tc.fit_y();
        tc.x_fmt = |v| format!("{} ms", num_short(v));
        tc.header = format!(
            "{} campioni in {} · la finestra (tratteggio) smorza i bordi",
            n,
            format_si(n as f64 / a.fs, "s")
        );

        // Lo spettro.
        let fs = a.fs;
        let val = |v: f64| if self.db { db(v) } else { v };
        let mut sc = Chart::new((0.0, fs / 2.0), (-1.0, 1.0));
        let pts: Vec<(f64, f64)> = a
            .spec
            .freqs
            .iter()
            .zip(&a.spec.amp)
            .map(|(f, v)| (f * fs, val(*v)))
            .collect();
        sc.series.push(Series::line("|X|", theme::CHANNELS[1], pts));
        if self.pad > 1 && n <= 128 {
            // I bin veri, senza zeri.
            let bins = spectrum(&a.x, self.window, n);
            sc.series.push(Series::stem(
                "bin",
                theme::CHANNELS[0],
                bins.freqs
                    .iter()
                    .zip(&bins.amp)
                    .map(|(f, v)| (f * fs, val(*v)))
                    .collect(),
            ));
        }
        sc.stem_from_bottom = self.db;
        if self.db {
            let top = a.spec.amp.iter().fold(1e-12f64, |m, v| m.max(*v));
            let topdb = db(top);
            let floor = noise_floor_db(&a.spec).min(topdb - 40.0);
            sc.y_range = ((floor - 20.0).max(topdb - 180.0), topdb + 8.0);
            sc.y_fmt = |v| format!("{} dB", v.round());
        } else {
            sc = sc.fit_y();
            sc.y_range.0 = 0.0;
            sc.y_fmt = |v| format!("{} V", num_short(v));
        }
        sc.x_fmt = hz;
        for c in &a.comps {
            if c.shape == Shape::Sine && c.freq < fs / 2.0 {
                sc.markers.push(Marker {
                    x: c.freq,
                    label: String::new(),
                    color: Color::from_rgba(0.98, 0.8, 0.08, 0.35),
                });
            }
        }
        sc.header = format!(
            "Spettro · {} punti di FFT · ampiezza di picco{}",
            a.spec.nfft,
            if self.db { " in dB (0 dB = 1 V)" } else { "" }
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
            col = col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let n = a.x.len() as f64;
        let fs = a.fs;
        let df = fs / n;
        let wi = window_info(self.window, a.x.len().min(4096));

        let mut k = column![title("Risoluzione".into())].spacing(5);
        k = k.push(kv("Durata", format_si(n / fs, "s")));
        k = k.push(kv("Distanza tra i bin fs/N", hz(df)));
        k = k.push(kv("Punti dello spettro", hz(fs / a.spec.nfft as f64)));
        k = k.push(kv("Larghezza a −3 dB", hz(wi.width_3db * df)));
        k = k.push(kv("Banda di rumore (ENBW)", hz(wi.enbw * df)));
        k = k.push(
            text("Con la finestra il lobo principale si allarga: due toni si separano se distano almeno un paio di larghezze a −3 dB.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        let mut k = column![title(format!("Finestra {}", Win(self.window)))].spacing(5);
        k = k.push(kv(
            "Lobo laterale più alto",
            format!("{} dB", num(wi.sidelobe_db, 1)),
        ));
        k = k.push(kv(
            "Scalloping (mezzo bin)",
            format!("−{} dB", num(wi.scallop_db, 2)),
        ));
        k = k.push(kv("Guadagno coerente", num(wi.coherent_gain, 3)));
        k = k.push(kv("ENBW", format!("{} bin", num(wi.enbw, 2))));
        k = k.push(
            text(match self.window {
                Window::Rectangular => "Lobo stretto ma lobi laterali alti: va bene solo se il segnale è periodico nella finestra.",
                Window::FlatTop => "Lobo larghissimo e piatto: misura l'ampiezza giusta anche tra due bin.",
                Window::BlackmanHarris => "Lobi laterali sotto −90 dB: fa vedere toni deboli accanto a uno forte.",
                _ => "Un buon compromesso tra risoluzione e dispersione.",
            })
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(card(k));

        let floor = noise_floor_db(&a.spec);
        let found = peaks(&a.spec, 6, floor + 10.0);
        let mut k = column![title("Righe trovate".into())].spacing(5);
        if found.is_empty() {
            k = k.push(
                text("Nessuna riga sopra il rumore.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted),
            );
        }
        for p in &found {
            k = k.push(kv(
                &hz(p.freq * fs),
                format!("{} dB · {}", num(db(p.amp), 1), format_si(p.amp, "V")),
            ));
        }
        k = k.push(kv("Pavimento (mediana)", format!("{} dB", num(floor, 1))));
        col = col.push(card(k));

        // Leakage: le frequenze cadono su un bin?
        let mut k = column![title("Leakage".into())].spacing(5);
        for c in a.comps.iter().filter(|c| c.shape == Shape::Sine) {
            let bins = c.freq / df;
            let off = (bins - bins.round()).abs();
            k = k.push(kv(
                &hz(c.freq),
                if off < 1e-6 {
                    format!("sul bin {}", bins.round())
                } else {
                    format!("{} bin, fuori griglia", num(bins, 2))
                },
            ));
        }
        k = k.push(
            text("Se nella registrazione non entra un numero intero di periodi, l'energia si sparge sui bin vicini: è il leakage. La finestra lo contiene.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        if a.noise > 0.0 {
            let sig: f64 = a.comps.iter().map(|c| c.amp * c.amp / 2.0).sum();
            let snr = 10.0 * (sig / (a.noise * a.noise)).log10();
            let gain = 10.0 * (n / 2.0 / wi.enbw).log10();
            let mut k = column![title("Rumore".into())].spacing(5);
            k = k.push(kv("Valore efficace misurato", format_si(rms(&a.x), "V")));
            k = k.push(kv("SNR nel tempo", format!("{} dB", num(snr, 1))));
            k = k.push(kv("Guadagno della FFT", format!("{} dB", num(gain, 1))));
            k = k.push(
                text("Il rumore si divide su N/2 bin, la sinusoide resta in uno: più campioni, più il tono emerge.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
            col = col.push(card(k));
        }
        thin(iced::widget::scrollable(col)).into()
    }
}
