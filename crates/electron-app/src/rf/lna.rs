//! Progetto di un amplificatore a basso rumore (LNA) dai parametri S di un transistor:
//! stabilità, guadagno, cifra di rumore, cerchi sulla carta di Smith e reti d'ingresso e
//! d'uscita.

use iced::widget::{
    button, checkbox, column, container, pick_list, row, space, text, text_input, Column,
};
use iced::{Alignment, Color, Element, Length, Task};

use electron_core::units::format_si;
use electron_rf::matching::{self, LMatch};
use electron_rf::network::{Load, Network};
use electron_rf::twoport::{db, Noise, SParams, TwoPortData};
use electron_rf::{smith, touchstone, Complex};

use super::circuit;
use super::smith_chart::{complex_si, Marker, OverlayCircle, SmithChart};
use super::{positive, thin};
use crate::{icons, plot, theme, widgets, Message};

const EXAMPLE: &str = include_str!("../../assets/rf/transistor-didattico.s2p");

/// Colori sulla carta dell'LNA.
const GS_COLOR: Color = Color::from_rgb(0.984, 0.573, 0.235);
const GL_COLOR: Color = Color::from_rgb(0.29, 0.871, 0.502);
const NOISE_COLOR: Color = Color::from_rgb(0.753, 0.518, 0.988);
const GAIN_COLOR: Color = Color::from_rgb(0.357, 0.616, 1.0);
const STAB_COLOR: Color = Color::from_rgb(0.973, 0.443, 0.443);
const OPT_COLOR: Color = Color::from_rgb(0.98, 0.8, 0.08);

/// Su quale piano si lavora: la sorgente vista dal transistor (Γs) o il carico (ΓL).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plane {
    Source,
    Load,
}

/// Come si scelgono Γs e ΓL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Γs = Γopt (rumore minimo), uscita adattata in modo coniugato.
    MinNoise,
    /// Adattamento coniugato simultaneo: guadagno massimo (solo se K > 1).
    MaxGain,
    /// Γs e ΓL scelti a mano con un clic sulla carta.
    Manual,
}

impl Mode {
    const ALL: [Mode; 3] = [Mode::MinNoise, Mode::MaxGain, Mode::Manual];
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Mode::MinNoise => "Rumore minimo",
            Mode::MaxGain => "Guadagno massimo",
            Mode::Manual => "A mano (clic sulla carta)",
        })
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Freq(String),
    Plane(Plane),
    Mode(Mode),
    Pick(f64, f64),
    Noise(bool),
    Gain(bool),
    Stability(bool),
    Open,
    Opened(Option<(String, String)>),
    Example,
}

pub struct LnaState {
    device: TwoPortData,
    name: String,
    freq: String,
    plane: Plane,
    mode: Mode,
    /// Γs e ΓL scelti a mano.
    gs: Complex,
    gl: Complex,
    show_noise: bool,
    show_gain: bool,
    show_stability: bool,
    error: Option<String>,
}

impl Default for LnaState {
    fn default() -> Self {
        LnaState {
            device: touchstone::parse_s2p(EXAMPLE).expect("l'esempio è valido"),
            name: "Transistor didattico (dati di esempio)".into(),
            freq: "2.44G".into(),
            plane: Plane::Source,
            mode: Mode::MinNoise,
            gs: Complex::ZERO,
            gl: Complex::ZERO,
            show_noise: true,
            show_gain: true,
            show_stability: true,
            error: None,
        }
    }
}

/// Il punto di lavoro calcolato a una frequenza.
struct Design {
    f: f64,
    s: SParams,
    noise: Option<Noise>,
    gs: Complex,
    gl: Complex,
    /// Avviso sulla scelta (per esempio K < 1 con "guadagno massimo").
    note: Option<String>,
}

