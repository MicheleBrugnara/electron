//! L'area RF: carta di Smith interattiva e progetto delle reti di adattamento.
//!
//! I calcoli sono nel crate `electron-rf`; qui ci sono lo stato dei campi, i messaggi e le
//! viste dei pannelli.

mod antenna;
mod circuit;
mod lna;
mod smith_chart;
mod spectrum;

pub use antenna::{Kind as AntennaKind, Msg as AntennaMsg};
pub use electron_rf::network::Kind as RfKind;
pub use lna::{Msg as LnaMsg, Plane};
pub use spectrum::{Msg as SpectrumMsg, SCENARIOS};

use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, space, text, text_input,
    Column,
};
use iced::{Alignment, Element, Length, Task};

use electron_core::units::{format_si, parse_si};
use electron_rf::matching::{self, LMatch, Topology};
use electron_rf::network::{Element as RfElement, Kind, Load, Network};
use electron_rf::{smith, Complex};

use crate::{icons, plot, theme, widgets, Message};
use smith_chart::{complex_si, SmithChart};

/// Un carico tipico da cui partire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    pub label: &'static str,
    pub r: f64,
    pub x: f64,
}

impl std::fmt::Display for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

/// Carichi di esempio. I valori delle antenne sono quelli teorici dei libri: un'antenna
/// vera va misurata (o letta dal file .s1p del costruttore).
pub const PRESETS: [Preset; 6] = [
    Preset {
        label: "Dipolo a mezz'onda (73 + j42,5 Ω)",
        r: 73.0,
        x: 42.5,
    },
    Preset {
        label: "Monopolo a quarto d'onda (36,5 + j21,3 Ω)",
        r: 36.5,
        x: 21.3,
    },
    Preset {
        label: "Antenna corta, capacitiva (12 − j150 Ω)",
        r: 12.0,
        x: -150.0,
    },
    Preset {
        label: "Carico basso e induttivo (10 + j15 Ω)",
        r: 10.0,
        x: 15.0,
    },
    Preset {
        label: "Carico alto e capacitivo (150 − j80 Ω)",
        r: 150.0,
        x: -80.0,
    },
    Preset {
        label: "Resistenza da 200 Ω (come nella scheda)",
        r: 200.0,
        x: 0.0,
    },
];

/// Un tipo di elemento nel menu "Aggiungi".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindChoice(pub Kind);

impl std::fmt::Display for KindChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.label())
    }
}

/// Una riga della rete: tipo e testo dei campi.
#[derive(Debug, Clone)]
pub struct Row {
    pub kind: Kind,
    pub value: String,
    pub z0: String,
}

/// Lo strumento dell'area RF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RfTool {
    Matching,
    Lna,
    Spectrum,
    Antenna,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(RfTool),
    Lna(lna::Msg),
    Spectrum(spectrum::Msg),
    Antenna(antenna::Msg),
    Z0(String),
    F0(String),
    BandLo(String),
    BandHi(String),
    LoadR(String),
    LoadX(String),
    Preset(Preset),
    /// Clic sulla carta: il nuovo carico come Γ (parte reale e immaginaria).
    PickLoad(f64, f64),
    AddKind(KindChoice),
    Add,
    Value(usize, String),
    LineZ0(usize, String),
    /// ▲▼ accanto a un valore: il valore di commercio successivo o precedente.
    Step(usize, bool),
    Remove(usize),
    Clear,
    /// Sostituisce la rete con la soluzione `n`, con i valori ideali (`false`) o di
    /// commercio (`true`).
    Use(usize, bool),
    Admittance(bool),
}

pub struct RfState {
    z0: String,
    f0: String,
    band_lo: String,
    band_hi: String,
    load_r: String,
    load_x: String,
    rows: Vec<Row>,
    add_kind: Kind,
    admittance: bool,
    tool: RfTool,
    lna: lna::LnaState,
    spectrum: spectrum::SpectrumState,
    antenna: antenna::AntennaState,
}

impl Default for RfState {
    fn default() -> Self {
        RfState {
            z0: "50".into(),
            f0: "2.44G".into(),
            band_lo: "2.4G".into(),
            band_hi: "2.4835G".into(),
            load_r: "10".into(),
            load_x: "15".into(),
            rows: Vec::new(),
            add_kind: Kind::SeriesL,
            admittance: false,
            tool: RfTool::Matching,
            lna: lna::LnaState::default(),
            spectrum: spectrum::SpectrumState::default(),
            antenna: antenna::AntennaState::default(),
        }
    }
}

