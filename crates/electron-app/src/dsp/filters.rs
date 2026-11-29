//! Il progettista di filtri: dalla specifica (bande, ondulazione, attenuazione) al filtro
//! FIR o IIR, con la risposta, il piano z, la risposta all'impulso e il codice C.

use iced::widget::{button, checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length, Task};

use electron_core::units::format_si;
use electron_dsp::design::{self, Design, Method};
use electron_dsp::export::{c_code, Format};
use electron_dsp::filter::db;
use electron_dsp::fir::Response;
use electron_dsp::iir::{self, Family, Spec};
use electron_dsp::window::{kaiser_length, Window};
use electron_dsp::Filter;

use super::chart::{Chart, Marker, Region, Series};
use super::zplane::ZPlane;
use super::{hz, unwrap_phase};
use crate::plant::check_row;
use crate::power::{card, field_row, kv, num, title};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

/// Il metodo nel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Kaiser,
    Window,
    Remez,
    Iir(Family),
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Kaiser,
        Kind::Window,
        Kind::Remez,
        Kind::Iir(Family::Butterworth),
        Kind::Iir(Family::Chebyshev1),
        Kind::Iir(Family::Chebyshev2),
        Kind::Iir(Family::Elliptic),
    ];
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::Kaiser => f.write_str("FIR · finestra di Kaiser"),
            Kind::Window => f.write_str("FIR · finestra fissa"),
            Kind::Remez => f.write_str("FIR · Parks-McClellan"),
            Kind::Iir(fam) => write!(f, "IIR · {fam}"),
        }
    }
}

/// Una finestra fissa nel menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Win(pub Window);

impl std::fmt::Display for Win {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (~{} dB)",
            self.0.name(),
            self.0.fir_attenuation().round()
        )
    }
}

/// La vista del grafico principale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Magnitude,
    Phase,
    Delay,
}

/// Un esempio pronto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Example {
    pub label: &'static str,
    kind: Kind,
    response: Response,
    fs: f64,
    f1: f64,
    f2: f64,
    df: f64,
    ripple: f64,
    atten: f64,
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