impl LnaState {
    fn design(&self) -> Option<Design> {
        let f = positive(&self.freq)?;
        let s = self.device.s_at(f)?;
        let noise = self.device.noise_at(f);
        let mut note = None;
        let (gs, gl) = match self.mode {
            Mode::Manual => (self.gs, self.gl),
            Mode::MaxGain => match s.simultaneous_match() {
                Some(m) => m,
                None => {
                    note = Some(
                        "K < 1: l'adattamento coniugato simultaneo non esiste (il transistor \
                         potrebbe oscillare). Si usa il rumore minimo; per avere più guadagno \
                         scegli Γs e ΓL a mano lontano dalle zone rosse."
                            .to_string(),
                    );
                    let gs = noise.map_or(Complex::ZERO, |n| n.gamma_opt);
                    (gs, s.gamma_out(gs).conj())
                }
            },
            Mode::MinNoise => {
                let gs = match noise {
                    Some(n) => n.gamma_opt,
                    None => {
                        note = Some(
                            "Il file non ha i parametri di rumore: si usa Γs = 0 (50 Ω).".into(),
                        );
                        Complex::ZERO
                    }
                };
                (gs, s.gamma_out(gs).conj())
            }
        };
        Some(Design {
            f,
            s,
            noise,
            gs,
            gl,
            note,
        })
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Freq(s) => self.freq = s,
            Msg::Plane(p) => self.plane = p,
            Msg::Mode(m) => {
                // Passando a mano si parte dai valori attuali.
                if m == Mode::Manual {
                    if let Some(d) = self.design() {
                        self.gs = d.gs;
                        self.gl = d.gl;
                    }
                }
                self.mode = m;
            }
            Msg::Pick(re, im) => {
                if let Some(d) = self.design() {
                    self.gs = d.gs;
                    self.gl = d.gl;
                }
                self.mode = Mode::Manual;
                match self.plane {
                    Plane::Source => self.gs = Complex::new(re, im),
                    Plane::Load => self.gl = Complex::new(re, im),
                }
            }
            Msg::Noise(b) => self.show_noise = b,
            Msg::Gain(b) => self.show_gain = b,
            Msg::Stability(b) => self.show_stability = b,
            Msg::Open => {
                return Task::perform(
                    async {
                        let handle = rfd::AsyncFileDialog::new()
                            .add_filter("Parametri S (Touchstone)", &["s2p", "S2P"])
                            .pick_file()
                            .await?;
                        let path = handle.path().to_path_buf();
                        let text = std::fs::read_to_string(&path).ok()?;
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        Some((name, text))
                    },
                    |r| Message::Rf(super::Msg::Lna(Msg::Opened(r))),
                );
            }
            Msg::Opened(None) => {}
            Msg::Opened(Some((name, text))) => match touchstone::parse_s2p(&text) {
                Ok(d) => {
                    if (d.z0 - 50.0).abs() > 1e-9 {
                        self.error = Some(format!(
                            "Attenzione: il file è riferito a {} Ω, mentre qui si usano 50 Ω.",
                            d.z0
                        ));
                    } else {
                        self.error = None;
                    }
                    // Se la frequenza è fuori dal file, si va al centro dell'intervallo.
                    if let (Some((lo, hi)), Some(f)) = (d.span(), positive(&self.freq)) {
                        if f < lo || f > hi {
                            self.freq = super::field((lo * hi).sqrt());
                        }
                    }
                    self.device = d;
                    self.name = name;
                    self.mode = Mode::MinNoise;
                }
                Err(e) => self.error = Some(format!("Non riesco a leggere {name}: {e}")),
            },
            Msg::Example => {
                *self = LnaState {
                    show_noise: self.show_noise,
                    show_gain: self.show_gain,
                    show_stability: self.show_stability,
                    ..LnaState::default()
                };
            }
        }
        Task::none()
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let lna = |m: Msg| Message::Rf(super::Msg::Lna(m));
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Transistor"));
        col = col.push(
            container(
                column![
                    text(&self.name)
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM),
                    text(match self.device.span() {
                        Some((lo, hi)) => format!(
                            "{} frequenze da {} a {}{}",
                            self.device.s.len(),
                            format_si(lo, "Hz"),
                            format_si(hi, "Hz"),
                            if self.device.noise.is_empty() {
                                ", senza dati di rumore"
                            } else {
                                ", con i dati di rumore"
                            }
                        ),
                        None => String::new(),
                    })
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
                ]
                .spacing(2),
            )
            .padding([8, 10])
            .width(Length::Fill)
            .style(theme::card),
        );
        col = col.push(
            row![
                widgets::labeled_button(
                    icons::Glyph::Open,
                    "Apri .s2p…",
                    icons::Tone::Normal,
                    Some(lna(Msg::Open)),
                    theme::secondary,
                ),
                button(text("Esempio").size(theme::TEXT_SM))
                    .padding([6, 10])
                    .style(theme::ghost)
                    .on_press(lna(Msg::Example)),
            ]
            .spacing(6),
        );
        col = col.push(
            text(
                "I costruttori danno i file .s2p sul sito, per ogni polarizzazione: per \
                 esempio Infineon BFP740 o BFR840 per i 2,4 GHz.",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        if let Some(e) = &self.error {
            col = col.push(text(e).size(theme::TEXT_SM).style(theme::text_danger));
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Progetto"));
        col = col.push(
            row![
                text("Frequenza")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(78),
                text_input("2.44G", &self.freq)
                    .on_input(move |s| lna(Msg::Freq(s)))
                    .style(theme::input(positive(&self.freq).is_some()))
                    .padding([5, 8])
                    .size(theme::TEXT_MD)
                    .font(theme::MONO)
                    .width(Length::Fill),
                text("Hz")
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted)
                    .width(22),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        col = col.push(
            row![
                text("Obiettivo")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(78),
                pick_list(Mode::ALL, Some(self.mode), move |m| lna(Msg::Mode(m)))
                    .width(Length::Fill)
                    .padding([5, 8])
                    .text_size(theme::TEXT_SM),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Carta"));
        let plane_tab = |label: &'static str, p: Plane| {
            button(
                text(label)
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(theme::tab(self.plane == p))
            .on_press(lna(Msg::Plane(p)))
        };
        col = col.push(super::segmented(vec![
            plane_tab("Sorgente Γs", Plane::Source).into(),
            plane_tab("Carico ΓL", Plane::Load).into(),
        ]));
        col = col.push(
            text(match self.plane {
                Plane::Source => {
                    "Γs è quello che il transistor vede guardando verso l'antenna, attraverso \
                     la rete d'ingresso."
                }
                Plane::Load => {
                    "ΓL è quello che il transistor vede guardando verso l'uscita, attraverso \
                     la rete d'uscita."
                }
            })
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(
            checkbox(self.show_noise)
                .label("cerchi di rumore (sorgente)")
                .on_toggle(move |b| lna(Msg::Noise(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.show_gain)
                .label("cerchi di guadagno")
                .on_toggle(move |b| lna(Msg::Gain(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.show_stability)
                .label("cerchi e zone di instabilità")
                .on_toggle(move |b| lna(Msg::Stability(b)))
                .text_size(theme::TEXT_SM),
        );

        if let Some(d) = self.design() {
            col = col.push(space::vertical().height(6));
            col = col.push(widgets::section("Reti di adattamento"));
            col = col.push(self.view_network(
                "Ingresso: dall'antenna (50 Ω) al transistor",
                d.gs,
                d.f,
            ));
            col = col.push(self.view_network("Uscita: dal transistor al carico (50 Ω)", d.gl, d.f));
            col = col.push(
                text(
                    "Gli elementi sono elencati dal transistor verso i 50 Ω. Servono anche la \
                     polarizzazione (con un'induttanza di blocco) e i condensatori di \
                     disaccoppiamento, che qui non sono disegnati.",
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
        }
        col.into()
    }

    /// La rete a L che fa vedere `g` al transistor partendo da 50 Ω.
    fn view_network(&self, title: &'static str, g: Complex, f: f64) -> Element<'_, Message> {
        let z = smith::impedance(g, 50.0);
        let best = best_match(g, f);
        let best = best.as_ref();
        let mut c = column![
            text(title).size(theme::TEXT_SM).font(theme::SANS_MEDIUM),
            text(format!("deve mostrare {}", complex_si(z, "Ω")))
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        ]
        .spacing(3);
        match best {
            Some(s) if s.elements.is_empty() => {
                c = c.push(text("Basta un collegamento diretto.").size(theme::TEXT_SM));
            }
            Some(s) => {
                let std = matching::to_standard(&s.elements);
                for (e, st) in s.elements.iter().zip(&std) {
                    c = c.push(
                        row![
                            text(e.kind.label())
                                .size(theme::TEXT_SM)
                                .style(theme::text_secondary)
                                .width(Length::Fill),
                            text(format_si(e.value, e.kind.unit()))
                                .size(theme::TEXT_SM)
                                .font(theme::MONO),
                            text(format!("→ {}", format_si(st.value, st.kind.unit())))
                                .size(theme::TEXT_SM)
                                .font(theme::MONO)
                                .style(theme::text_accent),
                        ]
                        .spacing(8),
                    );
                }
                c = c.push(
                    text(format!("{} · Q {:.1}", s.character(), s.q))
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
            }
            None => {
                c = c.push(
                    text("Punto sul bordo della carta: non si raggiunge senza perdite.")
                        .size(theme::TEXT_SM)
                        .style(theme::text_danger),
                );
            }
        }
        container(c)
            .padding([8, 10])
            .width(Length::Fill)
            .style(theme::card)
            .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let mut chart = SmithChart::new(50.0, |re, im| {
            Message::Rf(super::Msg::Lna(Msg::Pick(re, im)))
        });
        chart.hint =
            "Passa sopra la carta per leggere i valori.\nClic per scegliere il punto a mano.";
        if let Some(d) = self.design() {
            match self.plane {
                Plane::Source => {
                    if self.show_stability {
                        let st = d.s.input_stability();
                        chart.unstable = Some(st);
                        chart.circles.push(OverlayCircle {
                            center: st.circle.center,
                            radius: st.circle.radius,
                            color: STAB_COLOR,
                            dashed: false,
                            label: String::new(),
                        });
                    }
                    if self.show_noise {
                        if let Some(n) = d.noise {
                            for step in [0.25, 0.5, 1.0, 2.0] {
                                let nf = n.nf_min_db + step;
                                if let Some(c) = n.circle(nf) {
                                    chart.circles.push(OverlayCircle {
                                        center: c.center,
                                        radius: c.radius,
                                        color: NOISE_COLOR,
                                        dashed: false,
                                        label: format!("NF {nf:.2} dB"),
                                    });
                                }
                            }
                            if (n.gamma_opt - d.gs).abs() > 0.02 {
                                chart.markers.push(Marker {
                                    at: n.gamma_opt,
                                    color: OPT_COLOR,
                                    label: "Γopt".into(),
                                });
                            }
                        }
                    }
                    if self.show_gain {
                        for c in gain_levels(&d.s) {
                            if let Some(circ) = d.s.available_gain_circle(10f64.powf(c / 10.0)) {
                                chart.circles.push(OverlayCircle {
                                    center: circ.center,
                                    radius: circ.radius,
                                    color: GAIN_COLOR,
                                    dashed: true,
                                    label: format!("Ga {c:.0} dB"),
                                });
                            }
                        }
                    }
                    let on_opt = d.noise.is_some_and(|n| (n.gamma_opt - d.gs).abs() <= 0.02);
                    chart.markers.push(Marker {
                        at: d.gs,
                        color: GS_COLOR,
                        label: if on_opt { "Γs = Γopt" } else { "Γs" }.into(),
                    });
                }
                Plane::Load => {
                    if self.show_stability {
                        let st = d.s.output_stability();
                        chart.unstable = Some(st);
                        chart.circles.push(OverlayCircle {
                            center: st.circle.center,
                            radius: st.circle.radius,
                            color: STAB_COLOR,
                            dashed: false,
                            label: String::new(),
                        });
                    }
                    if self.show_gain {
                        for c in gain_levels(&d.s) {
                            if let Some(circ) = d.s.power_gain_circle(10f64.powf(c / 10.0)) {
                                chart.circles.push(OverlayCircle {
                                    center: circ.center,
                                    radius: circ.radius,
                                    color: GAIN_COLOR,
                                    dashed: true,
                                    label: format!("Gp {c:.0} dB"),
                                });
                            }
                        }
                    }
                    chart.markers.push(Marker {
                        at: d.gl,
                        color: GL_COLOR,
                        label: "ΓL".into(),
                    });
                }
            }
            chart.legend = match self.plane {
                Plane::Source => vec![
                    (GS_COLOR, "Γs scelto", true),
                    (OPT_COLOR, "Γopt (rumore minimo)", true),
                    (NOISE_COLOR, "cifra di rumore", false),
                    (GAIN_COLOR, "guadagno disponibile", false),
                    (STAB_COLOR, "instabile", false),
                ],
                Plane::Load => vec![
                    (GL_COLOR, "ΓL scelto", true),
                    (GAIN_COLOR, "guadagno operativo", false),
                    (STAB_COLOR, "instabile", false),
                ],
            };
        }
        let toolbar = row![
            icons::icon(icons::Glyph::Smith, 16.0, icons::Tone::Accent),
            text(match self.plane {
                Plane::Source => "Piano della sorgente (Γs)",
                Plane::Load => "Piano del carico (ΓL)",
            })
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Teoria dell'LNA",
                icons::Tone::Normal,
                Some(Message::ShowSheet("lna")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        // Guadagni, K e NFmin in frequenza su tutto il file.
        let mut fchart = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "Hz",
            y_unit: "dB",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: "Nessun dato.".into(),
        };
        if let Some((lo, hi)) = self.device.span() {
            let n = 121;
            let fs: Vec<f64> = (0..n)
                .map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
                .collect();
            let ss: Vec<SParams> = fs.iter().filter_map(|&f| self.device.s_at(f)).collect();
            fchart.x = fs.clone();
            fchart.series.push(plot::Series {
                label: "MAG/MSG".into(),
                values: ss.iter().map(|s| db(s.max_gain().0)).collect(),
                color: GAIN_COLOR,
                right_axis: false,
                dashed: false,
            });
            fchart.series.push(plot::Series {
                label: "|S21|²".into(),
                values: ss.iter().map(|s| db(s.s21.norm_sqr())).collect(),
                color: theme::CHANNELS[1],
                right_axis: false,
                dashed: false,
            });
            if !self.device.noise.is_empty() {
                fchart.series.push(plot::Series {
                    label: "NFmin".into(),
                    values: fs
                        .iter()
                        .map(|&f| self.device.noise_at(f).map_or(f64::NAN, |n| n.nf_min_db))
                        .collect(),
                    color: NOISE_COLOR,
                    right_axis: false,
                    dashed: false,
                });
            }
            fchart.series.push(plot::Series {
                label: "K".into(),
                values: ss.iter().map(|s| s.k()).collect(),
                color: STAB_COLOR,
                right_axis: true,
                dashed: true,
            });
            let unstable: Vec<f64> = fs
                .iter()
                .zip(&ss)
                .filter(|(_, s)| !s.unconditionally_stable())
                .map(|(f, _)| *f)
                .collect();
            fchart.header = match (unstable.first(), unstable.last()) {
                (Some(a), Some(b)) => {
                    format!("K < 1 da {} a {}", format_si(*a, "Hz"), format_si(*b, "Hz"))
                }
                _ => "Stabile su tutte le frequenze".into(),
            };
        }
        let diagram = self.design().map(|d| amplifier_diagram(&d, &self.name));
        let mut col = column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                chart,
                "lna-carta-di-smith",
                Length::Fill,
                Length::Fill
            ))
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 12.0
            })
            .height(Length::Fill),
        ];
        if let Some(dg) = diagram {
            col = col.push(widgets::hrule());
            col = col.push(
                container(crate::export::chart(
                    dg,
                    "lna-schema",
                    Length::Fill,
                    circuit::HEIGHT,
                ))
                .padding([6, 12])
                .style(theme::panel),
            );
        }
        col.push(widgets::hrule())
            .push(
                container(crate::export::chart(
                    fchart,
                    "lna-guadagno",
                    Length::Fill,
                    190,
                ))
                .padding([8, 12])
                .style(theme::panel),
            )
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
        let Some(d) = self.design() else {
            col = col.push(
                text("Scrivi una frequenza valida.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let kv = |k: &str, v: String| -> Element<'static, Message> {
            row![
                text(k.to_string())
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                text(v).size(theme::TEXT_SM).font(theme::MONO),
            ]
            .spacing(8)
            .into()
        };
        let title = |s: String| text(s).size(theme::TEXT_MD).font(theme::SANS_SEMIBOLD);

        // Stabilità.
        let s = d.s;
        let stable = s.unconditionally_stable();
        let gs_ok = s.input_stability().is_stable(d.gs) && d.gs.abs() < 1.0;
        let gl_ok = s.output_stability().is_stable(d.gl) && d.gl.abs() < 1.0;
        let gin = s.gamma_in(d.gl);
        let gout = s.gamma_out(d.gs);
        let osc = gin.abs() >= 1.0 || gout.abs() >= 1.0;
        let mut card = column![
            title(format!("Stabilità a {}", format_si(d.f, "Hz"))),
            kv("K (Rollett)", format!("{:.3}", s.k())),
            kv("|Δ|", format!("{:.3}", s.delta().abs())),
            kv("μ", format!("{:.3}", s.mu())),
        ]
        .spacing(5);
        card = card.push(
            text(if stable {
                "Incondizionatamente stabile: nessuna sorgente o carico passivo lo fa oscillare."
            } else {
                "Potenzialmente instabile: alcune sorgenti o carichi (le zone rosse) lo fanno \
                 oscillare."
            })
            .size(theme::TEXT_SM)
            .style(if stable {
                theme::text_accent
            } else {
                theme::text_secondary
            }),
        );
        if !gs_ok || !gl_ok || osc {
            card = card.push(
                text("Il punto scelto è in una zona instabile: l'amplificatore oscillerebbe.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
        }
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        // Guadagno e rumore.
        let (gmax, is_mag) = s.max_gain();
        let gt = s.transducer_gain(d.gs, d.gl);
        let mut card = column![
            title("Guadagno e rumore".into()),
            kv("Guadagno (trasduttore)", format!("{:.1} dB", db(gt))),
            kv(
                if is_mag { "MAG" } else { "MSG" },
                format!("{:.1} dB", db(gmax))
            ),
            kv(
                "|S21|² (senza reti)",
                format!("{:.1} dB", db(s.s21.norm_sqr()))
            ),
        ]
        .spacing(5);
        match d.noise {
            Some(n) => {
                card = card.push(kv(
                    "Cifra di rumore",
                    format!("{:.2} dB", n.figure_db(d.gs)),
                ));
                card = card.push(kv("NFmin", format!("{:.2} dB", n.nf_min_db)));
            }
            None => {
                card = card.push(
                    text("Senza dati di rumore nel file.")
                        .size(theme::TEXT_SM)
                        .style(theme::text_muted),
                );
            }
        }
        if let Some(note) = &d.note {
            card = card.push(
                text(note.clone())
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
            );
        }
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        // Adattamento alle porte.
        let mismatch = |g_port: Complex, g_net: Complex| {
            // Il Γ "visto" tra la rete e il transistor: (Γport − Γnet*) / (1 − Γport·Γnet).
            ((g_port - g_net.conj()) / (Complex::ONE - g_port * g_net)).abs()
        };
        let m_in = mismatch(gin, d.gs);
        let m_out = mismatch(gout, d.gl);
        let card = column![
            title("Porte".into()),
            kv(
                "Γs",
                format!("{:.3} ∠ {:.1}°", d.gs.abs(), d.gs.arg().to_degrees())
            ),
            kv(
                "ΓL",
                format!("{:.3} ∠ {:.1}°", d.gl.abs(), d.gl.arg().to_degrees())
            ),
            kv("VSWR d'ingresso", format!("{:.2}", smith::vswr(m_in))),
            kv("VSWR d'uscita", format!("{:.2}", smith::vswr(m_out))),
            text(
                "Con il rumore minimo l'ingresso di solito non è adattato (VSWR > 1): è il \
                 prezzo da pagare, e si vede sulla carta come distanza tra Γopt e Γin*."
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        ]
        .spacing(5);
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        // I parametri S alla frequenza.
        let sp = |z: Complex| format!("{:.3} ∠ {:.0}°", z.abs(), z.arg().to_degrees());
        let card = column![
            title("Parametri S".into()),
            kv("S11", sp(s.s11)),
            kv("S21", sp(s.s21)),
            kv("S12", sp(s.s12)),
            kv("S22", sp(s.s22)),
        ]
        .spacing(5);
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );
        thin(iced::widget::scrollable(col)).into()
    }
}

/// Livelli dei cerchi di guadagno: sotto il massimo (o l'MSG), a passi di 1 dB.
/// La rete a L che, con 50 Ω da una parte, fa vedere Γ = `g` dall'altra. Gli elementi
/// sono in ordine dal lato del transistor verso i 50 Ω.
///
/// Tra le soluzioni si sceglie quella che con i valori di commercio si avvicina di più; a
/// pari merito la passa-basso, che attenua anche le armoniche.
fn best_match(g: Complex, f: f64) -> Option<LMatch> {
    let z0 = 50.0;
    let z = smith::impedance(g, z0);
    // Una rete che porta Z* a 50 Ω, guardata dall'altra parte, mostra Z.
    let sols: Vec<LMatch> = matching::l_match(z.conj(), z0, f);
    let base = Network {
        load: Load { r: z.re, x: -z.im },
        elements: Vec::new(),
        z0,
        f0: f,
    };
    let score = |s: &LMatch| {
        let g = matching::achieved_gamma(&base, &matching::to_standard(&s.elements));
        g + if s.character() == "passa-basso" {
            0.0
        } else {
            0.01
        }
    };
    sols.into_iter()
        .min_by(|a, b| score(a).total_cmp(&score(b)))
}

/// Lo schema dell'amplificatore: antenna, rete d'ingresso, transistor, rete d'uscita e
/// carico, con i valori di commercio e Γs, ΓL ai morsetti del transistor.
fn amplifier_diagram(d: &Design, name: &str) -> circuit::Diagram {
    let mut names = circuit::Names::default();
    let mut parts = Vec::new();
    let mut notes = vec![None];
    let input = best_match(d.gs, d.f);
    let output = best_match(d.gl, d.f);
    // Ingresso: dall'antenna al transistor, cioè al contrario dell'elenco.
    if let Some(m) = &input {
        let std = matching::to_standard(&m.elements);
        for (st, e) in std.iter().zip(&m.elements).rev() {
            parts.push(circuit::part(st, &mut names, Some(e.value)));
            notes.push(None);
        }
    }
    notes.pop();
    notes.push(circuit::Note::left(format!("Γs {}", circuit::polar(d.gs))));
    let gt = d.s.transducer_gain(d.gs, d.gl);
    let mut amp = circuit::Label::new("Q1", format!("GT {:.1} dB", db(gt)).replace('.', ","));
    if let Some(n) = d.noise {
        amp = amp.with_extra(format!("NF {:.2} dB", n.figure_db(d.gs)).replace('.', ","));
    }
    parts.push(circuit::Part::Amplifier(amp));
    notes.push(circuit::Note::right(format!("ΓL {}", circuit::polar(d.gl))));
    if let Some(m) = &output {
        let std = matching::to_standard(&m.elements);
        for (st, e) in std.iter().zip(&m.elements) {
            parts.push(circuit::part(st, &mut names, Some(e.value)));
            notes.push(None);
        }
    }
    let short: String = name.chars().take(38).collect();
    circuit::Diagram {
        title: format!("Schema dell'LNA a {}", format_si(d.f, "Hz")),
        source: ("antenna".into(), "50 Ω".into()),
        parts,
        load: circuit::Termination {
            title: "carico 50 Ω".into(),
            parallel: false,
            items: vec![(
                circuit::Sym::R,
                super::smith_chart::LOAD_COLOR,
                circuit::Label::new("RL", "50 Ω"),
            )],
        },
        notes,
        side: vec![
            format!("Q1: {short}"),
            "Valori di commercio (0402), sotto quelli ideali.".into(),
            "Non disegnate: polarizzazione con l'induttanza".into(),
            "di blocco e condensatori di disaccoppiamento.".into(),
        ],
        compact: false,
    }
}

fn gain_levels(s: &SParams) -> Vec<f64> {
    let top = db(s.max_gain().0).floor();
    (1..=4)
        .map(|i| top - i as f64)
        .filter(|g| *g > 0.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_esempio_si_legge_e_il_rumore_minimo_e_gamma_opt() {
        let s = LnaState::default();
        let d = s.design().expect("frequenza valida");
        let n = d.noise.expect("l'esempio ha il rumore");
        assert!((n.figure_db(d.gs) - n.nf_min_db).abs() < 1e-9);
        // Uscita adattata in modo coniugato.
        assert!((d.s.gamma_out(d.gs).conj() - d.gl).abs() < 1e-12);
    }

    #[test]
    fn la_rete_d_ingresso_mostra_gamma_s() {
        let s = LnaState::default();
        let d = s.design().unwrap();
        let z = smith::impedance(d.gs, 50.0);
        let sol = &matching::l_match(z.conj(), 50.0, d.f)[0];
        // Guardando la rete dal lato del transistor, con 50 Ω dall'altra parte, si vede Z.
        // La rete è "dal transistor verso i 50 Ω": la si percorre al contrario, partendo
        // dai 50 Ω.
        let mut zz = Complex::new(50.0, 0.0);
        for e in sol.elements.iter().rev() {
            zz = e.apply(zz, d.f, d.f, 1.0);
        }
        assert!((zz - z).abs() < 1e-6, "{zz} invece di {z}");
    }
}