/// Un numero positivo con prefisso SI.
pub(crate) fn positive(s: &str) -> Option<f64> {
    parse_si(s).filter(|v| *v > 0.0 && v.is_finite())
}

/// Un numero qualsiasi (anche negativo) con prefisso SI.
pub(crate) fn number(s: &str) -> Option<f64> {
    let t = s.trim().replace('−', "-");
    match t.strip_prefix('-') {
        Some(rest) => parse_si(rest).map(|v| -v),
        None => parse_si(&t),
    }
    .filter(|v| v.is_finite())
}

/// Il valore scritto in un campo, con il prefisso SI ma senza unità, con abbastanza cifre
/// da non perdere precisione (2.4835G, non 2,48G).
pub(crate) fn field(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    const PREFIXES: [(f64, &str); 9] = [
        (1e9, "G"),
        (1e6, "M"),
        (1e3, "k"),
        (1.0, ""),
        (1e-3, "m"),
        (1e-6, "u"),
        (1e-9, "n"),
        (1e-12, "p"),
        (1e-15, "f"),
    ];
    let a = v.abs();
    let (scale, p) = PREFIXES
        .iter()
        .copied()
        .find(|(k, _)| a >= *k * 0.999_999_5)
        .unwrap_or((1e-15, "f"));
    let m = v / scale;
    // Sei cifre significative, senza zeri in fondo.
    let decimals = (5 - m.abs().log10().floor() as i32).clamp(0, 6) as usize;
    let mut s = format!("{m:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    format!("{s}{p}")
}

impl RfState {
    fn element(&self, r: &Row) -> Option<RfElement> {
        let value = positive(&r.value)?;
        let z0 = if r.kind.is_line() {
            positive(&r.z0)?
        } else {
            50.0
        };
        Some(RfElement {
            kind: r.kind,
            value,
            z0,
        })
    }

    /// La rete descritta dai campi, se sono tutti validi.
    pub fn network(&self) -> Option<Network> {
        let r = positive(&self.load_r).or_else(|| (number(&self.load_r)? == 0.0).then_some(0.0))?;
        Some(Network {
            load: Load {
                r,
                x: number(&self.load_x)?,
            },
            elements: self
                .rows
                .iter()
                .map(|r| self.element(r))
                .collect::<Option<Vec<_>>>()?,
            z0: positive(&self.z0)?,
            f0: positive(&self.f0)?,
        })
    }

    /// I bordi della banda, se validi e in ordine.
    fn band(&self) -> Option<(f64, f64)> {
        let (lo, hi) = (positive(&self.band_lo)?, positive(&self.band_hi)?);
        (hi > lo).then_some((lo, hi))
    }

    /// Le reti a L per il solo carico.
    fn solutions(&self) -> Vec<LMatch> {
        match (self.network(), positive(&self.z0), positive(&self.f0)) {
            (Some(n), Some(z0), Some(f0)) => matching::l_match(n.load.at(f0, f0), z0, f0),
            _ => Vec::new(),
        }
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Lna(m) => return self.lna.update(m),
            Msg::Spectrum(m) => self.spectrum.update(m),
            Msg::Antenna(antenna::Msg::ToSmith) => {
                if let Some((z, f0, band)) = self.antenna.for_smith() {
                    self.load_r = field((z.re * 100.0).round() / 100.0);
                    self.load_x = field((z.im * 100.0).round() / 100.0);
                    self.f0 = field(f0);
                    if let Some((lo, hi)) = band {
                        self.band_lo = field(lo);
                        self.band_hi = field(hi);
                    }
                    self.rows.clear();
                    self.tool = RfTool::Matching;
                }
            }
            Msg::Antenna(m) => return self.antenna.update(m),
            Msg::Z0(s) => self.z0 = s,
            Msg::F0(s) => self.f0 = s,
            Msg::BandLo(s) => self.band_lo = s,
            Msg::BandHi(s) => self.band_hi = s,
            Msg::LoadR(s) => self.load_r = s,
            Msg::LoadX(s) => self.load_x = s,
            Msg::Preset(p) => {
                self.load_r = field(p.r);
                self.load_x = field(p.x);
            }
            Msg::PickLoad(re, im) => {
                let z0 = positive(&self.z0).unwrap_or(50.0);
                let z = smith::impedance(Complex::new(re, im), z0);
                // Tre cifre bastano per leggere e scrivere a mano.
                let round = |v: f64| {
                    if v.abs() < 1e-9 {
                        0.0
                    } else {
                        let k = 10f64.powi(2 - v.abs().log10().floor() as i32);
                        (v * k).round() / k
                    }
                };
                self.load_r = field(round(z.re.max(0.0)));
                self.load_x = field(round(z.im));
            }
            Msg::AddKind(k) => self.add_kind = k.0,
            Msg::Add => {
                let w = 2.0 * std::f64::consts::PI * positive(&self.f0).unwrap_or(1e9);
                // Un valore di partenza che sposta il punto in modo visibile: reattanza
                // pari a Z0.
                let z0 = positive(&self.z0).unwrap_or(50.0);
                let value = match self.add_kind {
                    Kind::SeriesL | Kind::ShuntL => z0 / w,
                    Kind::SeriesC | Kind::ShuntC => 1.0 / (w * z0),
                    Kind::SeriesR | Kind::ShuntR => z0,
                    Kind::Line | Kind::ShortStub | Kind::OpenStub => 45.0,
                };
                let value = match matching::series_for(self.add_kind) {
                    Some(s) => s.nearest(value),
                    None => value,
                };
                self.rows.push(Row {
                    kind: self.add_kind,
                    value: field(value),
                    z0: field(z0),
                });
            }
            Msg::Value(i, s) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.value = s;
                }
            }
            Msg::LineZ0(i, s) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.z0 = s;
                }
            }
            Msg::Step(i, up) => {
                if let Some(r) = self.rows.get_mut(i) {
                    if let Some(v) = positive(&r.value) {
                        r.value = field(step(r.kind, v, up));
                    }
                }
            }
            Msg::Remove(i) => {
                if i < self.rows.len() {
                    self.rows.remove(i);
                }
            }
            Msg::Clear => self.rows.clear(),
            Msg::Use(n, standard) => {
                if let Some(s) = self.solutions().get(n) {
                    let els = if standard {
                        matching::to_standard(&s.elements)
                    } else {
                        s.elements.clone()
                    };
                    self.rows = els
                        .iter()
                        .map(|e| Row {
                            kind: e.kind,
                            value: field(e.value),
                            z0: field(e.z0),
                        })
                        .collect();
                }
            }
            Msg::Admittance(b) => self.admittance = b,
        }
        Task::none()
    }

    pub fn tool(&self) -> RfTool {
        self.tool
    }

    /// Il pannello di sinistra: la scelta dello strumento e i suoi campi.
    pub fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, glyph, t: RfTool| -> Element<'static, Message> {
            let active = self.tool == t;
            button(
                row![
                    icons::icon(
                        glyph,
                        14.0,
                        if active {
                            icons::Tone::Accent
                        } else {
                            icons::Tone::Normal
                        }
                    ),
                    text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Shrink)
            .padding([5, 7])
            .style(theme::tab(active))
            .on_press(Message::Rf(Msg::Tool(t)))
            .into()
        };
        let tabs = segmented(vec![
            tab("Smith", icons::Glyph::Smith, RfTool::Matching),
            tab("LNA", icons::Glyph::Chip, RfTool::Lna),
            tab("Spettro", icons::Glyph::Layers, RfTool::Spectrum),
            tab("Antenne", icons::Glyph::Antenna, RfTool::Antenna),
        ]);
        let body = match self.tool {
            RfTool::Matching => self.view_matching_left(),
            RfTool::Lna => self.lna.view_left(),
            RfTool::Spectrum => self.spectrum.view_left(),
            RfTool::Antenna => self.antenna.view_left(),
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
            RfTool::Matching => self.view_matching_center(),
            RfTool::Lna => self.lna.view_center(),
            RfTool::Spectrum => self.spectrum.view_center(),
            RfTool::Antenna => self.antenna.view_center(),
        }
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        match self.tool {
            RfTool::Matching => self.view_matching_results(),
            RfTool::Lna => self.lna.view_results(),
            RfTool::Spectrum => self.spectrum.view_results(),
            RfTool::Antenna => self.antenna.view_results(),
        }
    }

    // ---- Viste ----

    /// Riferimento, carico, rete e reti a L proposte.
    fn view_matching_left(&self) -> Element<'_, Message> {
        let input = |placeholder: &'static str,
                     value: &str,
                     valid: bool,
                     on: fn(String) -> Msg|
         -> Element<'_, Message> {
            text_input(placeholder, value)
                .on_input(move |s| Message::Rf(on(s)))
                .style(theme::input(valid))
                .padding([5, 8])
                .size(theme::TEXT_MD)
                .font(theme::MONO)
                .width(Length::Fill)
                .into()
        };
        let labeled =
            |label: &'static str, field: Element<'static, Message>, unit: &'static str| {
                row![
                    text(label)
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary)
                        .width(78),
                    field,
                    text(unit)
                        .size(theme::TEXT_SM)
                        .style(theme::text_muted)
                        .width(22),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            };

        let mut col = Column::new().spacing(theme::SPACE_SM);

        col = col.push(widgets::section("Riferimento"));
        col = col.push(labeled(
            "Z0",
            input("50", &self.z0, positive(&self.z0).is_some(), Msg::Z0),
            "Ω",
        ));
        col = col.push(labeled(
            "Frequenza",
            input("2.44G", &self.f0, positive(&self.f0).is_some(), Msg::F0),
            "Hz",
        ));
        let band_ok = self.band().is_some();
        col = col.push(labeled(
            "Banda da",
            input("2.4G", &self.band_lo, band_ok, Msg::BandLo),
            "Hz",
        ));
        col = col.push(labeled(
            "a",
            input("2.4835G", &self.band_hi, band_ok, Msg::BandHi),
            "Hz",
        ));
        col = col.push(
            text("La banda BLE va da 2,4 a 2,4835 GHz.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Carico"));
        col = col.push(
            pick_list(PRESETS, None::<Preset>, |p| Message::Rf(Msg::Preset(p)))
                .placeholder("Carichi di esempio…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(labeled(
            "R",
            input(
                "10",
                &self.load_r,
                number(&self.load_r).is_some_and(|v| v >= 0.0),
                Msg::LoadR,
            ),
            "Ω",
        ));
        col = col.push(labeled(
            "X",
            input(
                "15",
                &self.load_x,
                number(&self.load_x).is_some(),
                Msg::LoadX,
            ),
            "Ω",
        ));
        col = col.push(
            text("X > 0 induttivo, X < 0 capacitivo. Puoi anche cliccare sulla carta.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(
            row![
                widgets::section("Rete, dal carico al generatore"),
                space::horizontal(),
                button(text("Svuota").size(theme::TEXT_XS))
                    .padding([2, 8])
                    .style(theme::ghost)
                    .on_press_maybe((!self.rows.is_empty()).then_some(Message::Rf(Msg::Clear))),
            ]
            .align_y(Alignment::Center),
        );
        if self.rows.is_empty() {
            col = col.push(
                text("Nessun elemento: il generatore vede direttamente il carico.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted),
            );
        }
        for (i, r) in self.rows.iter().enumerate() {
            col = col.push(self.view_row(i, r));
        }
        let kinds: Vec<KindChoice> = Kind::ALL.iter().map(|&k| KindChoice(k)).collect();
        col = col.push(
            row![
                pick_list(kinds, Some(KindChoice(self.add_kind)), |k| {
                    Message::Rf(Msg::AddKind(k))
                })
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
                button(
                    text("Aggiungi")
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM)
                )
                .padding([5, 12])
                .style(theme::secondary)
                .on_press(Message::Rf(Msg::Add)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Reti a L per questo carico"));
        col = col.push(self.view_solutions());
        col.into()
    }

    fn view_row(&self, i: usize, r: &Row) -> Element<'_, Message> {
        let ok = positive(&r.value).is_some();
        let color = smith_chart::kind_color(r.kind);
        let swatch = container(space())
            .width(4)
            .height(26)
            .style(move |_: &iced::Theme| {
                container::Style::default()
                    .background(color)
                    .border(iced::border::rounded(2))
            });
        let mut line = row![
            swatch,
            column![text(format!("{}  {}", i + 1, r.kind.label()))
                .size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM),]
            .width(Length::Fill),
            text_input("", &r.value)
                .on_input(move |s| Message::Rf(Msg::Value(i, s)))
                .style(theme::input(ok))
                .padding([4, 6])
                .size(theme::TEXT_SM)
                .font(theme::MONO)
                .width(64),
            text(r.kind.unit())
                .size(theme::TEXT_SM)
                .style(theme::text_muted)
                .width(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if matching::series_for(r.kind).is_some() || r.kind.is_line() {
            line = line.push(
                column![
                    button(icons::icon(
                        icons::Glyph::ChevronUp,
                        10.0,
                        icons::Tone::Normal
                    ))
                    .padding([0, 3])
                    .style(theme::ghost)
                    .on_press(Message::Rf(Msg::Step(i, true))),
                    button(icons::icon(
                        icons::Glyph::ChevronDown,
                        10.0,
                        icons::Tone::Normal
                    ))
                    .padding([0, 3])
                    .style(theme::ghost)
                    .on_press(Message::Rf(Msg::Step(i, false))),
                ]
                .spacing(0),
            );
        }
        line = line.push(
            button(icons::icon(icons::Glyph::Close, 12.0, icons::Tone::Normal))
                .padding(3)
                .style(theme::ghost)
                .on_press(Message::Rf(Msg::Remove(i))),
        );
        let mut c = column![line].spacing(4);
        if r.kind.is_line() {
            c = c.push(
                row![
                    space::horizontal().width(10),
                    text("impedenza della linea")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted)
                        .width(Length::Fill),
                    text_input("50", &r.z0)
                        .on_input(move |s| Message::Rf(Msg::LineZ0(i, s)))
                        .style(theme::input(positive(&r.z0).is_some()))
                        .padding([3, 6])
                        .size(theme::TEXT_XS)
                        .font(theme::MONO)
                        .width(64),
                    text("Ω")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted)
                        .width(12),
                    space::horizontal().width(40),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        container(c)
            .padding([6, 8])
            .width(Length::Fill)
            .style(theme::card)
            .into()
    }

    fn view_solutions(&self) -> Element<'_, Message> {
        let sols = self.solutions();
        let Some(base) = self.network() else {
            return text("Correggi i campi in rosso.")
                .size(theme::TEXT_SM)
                .style(theme::text_danger)
                .into();
        };
        if sols.is_empty() {
            return text("Con una resistenza nulla nessuna rete senza perdite può adattare.")
                .size(theme::TEXT_SM)
                .style(theme::text_muted)
                .into();
        }
        let mut col = Column::new().spacing(6);
        for (n, s) in sols.iter().enumerate() {
            let title = match s.topology {
                Topology::SeriesFirst => "Serie sul carico, poi parallelo",
                Topology::ShuntFirst => "Parallelo sul carico, poi serie",
            };
            let std_els = matching::to_standard(&s.elements);
            let g_std = matching::achieved_gamma(&base, &std_els);
            let mut items = column![row![
                text(title).size(theme::TEXT_SM).font(theme::SANS_MEDIUM),
                space::horizontal(),
                text(format!("{} · Q {:.1}", s.character(), s.q))
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            ]
            .align_y(Alignment::Center)]
            .spacing(3);
            if !s.elements.is_empty() {
                items = items.push(
                    iced::widget::canvas(mini_diagram(&s.elements, &std_els, base.z0))
                        .width(Length::Fill)
                        .height(circuit::COMPACT_HEIGHT),
                );
            }
            if s.elements.is_empty() {
                items = items.push(
                    text("Il carico è già adattato.")
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary),
                );
            }
            for (e, st) in s.elements.iter().zip(&std_els) {
                items = items.push(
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
            if !s.elements.is_empty() {
                items = items.push(
                    text(format!(
                        "Con i valori di commercio: RL {:.1} dB, VSWR {:.2}",
                        smith::return_loss_db(g_std),
                        smith::vswr(g_std)
                    ))
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
                );
                items = items.push(
                    row![
                        button(text("Usa i valori ideali").size(theme::TEXT_XS))
                            .padding([3, 8])
                            .style(theme::secondary)
                            .on_press(Message::Rf(Msg::Use(n, false))),
                        button(text("Usa i valori di commercio").size(theme::TEXT_XS))
                            .padding([3, 8])
                            .style(theme::primary)
                            .on_press(Message::Rf(Msg::Use(n, true))),
                    ]
                    .spacing(6),
                );
            }
            col = col.push(
                container(items)
                    .padding([8, 10])
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }
        col = col.push(
            text(
                "Valori di commercio: induttori e condensatori 0402 per RF, a passi di \
                 0,1 nH e 0,1 pF sotto i 10 nH/pF, poi serie E24.",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col.into()
    }

    /// Il centro: la carta di Smith e, sotto, il return loss in frequenza.
    fn view_matching_center(&self) -> Element<'_, Message> {
        let net = self.network();
        let z0 = positive(&self.z0).unwrap_or(50.0);
        let band = self.band();
        let chart = SmithChart {
            load: net
                .as_ref()
                .map(|n| smith::gamma(n.load.at(n.f0, n.f0), n.z0)),
            paths: net
                .as_ref()
                .map(|n| n.elements.iter().map(|e| e.kind).zip(n.paths(80)).collect())
                .unwrap_or_default(),
            band: match (&net, band) {
                (Some(n), Some((lo, hi))) => {
                    n.sweep(lo, hi, 60).into_iter().map(|(_, g)| g).collect()
                }
                _ => Vec::new(),
            },
            admittance: self.admittance,
            legend: smith_chart::MATCH_LEGEND.to_vec(),
            vswr_circle: true,
            hint: "Passa sopra la carta per leggere i valori.\nClic per mettere lì il carico.",
            ..SmithChart::new(z0, |re, im| Message::Rf(Msg::PickLoad(re, im)))
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Smith, 16.0, icons::Tone::Accent),
            text("Carta di Smith")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            checkbox(self.admittance)
                .label("griglia delle ammettenze")
                .on_toggle(|b| Message::Rf(Msg::Admittance(b)))
                .text_size(theme::TEXT_SM),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Come si legge",
                icons::Tone::Normal,
                Some(Message::ShowSheet("smith")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        // Return loss su una finestra più larga della banda, per vedere il contesto.
        let mut rl = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "Hz",
            y_unit: "dB",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: "Scrivi una banda valida per vedere |S11| in frequenza.".into(),
        };
        if let (Some(n), Some((lo, hi))) = (&net, band) {
            let span = (hi - lo).max(n.f0 * 0.02);
            let (a, b) = ((lo - span).max(n.f0 * 0.05), hi + span);
            let pts = n.sweep(a, b, 241);
            rl.x = pts.iter().map(|(f, _)| *f).collect();
            let db: Vec<f64> = pts
                .iter()
                .map(|(_, g)| 20.0 * g.abs().max(1e-6).log10())
                .collect();
            rl.series.push(plot::Series {
                label: "|S11|".into(),
                values: db,
                color: smith_chart::BAND_COLOR,
                right_axis: false,
                dashed: false,
            });
            let in_band: Vec<f64> = n.sweep(lo, hi, 61).iter().map(|(_, g)| g.abs()).collect();
            let worst = in_band.iter().cloned().fold(0.0, f64::max);
            rl.header = format!(
                "|S11| nella banda {}–{}: peggiore {:.1} dB (VSWR {:.2})",
                format_si(lo, "Hz"),
                format_si(hi, "Hz"),
                20.0 * worst.max(1e-6).log10(),
                smith::vswr(worst)
            );
        }
        let mut col = column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                chart,
                "carta-di-smith",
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
        if let Some(n) = &net {
            col = col.push(widgets::hrule());
            col = col.push(
                container(crate::export::chart(
                    network_diagram(n),
                    "schema-rete-di-adattamento",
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
                    rl,
                    "perdita-di-ritorno",
                    Length::Fill,
                    190,
                ))
                .padding([8, 12])
                .style(theme::panel),
            )
            .into()
    }

    /// Il pannello dei risultati, a destra.
    fn view_matching_results(&self) -> Element<'_, Message> {
        let mut col = Column::new()
            .spacing(theme::SPACE_MD)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            });
        let Some(net) = self.network() else {
            col = col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(scrollable(col)).into();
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
        let zs = net.impedances(net.f0);
        let zin = *zs.last().expect("c'è il carico");
        let g = smith::gamma(zin, net.z0);
        let ga = g.abs();
        let mut card = column![
            text(format!("Ingresso a {}", format_si(net.f0, "Hz")))
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            kv("Impedenza", complex_si(zin, "Ω")),
            kv(
                "Γ (S11)",
                format!("{:.3} ∠ {:.1}°", ga, g.arg().to_degrees())
            ),
            kv("VSWR", format!("{:.2}", smith::vswr(ga))),
            kv(
                "Return loss",
                format!("{:.1} dB", smith::return_loss_db(ga))
            ),
            kv(
                "Perdita per disadattamento",
                format!("{:.2} dB", smith::mismatch_loss_db(ga))
            ),
            kv(
                "Potenza che entra",
                format!("{:.1} %", (1.0 - ga * ga).max(0.0) * 100.0)
            ),
        ]
        .spacing(5);
        let verdict = if ga < 0.1 {
            (
                "Ottimo adattamento (RL > 20 dB).",
                theme::text_accent as fn(&iced::Theme) -> _,
            )
        } else if ga < 0.316 {
            (
                "Adattamento accettabile (RL > 10 dB).",
                theme::text_secondary as fn(&iced::Theme) -> _,
            )
        } else {
            (
                "Adattamento scarso: buona parte della potenza torna indietro.",
                theme::text_danger as fn(&iced::Theme) -> _,
            )
        };
        card = card.push(text(verdict.0).size(theme::TEXT_SM).style(verdict.1));
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        if let Some((lo, hi)) = self.band() {
            let pts = net.sweep(lo, hi, 61);
            let (fw, gw) = pts
                .iter()
                .map(|(f, g)| (*f, g.abs()))
                .fold((lo, 0.0), |acc, p| if p.1 > acc.1 { p } else { acc });
            let card = column![
                text("Nella banda")
                    .size(theme::TEXT_MD)
                    .font(theme::SANS_SEMIBOLD),
                kv(
                    "Return loss peggiore",
                    format!("{:.1} dB", smith::return_loss_db(gw))
                ),
                kv("VSWR peggiore", format!("{:.2}", smith::vswr(gw))),
                kv("alla frequenza", format_si(fw, "Hz")),
                text(
                    "Sulla carta è la traccia azzurra: più è corta e vicina al centro, più \
                      l'adattamento è a larga banda."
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
        }

        let mut steps = column![text("Passo per passo")
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD)]
        .spacing(5);
        steps = steps.push(kv("Carico", complex_si(zs[0], "Ω")));
        for (i, (e, z)) in net.elements.iter().zip(&zs[1..]).enumerate() {
            steps = steps.push(kv(
                &format!("{} · {}", i + 1, e.kind.label()),
                complex_si(*z, "Ω"),
            ));
        }
        col = col.push(
            container(steps)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );
        thin(scrollable(col)).into()
    }
}

/// Lo schema della rete che si sta progettando: generatore, elementi e carico R + jX, con
/// l'impedenza vista a ogni nodo.
fn network_diagram(n: &Network) -> circuit::Diagram {
    // Le sigle seguono l'elenco a sinistra (dal carico), il disegno va dal generatore.
    let mut names = circuit::Names::default();
    let mut parts: Vec<circuit::Part> = n
        .elements
        .iter()
        .map(|e| circuit::part(e, &mut names, None))
        .collect();
    parts.reverse();
    let zs = n.impedances(n.f0);
    let g = smith::gamma(*zs.last().expect("c'è il carico"), n.z0).abs();
    let load = zs[0];
    let mut side = vec![
        "Ogni impedenza sui nodi è un punto della carta:".to_string(),
        "quello che si raggiunge dopo l'elemento a destra.".to_string(),
        format!("All'ingresso {}", circuit::match_summary(g)),
    ];
    side.push(format!(
        "Carico {} = RL con {} a {}",
        complex_si(load, "Ω"),
        if load.im >= 0.0 { "LL" } else { "CL" },
        format_si(n.f0, "Hz")
    ));
    if n.elements.is_empty() {
        side.push("Aggiungi elementi o usa una rete a L proposta.".into());
    }
    circuit::Diagram {
        title: format!("Schema equivalente a {}", format_si(n.f0, "Hz")),
        source: ("generatore".into(), format_si(n.z0, "Ω")),
        parts,
        load: circuit::load_rx(load, n.f0, "carico"),
        notes: circuit::node_notes(&zs),
        side,
        compact: false,
    }
}

/// Lo schema piccolo di una rete a L proposta, con i valori di commercio.
fn mini_diagram(ideal: &[RfElement], standard: &[RfElement], z0: f64) -> circuit::Diagram {
    let mut names = circuit::Names::default();
    let mut parts: Vec<circuit::Part> = standard
        .iter()
        .zip(ideal)
        .map(|(st, e)| circuit::part(st, &mut names, Some(e.value)))
        .collect();
    parts.reverse();
    circuit::Diagram {
        title: String::new(),
        source: (String::new(), format_si(z0, "Ω")),
        parts,
        load: circuit::Termination {
            title: "ZL".into(),
            parallel: false,
            items: Vec::new(),
        },
        notes: Vec::new(),
        side: Vec::new(),
        compact: true,
    }
}

/// Linguette affiancate su uno sfondo comune.
pub(crate) fn segmented(items: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    container(iced::widget::Row::from_vec(items).spacing(2))
        .padding(3)
        .width(Length::Fill)
        .style(|th: &iced::Theme| {
            container::Style::default()
                .background(theme::tokens(th).chrome)
                .border(iced::border::rounded(theme::RADIUS_MD + 2.0))
        })
        .into()
}

/// Barra di scorrimento sottile, come nella tavolozza.
pub(crate) fn thin<'a>(
    s: scrollable::Scrollable<'a, Message>,
) -> scrollable::Scrollable<'a, Message> {
    s.height(Length::Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(6).scroller_width(6),
        ))
}

/// Il valore successivo (o precedente) per i tasti ▲▼: di commercio per L e C, a passi di
/// 5° per linee e stub, ±10 % per le resistenze.
fn step(kind: Kind, v: f64, up: bool) -> f64 {
    if let Some(s) = matching::series_for(kind) {
        let mut probe = v;
        let current = s.nearest(v);
        for _ in 0..200 {
            probe *= if up { 1.01 } else { 0.99 };
            let n = s.nearest(probe);
            if (n - current).abs() > current * 1e-6 {
                return n;
            }
        }
        return current;
    }
    if kind.is_line() {
        return if up { v + 5.0 } else { (v - 5.0).max(1.0) };
    }
    if up {
        v * 1.1
    } else {
        v / 1.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_campi_non_perdono_cifre() {
        assert_eq!(field(2.4835e9), "2.4835G");
        assert_eq!(field(2.6e-12), "2.6p");
        assert_eq!(field(-150.0), "-150");
        assert_eq!(field(1e6), "1M");
        assert_eq!(field(0.5), "500m");
        assert_eq!(positive(&field(2.4835e9)), Some(2.4835e9));
    }

    #[test]
    fn l_antenna_passa_alla_carta_di_smith() {
        let mut s = RfState::default();
        let _ = s.update(Msg::Tool(RfTool::Antenna));
        let _ = s.update(Msg::Antenna(antenna::Msg::ToSmith));
        assert_eq!(s.tool, RfTool::Matching);
        let n = s.network().expect("campi validi");
        assert!(n.load.r > 55.0 && n.load.r < 73.0, "R = {}", n.load.r);
        assert_eq!(n.f0, 2.44e9);
    }

    #[test]
    fn il_clic_sul_centro_mette_z0() {
        let mut s = RfState::default();
        let _ = s.update(Msg::PickLoad(0.0, 0.0));
        assert_eq!(number(&s.load_r), Some(50.0));
        assert_eq!(number(&s.load_x), Some(0.0));
    }

    #[test]
    fn la_soluzione_di_commercio_adatta_bene() {
        let mut s = RfState::default();
        let _ = s.update(Msg::Use(0, true));
        let n = s.network().expect("campi validi");
        let g = smith::gamma(n.input(n.f0), n.z0).abs();
        assert!(g < 0.1, "|Γ| = {g}");
    }

    #[test]
    fn i_tasti_passano_al_valore_successivo() {
        assert!((step(Kind::SeriesL, 2.2e-9, true) - 2.3e-9).abs() < 1e-15);
        assert!((step(Kind::ShuntC, 12e-12, false) - 11e-12).abs() < 1e-17);
    }
}