pub const EXAMPLES: [Example; 5] = [
    Example {
        label: "Sensore a 1 kHz · passa basso 50 Hz",
        kind: Kind::Iir(Family::Butterworth),
        response: Response::LowPass,
        fs: 1000.0,
        f1: 50.0,
        f2: 0.0,
        df: 50.0,
        ripple: 1.0,
        atten: 40.0,
    },
    Example {
        label: "Audio 48 kHz · anti-aliasing a 20 kHz",
        kind: Kind::Remez,
        response: Response::LowPass,
        fs: 48000.0,
        f1: 20000.0,
        f2: 0.0,
        df: 2000.0,
        ripple: 0.1,
        atten: 80.0,
    },
    Example {
        label: "Ronzio di rete · elimina 50 Hz",
        kind: Kind::Iir(Family::Elliptic),
        response: Response::BandStop,
        fs: 1000.0,
        f1: 47.0,
        f2: 53.0,
        df: 10.0,
        ripple: 0.5,
        atten: 40.0,
    },
    Example {
        label: "ECG a 500 Hz · passa banda 0,7 – 40 Hz",
        kind: Kind::Iir(Family::Chebyshev2),
        response: Response::BandPass,
        fs: 500.0,
        f1: 0.7,
        f2: 40.0,
        df: 0.5,
        ripple: 1.0,
        atten: 30.0,
    },
    Example {
        label: "Voce a 8 kHz · passa alto 300 Hz",
        kind: Kind::Kaiser,
        response: Response::HighPass,
        fs: 8000.0,
        f1: 300.0,
        f2: 0.0,
        df: 150.0,
        ripple: 0.5,
        atten: 50.0,
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    Kind(Kind),
    Window(Win),
    Response(Response),
    Fs(String),
    F1(String),
    F2(String),
    Df(String),
    Ripple(String),
    Atten(String),
    AutoOrder(bool),
    Order(String),
    View(View),
    Q15(bool),
    Copy,
    Save,
    Saved(Option<String>),
}

pub struct FiltersState {
    kind: Kind,
    window: Window,
    response: Response,
    fs: String,
    f1: String,
    f2: String,
    df: String,
    ripple: String,
    atten: String,
    auto_order: bool,
    order: String,
    view: View,
    q15: bool,
    note: Option<String>,
    /// La specifica e il progetto calcolati all'ultima modifica.
    result: Option<(Spec, Result<Design, String>)>,
}

impl Default for FiltersState {
    fn default() -> Self {
        let mut s = FiltersState {
            kind: Kind::Kaiser,
            window: Window::Hamming,
            response: Response::LowPass,
            fs: String::new(),
            f1: String::new(),
            f2: String::new(),
            df: String::new(),
            ripple: String::new(),
            atten: String::new(),
            auto_order: true,
            order: "8".into(),
            view: View::Magnitude,
            q15: false,
            note: None,
            result: None,
        };
        s.apply(&EXAMPLES[0]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Dsp(super::Msg::Filters(msg))
}

pub fn example(n: usize) -> Msg {
    Msg::Example(EXAMPLES[n % EXAMPLES.len()])
}

fn field(v: f64) -> String {
    let s = format!("{v}");
    s.replace('.', ",")
}

impl FiltersState {
    fn apply(&mut self, e: &Example) {
        self.kind = e.kind;
        self.response = e.response;
        self.fs = field(e.fs);
        self.f1 = field(e.f1);
        self.f2 = field(e.f2);
        self.df = field(e.df);
        self.ripple = field(e.ripple);
        self.atten = field(e.atten);
        self.auto_order = true;
        self.recompute();
    }

    fn fs(&self) -> Option<f64> {
        positive(&self.fs)
    }

    /// La specifica normalizzata (frazioni di fs) dai campi.
    fn spec(&self) -> Option<Spec> {
        let fs = self.fs()?;
        let f1 = positive(&self.f1)? / fs;
        let df = positive(&self.df)? / fs;
        let ripple = positive(&self.ripple)?;
        let atten = positive(&self.atten)?;
        let (pass, stop) = match self.response {
            Response::LowPass => ((f1, 0.0), (f1 + df, 0.0)),
            Response::HighPass => ((f1, 0.0), (f1 - df, 0.0)),
            Response::BandPass => {
                let f2 = positive(&self.f2)? / fs;
                ((f1, f2), (f1 - df, f2 + df))
            }
            Response::BandStop => {
                let f2 = positive(&self.f2)? / fs;
                ((f1 - df, f2 + df), (f1, f2))
            }
        };
        Some(Spec {
            response: self.response,
            pass,
            stop,
            ripple,
            atten,
        })
    }

    fn method(&self) -> Method {
        match self.kind {
            Kind::Kaiser => Method::FirKaiser,
            Kind::Window => Method::FirWindow(self.window),
            Kind::Remez => Method::FirRemez,
            Kind::Iir(f) => Method::Iir(f),
        }
    }

    fn order(&self) -> Option<usize> {
        if self.auto_order {
            return None;
        }
        let o: usize = self.order.trim().parse().ok()?;
        let o = o.clamp(1, if self.kind_is_fir() { 800 } else { 30 });
        // Per le bande l'ordine del prototipo è metà di quello del filtro.
        Some(if !self.kind_is_fir() && self.response.is_band() {
            o.div_ceil(2)
        } else {
            o
        })
    }

    fn kind_is_fir(&self) -> bool {
        !matches!(self.kind, Kind::Iir(_))
    }

    fn recompute(&mut self) {
        self.result = self.spec().map(|s| {
            let r = design::design(&s, self.method(), self.order());
            (s, r)
        });
        // Mostra l'ordine trovato nel campo, così lo si può ritoccare a mano.
        if self.auto_order {
            if let Some((_, Ok(d))) = &self.result {
                self.order = d.order.to_string();
            }
        }
    }

    fn design(&self) -> Option<(&Spec, &Design)> {
        match &self.result {
            Some((s, Ok(d))) => Some((s, d)),
            _ => None,
        }
    }

    /// Il filtro progettato, per usarlo su altri segnali: la frequenza di campionamento per
    /// cui è stato progettato, una descrizione corta e il filtro.
    pub fn designed(&self) -> Option<(f64, String, Filter)> {
        let (_, d) = self.design()?;
        let fs = self.fs()?;
        let edges = self.edges_text();
        Some((
            fs,
            format!(
                "{} {} {}, ordine {}",
                self.kind, self.response, edges, d.order
            ),
            d.filter.clone(),
        ))
    }

    /// Il nome del filtro per il codice C.
    fn c_name(&self) -> String {
        match self.response {
            Response::LowPass => "passa_basso",
            Response::HighPass => "passa_alto",
            Response::BandPass => "passa_banda",
            Response::BandStop => "elimina_banda",
        }
        .into()
    }

    fn c_text(&self) -> Option<String> {
        let (_, d) = self.design()?;
        let fs = self.fs()?;
        let fmt = if self.q15 && d.filter.is_fir() {
            Format::Q15
        } else {
            Format::Float
        };
        let desc = format!(
            "{} {}, {}, fs = {}, ordine {}",
            self.response,
            self.edges_text(),
            self.kind,
            format_si(fs, "Hz"),
            d.order
        );
        Some(c_code(&d.filter, &self.c_name(), &desc, fmt))
    }

    fn edges_text(&self) -> String {
        let f1 = positive(&self.f1).map(hz).unwrap_or_default();
        let f2 = positive(&self.f2).map(hz).unwrap_or_default();
        if self.response.is_band() {
            format!("{f1} – {f2}")
        } else {
            f1
        }
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        self.note = None;
        match msg {
            Msg::Example(e) => self.apply(&e),
            Msg::Kind(k) => {
                self.kind = k;
                self.auto_order = true;
            }
            Msg::Window(w) => self.window = w.0,
            Msg::Response(r) => {
                if r.is_band() && !self.response.is_band() {
                    // Una seconda frequenza sensata: il doppio della prima.
                    if let Some(f1) = positive(&self.f1) {
                        self.f2 = field(f1 * 2.0);
                    }
                }
                self.response = r;
            }
            Msg::Fs(s) => self.fs = s,
            Msg::F1(s) => self.f1 = s,
            Msg::F2(s) => self.f2 = s,
            Msg::Df(s) => self.df = s,
            Msg::Ripple(s) => self.ripple = s,
            Msg::Atten(s) => self.atten = s,
            Msg::AutoOrder(b) => self.auto_order = b,
            Msg::Order(s) => self.order = s,
            Msg::View(v) => {
                self.view = v;
                return Task::none();
            }
            Msg::Q15(b) => {
                self.q15 = b;
                return Task::none();
            }
            Msg::Copy => {
                if let Some(c) = self.c_text() {
                    self.note = Some("Codice copiato negli appunti.".into());
                    return iced::clipboard::write(c);
                }
                return Task::none();
            }
            Msg::Save => {
                let Some(c) = self.c_text() else {
                    return Task::none();
                };
                let name = format!("{}.h", self.c_name());
                return Task::perform(
                    async move {
                        let handle = rfd::AsyncFileDialog::new()
                            .add_filter("Intestazione C", &["h", "c"])
                            .set_file_name(&name)
                            .save_file()
                            .await?;
                        let path = handle.path().to_path_buf();
                        std::fs::write(&path, c).ok()?;
                        Some(path.display().to_string())
                    },
                    |r| m(Msg::Saved(r)),
                );
            }
            Msg::Saved(r) => {
                self.note = r.map(|p| format!("Salvato in {p}"));
                return Task::none();
            }
        }
        self.recompute();
        Task::none()
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Progetto"));
        col = col.push(
            pick_list(EXAMPLES, None::<Example>, |e| m(Msg::Example(e)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            pick_list(Kind::ALL, Some(self.kind), |k| m(Msg::Kind(k)))
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        if self.kind == Kind::Window {
            col = col.push(
                pick_list(
                    Window::FIXED[..5]
                        .iter()
                        .map(|w| Win(*w))
                        .collect::<Vec<_>>(),
                    Some(Win(self.window)),
                    |w| m(Msg::Window(w)),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
            );
        }
        col = col.push(
            text(match self.kind {
                Kind::Kaiser => "Kaiser sceglie β e la lunghezza dall'attenuazione: è il FIR a finestra più comodo.",
                Kind::Window => "Ogni finestra ha la sua attenuazione: se non basta, nessuna lunghezza la migliora.",
                Kind::Remez => "Equiripple: l'errore oscilla uguale in tutte le bande. Il FIR più corto per una specifica.",
                Kind::Iir(Family::Butterworth) => "Massimamente piatto in banda passante, nessuna ondulazione.",
                Kind::Iir(Family::Chebyshev1) => "Ondula in banda passante, ma scende molto più in fretta.",
                Kind::Iir(Family::Chebyshev2) => "Piatto in banda passante, ondula in banda oscura con zeri sulla circonferenza.",
                Kind::Iir(Family::Elliptic) => "Ondula in entrambe le bande: l'ordine più basso possibile.",
            })
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Specifiche"));
        col = col.push(
            pick_list(Response::ALL, Some(self.response), |r| m(Msg::Response(r)))
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(field_row(
            "Campionamento fs",
            &self.fs,
            self.fs().is_some(),
            "Hz",
            |s| m(Msg::Fs(s)),
        ));
        let (l1, l2) = match self.response {
            Response::LowPass => ("Fine banda passante", ""),
            Response::HighPass => ("Inizio banda passante", ""),
            Response::BandPass => ("Banda passante da", "fino a"),
            Response::BandStop => ("Banda eliminata da", "fino a"),
        };
        col = col.push(field_row(
            l1,
            &self.f1,
            positive(&self.f1).is_some(),
            "Hz",
            |s| m(Msg::F1(s)),
        ));
        if self.response.is_band() {
            col = col.push(field_row(
                l2,
                &self.f2,
                positive(&self.f2).is_some(),
                "Hz",
                |s| m(Msg::F2(s)),
            ));
        }
        col = col.push(field_row(
            "Transizione Δf",
            &self.df,
            positive(&self.df).is_some(),
            "Hz",
            |s| m(Msg::Df(s)),
        ));
        col = col.push(field_row(
            "Ondulazione massima",
            &self.ripple,
            positive(&self.ripple).is_some(),
            "dB",
            |s| m(Msg::Ripple(s)),
        ));
        col = col.push(field_row(
            "Attenuazione minima",
            &self.atten,
            positive(&self.atten).is_some(),
            "dB",
            |s| m(Msg::Atten(s)),
        ));
        col = col.push(
            text("Più stretta è la transizione e più alta l'attenuazione, più lungo diventa il filtro.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Ordine"));
        col = col.push(
            checkbox(self.auto_order)
                .label("Il minimo che rispetta le specifiche")
                .on_toggle(|b| m(Msg::AutoOrder(b)))
                .text_size(theme::TEXT_SM),
        );
        if !self.auto_order {
            let ok = self.order.trim().parse::<usize>().is_ok_and(|v| v >= 1);
            col = col.push(field_row(
                if self.kind_is_fir() {
                    "Ordine (coefficienti − 1)"
                } else {
                    "Ordine (numero di poli)"
                },
                &self.order,
                ok,
                "",
                |s| m(Msg::Order(s)),
            ));
            col = col.push(
                text("Abbassa l'ordine e guarda la curva entrare nelle zone rosse.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
        }
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let seg = |label: &'static str, v: View| -> Element<'static, Message> {
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .padding([4, 10])
                .style(theme::tab(self.view == v))
                .on_press(m(Msg::View(v)))
                .into()
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Wave, 16.0, icons::Tone::Accent),
            text("Risposta del filtro")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal().width(8),
            row![
                seg("Modulo", View::Magnitude),
                seg("Fase", View::Phase),
                seg("Ritardo di gruppo", View::Delay)
            ]
            .spacing(2),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Filtri digitali",
                icons::Tone::Normal,
                Some(Message::ShowSheet("filtri-digitali")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let pad = |e: Element<'static, Message>| -> Element<'static, Message> {
            container(e)
                .padding(iced::Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 12.0,
                    left: 12.0,
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        };
        let body: Element<'_, Message> = match (self.design(), self.fs()) {
            (Some((spec, d)), Some(fs)) => {
                let main = crate::export::chart(
                    self.main_chart(spec, d, fs),
                    "filtro-risposta",
                    Length::Fill,
                    Length::Fill,
                );
                let z = d.filter.zpk();
                let mut zp = ZPlane::new(z.zeros.clone(), z.poles.clone(), fs);
                zp.header = format!("Piano z · {} zeri, {} poli", z.zeros.len(), z.poles.len());
                zp.roc = (!d.filter.is_fir()).then(|| z.max_pole_radius());
                let n_imp = match &d.filter {
                    Filter::Fir(h) => h.len(),
                    Filter::Iir { .. } => 120,
                };
                let imp = d.filter.impulse(n_imp);
                let mut ic = Chart::new((0.0, n_imp as f64 - 1.0), (-1.0, 1.0));
                ic.series.push(Series::stem(
                    "",
                    theme::CHANNELS[0],
                    imp.iter()
                        .enumerate()
                        .map(|(k, v)| (k as f64, *v))
                        .collect(),
                ));
                ic = ic.fit_y();
                ic.header = if d.filter.is_fir() {
                    "Risposta all'impulso = i coefficienti h[n]".into()
                } else {
                    "Risposta all'impulso h[n] (infinita)".into()
                };
                ic.x_fmt = |v| format!("{}", v.round());
                column![
                    container(pad(main)).height(Length::FillPortion(3)),
                    container(
                        row![
                            container(crate::export::chart(
                                zp,
                                "filtro-piano-z",
                                Length::Fill,
                                Length::Fill
                            ))
                            .width(Length::FillPortion(2)),
                            container(crate::export::chart(
                                ic,
                                "filtro-risposta-impulsiva",
                                Length::Fill,
                                Length::Fill
                            ))
                            .width(Length::FillPortion(3)),
                        ]
                        .spacing(12)
                    )
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 12.0,
                        left: 12.0,
                    })
                    .height(Length::FillPortion(2)),
                ]
                .into()
            }
            _ => container(
                text(match &self.result {
                    Some((_, Err(e))) => e.clone(),
                    _ => "Completa le specifiche a sinistra.".into(),
                })
                .size(theme::TEXT_MD)
                .style(theme::text_secondary),
            )
            .center(Length::Fill)
            .into(),
        };
        column![container(toolbar).padding([8, 12]), body].into()
    }

    fn main_chart(&self, spec: &Spec, d: &Design, fs: f64) -> Chart {
        let n = 1200;
        let freqs: Vec<f64> = (0..=n).map(|k| 0.5 * k as f64 / n as f64).collect();
        let color = theme::CHANNELS[1];
        let mut c = Chart::new((0.0, fs / 2.0), (-1.0, 1.0));
        c.x_fmt = hz;
        match self.view {
            View::Magnitude => {
                let pts: Vec<(f64, f64)> = freqs
                    .iter()
                    .map(|f| (f * fs, db(d.filter.response(*f).abs())))
                    .collect();
                c.series.push(Series::line("|H|", color, pts));
                let lo = -(spec.atten + 30.0).max(40.0);
                c.y_range = (lo, 6.0);
                c.y_fmt = |v| format!("{} dB", v.round());
                // La maschera: in banda passante la curva deve stare nella fascia verde
                // (tra −Rp e 0 dB), in banda oscura sotto la zona rossa.
                let red = Color::from_rgba(0.97, 0.36, 0.36, 0.18);
                let green = Color::from_rgba(0.29, 0.87, 0.5, 0.22);
                for (a, b, pass) in design::bands(spec) {
                    if pass {
                        c.regions.push(Region {
                            x: (a * fs, b * fs),
                            y: (-spec.ripple.max(0.3), 0.0),
                            color: green,
                        });
                    } else {
                        c.regions.push(Region {
                            x: (a * fs, b * fs),
                            y: (-spec.atten, f64::INFINITY),
                            color: red,
                        });
                    }
                }
                c.header = format!(
                    "Modulo in dB · in banda passante entro −{} dB (verde), in banda oscura sotto −{} dB (rosso)",
                    num(spec.ripple, 1),
                    num(spec.atten, 0)
                );
            }
            View::Phase => {
                let ph = unwrap_phase(freqs.iter().map(|f| d.filter.response(*f).arg()));
                let pts: Vec<(f64, f64)> = freqs
                    .iter()
                    .zip(ph)
                    .map(|(f, p)| (f * fs, p.to_degrees()))
                    .collect();
                c.series.push(Series::line("fase", color, pts));
                c = c.fit_y();
                c.y_fmt = |v| format!("{}°", v.round());
                c.header = if d.filter.is_fir() {
                    "Fase srotolata · un FIR simmetrico ha fase lineare (una retta, salti a parte)"
                        .into()
                } else {
                    "Fase srotolata · un IIR non ha fase lineare".into()
                };
            }
            View::Delay => {
                let pts: Vec<(f64, f64)> = freqs
                    .iter()
                    .map(|f| {
                        let g = d.filter.group_delay(*f);
                        let a = d.filter.response(*f).abs();
                        // Dove il modulo è quasi nullo il ritardo non ha senso.
                        (f * fs, if a > 1e-3 { g } else { f64::NAN })
                    })
                    .collect();
                // Taglia i picchi enormi vicino agli zeri.
                let mut vals: Vec<f64> =
                    pts.iter().map(|p| p.1).filter(|v| v.is_finite()).collect();
                vals.sort_by(f64::total_cmp);
                let hi = vals.get(vals.len() * 98 / 100).copied().unwrap_or(1.0);
                let lo = vals.first().copied().unwrap_or(0.0);
                c.series.push(Series::line("τ", color, pts));
                c.y_range = (lo.min(0.0), (hi * 1.15).max(1.0));
                c.y_fmt = |v| format!("{} camp.", super::num_short(v));
                c.header = format!(
                    "Ritardo di gruppo in campioni (1 campione = {})",
                    format_si(1.0 / fs, "s")
                );
            }
        }
        for (a, b, _) in design::bands(spec) {
            for f in [a, b] {
                if f > 0.0 && f < 0.5 {
                    c.markers.push(Marker {
                        x: f * fs,
                        label: String::new(),
                        color: Color::from_rgba(0.98, 0.8, 0.08, 0.5),
                    });
                }
            }
        }
        c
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
        let (Some((spec, d)), Some(fs)) = (self.design(), self.fs()) else {
            col = col.push(
                text(match &self.result {
                    Some((_, Err(e))) => e.clone(),
                    _ => "Alcuni campi non sono validi: correggi quelli in rosso.".into(),
                })
                .size(theme::TEXT_SM)
                .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let q = design::measure(&d.filter, spec);

        let mut k = column![title(format!("{}", self.kind))].spacing(5);
        match &d.filter {
            Filter::Fir(h) => {
                k = k.push(kv("Coefficienti", format!("{}", h.len())));
                k = k.push(kv("Ordine", format!("{}", d.order)));
                let delay = (h.len() as f64 - 1.0) / 2.0;
                k = k.push(kv(
                    "Ritardo (fase lineare)",
                    format!("{} camp. = {}", num(delay, 1), format_si(delay / fs, "s")),
                ));
            }
            Filter::Iir { zpk, sos } => {
                k = k.push(kv("Ordine", format!("{}", d.order)));
                k = k.push(kv("Sezioni biquad", format!("{}", sos.len())));
                let f_ref = match spec.response {
                    Response::LowPass | Response::BandStop => 0.0,
                    Response::HighPass => 0.49,
                    Response::BandPass => 0.5 * (spec.pass.0 + spec.pass.1),
                };
                let g = d.filter.group_delay(f_ref);
                k = k.push(kv(
                    "Ritardo in banda",
                    format!("{} camp. = {}", num(g, 1), format_si(g / fs, "s")),
                ));
                k = k.push(kv(
                    "Polo più esterno",
                    format!("|p| = {}", num(zpk.max_pole_radius(), 4)),
                ));
            }
        }
        k = k.push(kv(
            "Moltiplicazioni a campione",
            format!("{}", d.filter.multiplies()),
        ));
        if let Some(b) = d.beta {
            k = k.push(kv("β di Kaiser", num(b, 2)));
        }
        if let Some(delta) = d.delta {
            k = k.push(kv(
                "Errore massimo δ",
                format!("{} ({} dB)", num(delta, 5), num(db(delta), 1)),
            ));
        }
        col = col.push(card(k));

        let mut k = column![title("Verifica".into())].spacing(8);
        k = k.push(check_row(
            q.ripple <= spec.ripple * 1.001 + 1e-6,
            format!("Ondulazione {} dB", num(q.ripple, 3)),
            format!(
                "ammessa fino a {} dB in banda passante",
                num(spec.ripple, 2)
            ),
        ));
        k = k.push(check_row(
            q.atten >= spec.atten * 0.999,
            format!("Attenuazione {} dB", num(q.atten, 1)),
            format!("richiesta almeno {} dB in banda oscura", num(spec.atten, 0)),
        ));
        if let Filter::Iir { zpk, .. } = &d.filter {
            k = k.push(check_row(
                zpk.is_stable(),
                if zpk.is_stable() {
                    "Stabile".into()
                } else {
                    "Instabile".into()
                },
                "tutti i poli dentro la circonferenza unitaria".into(),
            ));
        }
        col = col.push(card(k));

        // Confronto tra i metodi: l'ordine minimo per la stessa specifica.
        let mut k = column![title("Stessa specifica, altri metodi".into())].spacing(5);
        let (dp, ds) = design::deviations(spec);
        let df = design::transition(spec);
        let a = spec.atten.max(-db(dp));
        let kai = kaiser_length(a, df);
        let pm = ((-10.0 * (dp * ds).log10() - 13.0) / (14.6 * df)).ceil() as usize + 1;
        k = k.push(kv("FIR Kaiser", format!("≈ {kai} coeff.")));
        k = k.push(kv("FIR Parks-McClellan", format!("≈ {pm} coeff.")));
        let band = if spec.response.is_band() { 2 } else { 1 };
        for f in Family::ALL {
            k = k.push(kv(
                &format!("IIR {f}"),
                format!("ordine {}", iir::min_order(f, spec) * band),
            ));
        }
        k = k.push(
            text("Un IIR costa molte meno moltiplicazioni, ma solo il FIR ha fase lineare ed è sempre stabile.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        // Il codice per il microcontrollore.
        let mut k = column![title("Codice C".into())].spacing(8);
        if d.filter.is_fir() {
            k = k.push(
                checkbox(self.q15)
                    .label("Virgola fissa Q15 (int16_t)")
                    .on_toggle(|b| m(Msg::Q15(b)))
                    .text_size(theme::TEXT_SM),
            );
        }
        k = k.push(
            text(if d.filter.is_fir() {
                "Coefficienti e una funzione step() con il buffer circolare."
            } else {
                "Sezioni biquad in forma diretta II trasposta: la cascata è molto più robusta del polinomio intero."
            })
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        k = k.push(
            row![
                button(text("Copia").size(theme::TEXT_SM))
                    .padding([5, 12])
                    .style(theme::primary)
                    .on_press(m(Msg::Copy)),
                button(text("Salva .h…").size(theme::TEXT_SM))
                    .padding([5, 12])
                    .style(theme::secondary)
                    .on_press(m(Msg::Save)),
            ]
            .spacing(8),
        );
        if let Some(n) = &self.note {
            k = k.push(
                text(n.clone())
                    .size(theme::TEXT_XS)
                    .style(theme::text_accent),
            );
        }
        let preview: Vec<String> = match &d.filter {
            Filter::Fir(h) => h
                .iter()
                .take(6)
                .enumerate()
                .map(|(i, v)| format!("h[{i}] = {v:+.6}"))
                .collect(),
            Filter::Iir { sos, .. } => sos
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, s)| {
                    format!(
                        "#{i} b {:+.3e} {:+.3e} {:+.3e}\n   a 1 {:+.4} {:+.4}",
                        s.b[0], s.b[1], s.b[2], s.a[1], s.a[2]
                    )
                })
                .collect(),
        };
        k = k.push(
            text(preview.join("\n") + "\n…")
                .size(theme::TEXT_XS)
                .font(theme::MONO)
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
    fn gli_esempi_rispettano_le_specifiche() {
        for e in EXAMPLES {
            let mut s = FiltersState::default();
            s.apply(&e);
            let (spec, d) = s
                .design()
                .unwrap_or_else(|| panic!("{}: nessun progetto", e.label));
            let q = design::measure(&d.filter, spec);
            assert!(
                q.ripple <= spec.ripple * 1.001 + 1e-6,
                "{}: {}",
                e.label,
                q.ripple
            );
            assert!(q.atten >= spec.atten * 0.999, "{}: {}", e.label, q.atten);
            assert!(s.c_text().is_some());
        }
    }
}
