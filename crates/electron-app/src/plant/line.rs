//! Linee: dalla potenza del carico alla sezione del cavo e alla protezione, con portata,
//! caduta di tensione, corto circuito in fondo alla linea e sopportazione del cavo.

use iced::widget::{button, checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Element, Length};

use electron_core::units::format_si;
use electron_power::cable::{
    self, CableType, Insulation, Line, Method, CABLE_TYPES, DROP_LIMIT_PCT, SECTIONS,
};
use electron_power::protection::Curve;

use super::protections::{band, time_text};
use super::tcc::{log_space, Curve as TccCurve, Marker, Tcc};
use super::{
    check_row, choice_picker, Choice, Kind, CABLE_COLOR, DOWN_COLOR, MARK_COLOR, OK_COLOR,
};
use crate::power::{card, field_row, kv, num, title, within};
use crate::rf::{positive, thin};
use crate::{icons, plot, theme, widgets, Message};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cavo(pub &'static CableType);

impl std::fmt::Display for Cavo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}  ·  {}  ·  {}",
            self.0.code,
            self.0.voltage,
            match self.0.insulation {
                Insulation::Pvc => "PVC 70 °C",
                Insulation::Epr => "EPR 90 °C",
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posa(pub Method);

impl std::fmt::Display for Posa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Method::Conduit => "In tubo, a parete o sotto traccia",
            Method::Wall => "Multipolare fissato a parete",
            Method::Tray => "Multipolare su passerella, in aria",
            Method::Buried => "Multipolare in tubo interrato",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section(pub f64);

impl std::fmt::Display for Section {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} mm²",
            num(self.0, if self.0 < 2.0 || self.0 == 2.5 { 1 } else { 0 })
        )
    }
}

/// Caduta di tensione all'avviamento oltre la quale un motore fatica a partire: non è un
/// limite di norma, è la regola pratica dei costruttori.
const START_DROP_LIMIT_PCT: f64 = 10.0;

/// Un esempio di linea.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Example {
    pub label: &'static str,
    three_phase: bool,
    p: f64,
    pf: f64,
    length: f64,
    device: Choice,
    insulation: Insulation,
    method: Method,
    /// Corrente di spunto all'avviamento, in A (0 = nessun motore).
    start: f64,
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

pub const EXAMPLES: [Example; 5] = [
    Example {
        label: "Prese di un appartamento, 3 kW, 25 m",
        three_phase: false,
        p: 3000.0,
        pf: 0.95,
        length: 25.0,
        device: Choice {
            kind: Kind::Breaker(Curve::C),
            rating: 16.0,
        },
        insulation: Insulation::Pvc,
        method: Method::Conduit,
        start: 0.0,
    },
    Example {
        label: "Piano a induzione, 7 kW, 15 m",
        three_phase: false,
        p: 7000.0,
        pf: 0.98,
        length: 15.0,
        device: Choice {
            kind: Kind::Breaker(Curve::C),
            rating: 32.0,
        },
        insulation: Insulation::Pvc,
        method: Method::Conduit,
        start: 0.0,
    },
    Example {
        label: "Pompa di calore trifase, 9 kW, 40 m",
        three_phase: true,
        p: 9000.0,
        pf: 0.9,
        length: 40.0,
        device: Choice {
            kind: Kind::Breaker(Curve::C),
            rating: 16.0,
        },
        insulation: Insulation::Pvc,
        method: Method::Conduit,
        start: 0.0,
    },
    Example {
        label: "Box in fondo al giardino, 2 kW, 90 m",
        three_phase: false,
        p: 2000.0,
        pf: 0.95,
        length: 90.0,
        device: Choice {
            kind: Kind::Breaker(Curve::C),
            rating: 10.0,
        },
        insulation: Insulation::Pvc,
        method: Method::Conduit,
        start: 0.0,
    },
    // Motore del cancello oggi, faro e insegna domani: 800 W in tutto, cavo FG16OR16
    // in tubo interrato. Lo spunto del motore (3-4 volte la nominale) si somma alle luci.
    Example {
        label: "Cancello del podere, 800 W, 500 m interrato",
        three_phase: false,
        p: 800.0,
        pf: 0.9,
        length: 500.0,
        device: Choice {
            kind: Kind::Breaker(Curve::C),
            rating: 10.0,
        },
        insulation: Insulation::Epr,
        method: Method::Buried,
        start: 10.0,
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    ThreePhase(bool),
    P(String),
    Pf(String),
    Length(String),
    Cable(Cavo),
    Method(Posa),
    TAmb(String),
    Circuits(String),
    Start(String),
    Section(Section),
    Device(Choice),
    Design,
}

pub struct LineState {
    three_phase: bool,
    p: String,
    pf: String,
    length: String,
    cable: &'static CableType,
    method: Method,
    t_amb: String,
    circuits: String,
    start: String,
    section: f64,
    device: Choice,
    note: Option<String>,
}

impl Default for LineState {
    fn default() -> Self {
        let mut s = LineState {
            three_phase: false,
            p: String::new(),
            pf: String::new(),
            length: String::new(),
            cable: &CABLE_TYPES[0],
            method: Method::Conduit,
            t_amb: "30".into(),
            circuits: "1".into(),
            start: String::new(),
            section: 2.5,
            device: EXAMPLES[0].device,
            note: None,
        };
        s.apply(&EXAMPLES[0]);
        s
    }
}

/// Esempio scelto con l'ambiente di sviluppo.
pub fn example(n: usize) -> Msg {
    Msg::Example(EXAMPLES[n % EXAMPLES.len()])
}

fn m(msg: Msg) -> Message {
    Message::Plant(super::Msg::Line(msg))
}

impl LineState {
    fn apply(&mut self, e: &Example) {
        self.three_phase = e.three_phase;
        self.p = format!("{}", e.p);
        self.pf = format!("{}", e.pf);
        self.length = format!("{}", e.length);
        self.device = e.device;
        self.cable = CableType::typical(e.insulation, e.method);
        self.method = e.method;
        self.t_amb = format!("{}", e.method.reference_temperature());
        self.start = if e.start > 0.0 {
            format!("{}", e.start)
        } else {
            String::new()
        };
        self.section = 2.5;
        self.note = None;
    }

    /// Corrente d'impiego dalla potenza.
    fn ib(&self) -> Option<f64> {
        let p = positive(&self.p)?;
        let pf = within(&self.pf, 0.1, 1.0)?;
        Some(if self.three_phase {
            p / (3f64.sqrt() * 400.0 * pf)
        } else {
            p / (230.0 * pf)
        })
    }

    fn line(&self) -> Option<Line> {
        Some(Line {
            three_phase: self.three_phase,
            ib: self.ib()?,
            pf: within(&self.pf, 0.1, 1.0)?,
            length: positive(&self.length)?,
            section: self.section,
            insulation: self.cable.insulation,
            method: self.method,
            t_amb: within(&self.t_amb, -20.0, 60.0)?,
            circuits: within(&self.circuits, 1.0, 20.0)?.round() as u32,
        })
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Example(e) => self.apply(&e),
            Msg::ThreePhase(b) => self.three_phase = b,
            Msg::P(s) => self.p = s,
            Msg::Pf(s) => self.pf = s,
            Msg::Length(s) => self.length = s,
            Msg::Cable(c) => self.cable = c.0,
            Msg::Method(p) => {
                // Il terreno è più fresco dell'aria: si passa al riferimento della posa
                // se la temperatura era ancora quella di tabella.
                let old = self.method.reference_temperature();
                if within(&self.t_amb, -20.0, 60.0) == Some(old) {
                    self.t_amb = format!("{}", p.0.reference_temperature());
                }
                self.method = p.0;
            }
            Msg::Start(s) => self.start = s,
            Msg::TAmb(s) => self.t_amb = s,
            Msg::Circuits(s) => self.circuits = s,
            Msg::Section(s) => self.section = s.0,
            Msg::Device(c) => self.device = c,
            Msg::Design => {
                if let Some(l) = self.line() {
                    let kind = self.device.kind;
                    let make = |r| Choice { kind, rating: r }.device();
                    match cable::design(&l, make, kind == Kind::Fuse) {
                        Some((s, d)) => {
                            self.section = s;
                            self.device = Choice {
                                kind,
                                rating: d.rating(),
                            };
                            self.note = None;
                        }
                        None => {
                            self.note = Some(
                                "Nessuna sezione fino a 120 mm² va bene: dividi il carico \
                                 o cambia la protezione."
                                    .into(),
                            )
                        }
                    }
                }
            }
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Carico"));
        col = col.push(
            pick_list(EXAMPLES, None::<Example>, |e| m(Msg::Example(e)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.three_phase)
                .label("Trifase a 400 V (altrimenti monofase a 230 V)")
                .on_toggle(|b| m(Msg::ThreePhase(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(field_row(
            "Potenza",
            &self.p,
            positive(&self.p).is_some(),
            "W",
            |s| m(Msg::P(s)),
        ));
        col = col.push(field_row(
            "cos φ",
            &self.pf,
            within(&self.pf, 0.1, 1.0).is_some(),
            "",
            |s| m(Msg::Pf(s)),
        ));
        if let Some(ib) = self.ib() {
            col = col.push(
                text(format!("Corrente d'impiego Ib = {}", format_si(ib, "A")))
                    .size(theme::TEXT_XS)
                    .style(theme::text_secondary),
            );
        }
        col = col.push(field_row(
            "Spunto motore (vuoto se non c'è)",
            &self.start,
            self.start.trim().is_empty() || positive(&self.start).is_some(),
            "A",
            |s| m(Msg::Start(s)),
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Cavo"));
        col = col.push(field_row(
            "Lunghezza",
            &self.length,
            positive(&self.length).is_some(),
            "m",
            |s| m(Msg::Length(s)),
        ));
        col = col.push(
            pick_list(
                CABLE_TYPES.iter().map(Cavo).collect::<Vec<_>>(),
                Some(Cavo(self.cable)),
                |c| m(Msg::Cable(c)),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(
            text(self.cable.note)
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(
            pick_list(Method::ALL.map(Posa), Some(Posa(self.method)), |p| {
                m(Msg::Method(p))
            })
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        if !self.cable.allows(self.method) {
            col = col.push(
                text(format!(
                    "Il {} non si può posare così: scegli un cavo con guaina.",
                    self.cable.code
                ))
                .size(theme::TEXT_XS)
                .style(theme::text_danger),
            );
        }
        col = col.push(field_row(
            if self.method == Method::Buried {
                "Temperatura del terreno"
            } else {
                "Temperatura ambiente"
            },
            &self.t_amb,
            within(&self.t_amb, -20.0, 60.0).is_some(),
            "°C",
            |s| m(Msg::TAmb(s)),
        ));
        col = col.push(field_row(
            "Circuiti nello stesso tubo",
            &self.circuits,
            within(&self.circuits, 1.0, 20.0).is_some(),
            "",
            |s| m(Msg::Circuits(s)),
        ));
        col = col.push(
            row![
                text("Sezione")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                pick_list(SECTIONS.map(Section), Some(Section(self.section)), |s| m(
                    Msg::Section(s)
                ))
                .width(122)
                .padding([4, 8])
                .text_size(theme::TEXT_SM),
            ]
            .align_y(Alignment::Center),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Protezione"));
        col = col.push(choice_picker(self.device, |c| m(Msg::Device(c))));
        col = col.push(
            button(
                row![
                    icons::icon(icons::Glyph::Sparkle, 14.0, icons::Tone::OnAccent),
                    text("Scegli sezione e protezione")
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(theme::primary)
            .on_press_maybe(self.line().map(|_| m(Msg::Design))),
        );
        col = col.push(
            text("La sezione più piccola, con la protezione dello stesso tipo, che supera tutte le verifiche.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        if let Some(n) = &self.note {
            col = col.push(text(n).size(theme::TEXT_SM).style(theme::text_danger));
        }
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let line = self.line();
        let d = self.device.device();
        let mut chart = Tcc {
            bands: Vec::new(),
            curves: Vec::new(),
            markers: Vec::new(),
            i_range: (1.0, 10_000.0),
            t_range: (0.002, 10_000.0),
            header: "Correggi i campi in rosso.".into(),
            unit: "A",
        };
        let mut drop = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "m",
            y_unit: "%",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: "Correggi i campi in rosso.".into(),
        };
        if let Some(l) = line {
            let c = l.check(&d);
            let lo = (l.ib * 0.5).min(d.rating() * 0.8).max(0.5);
            let hi = (c.icc_end * 3.0).max(d.rating() * 40.0);
            chart.i_range = (lo, hi);
            chart
                .bands
                .push(band(&d, self.device.short(), DOWN_COLOR, lo, hi));
            // Il cavo regge t = (kS/I)² con un corto; sotto la portata non si scalda.
            let k_s2 = (l.insulation.k() * l.section).powi(2);
            chart.curves.push(TccCurve {
                label: format!("cavo {} mm²", num(l.section, 1)),
                color: CABLE_COLOR,
                points: log_space(c.iz * 1.5, hi, 120)
                    .into_iter()
                    .map(|i| (i, k_s2 / (i * i)))
                    .filter(|(_, t)| *t <= 10_000.0)
                    .collect(),
            });
            chart.markers.push(Marker {
                i: l.ib,
                label: format!("Ib {}", format_si(l.ib, "A")),
                color: MARK_COLOR,
            });
            chart.markers.push(Marker {
                i: c.iz,
                label: format!("Iz {}", format_si(c.iz, "A")),
                color: OK_COLOR,
            });
            chart.markers.push(Marker {
                i: c.icc_end,
                label: format!("Icc fine linea {}", format_si(c.icc_end, "A")),
                color: CABLE_COLOR,
            });
            chart.header = "Coordinamento: la fascia deve stare sotto la curva del cavo".into();

            // Caduta di tensione lungo la linea, per questa sezione e le due vicine.
            let xs: Vec<f64> = (0..=100)
                .map(|k| l.length * 2.0 * k as f64 / 100.0)
                .collect();
            drop.x = xs.clone();
            let idx = SECTIONS.iter().position(|s| *s == l.section).unwrap_or(0);
            let colors = [DOWN_COLOR, CABLE_COLOR, OK_COLOR];
            for (n, s) in SECTIONS[idx..].iter().take(3).enumerate() {
                drop.series.push(plot::Series {
                    label: format!("{} mm²", num(*s, 1)),
                    values: xs
                        .iter()
                        .map(|x| {
                            Line {
                                length: x.max(0.01),
                                section: *s,
                                ..l
                            }
                            .drop_pct()
                        })
                        .collect(),
                    color: colors[n],
                    right_axis: false,
                    dashed: n > 0,
                });
            }
            drop.series.push(plot::Series {
                label: "limite 4 %".into(),
                values: vec![DROP_LIMIT_PCT; xs.len()],
                color: MARK_COLOR,
                right_axis: false,
                dashed: true,
            });
            drop.header = format!(
                "Caduta di tensione con {} lungo la linea",
                format_si(l.ib, "A")
            );
        }
        let toolbar = row![
            icons::icon(icons::Glyph::Breaker, 16.0, icons::Tone::Accent),
            text("Cavo e protezione")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Protezioni e impianti",
                icons::Tone::Normal,
                Some(Message::ShowSheet("impianti")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                chart,
                "linea-curve",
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
            widgets::hrule(),
            container(crate::export::chart(
                drop,
                "caduta-di-tensione",
                Length::Fill,
                190
            ))
            .padding([8, 12])
            .style(theme::panel),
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
        let Some(l) = self.line() else {
            col = col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let d = self.device.device();
        let c = l.check(&d);
        let in_ = d.rating();
        let posa_ok = self.cable.allows(l.method);
        let all = posa_ok && c.coordination && c.overload && c.drop_ok && c.thermal_ok;
        // Fase, neutro e protezione in monofase; tre fasi in più col neutro in trifase.
        let poles = if l.three_phase { 5 } else { 3 };
        let sez = num(
            l.section,
            if l.section < 2.0 || l.section == 2.5 {
                1
            } else {
                0
            },
        );
        let sigla = if self.cable.multicore {
            format!("{} {}G{}", self.cable.code, poles, sez)
        } else {
            format!(
                "{} {} × 1×{} mm²",
                self.cable.code,
                poles,
                num(l.section, 1)
            )
        };
        let mut k = column![title(format!("{} con {}", sigla, self.device.short()))].spacing(8);
        k = k.push(check_row(
            posa_ok,
            format!(
                "{} {}",
                self.cable.code,
                if posa_ok {
                    "adatto alla posa"
                } else {
                    "non adatto alla posa"
                }
            ),
            if posa_ok {
                self.cable.note.to_string()
            } else {
                "I cavi senza guaina vanno solo in tubo, in ambienti ordinari; interrati o \
                 all'esterno serve un cavo 0,6/1 kV con guaina, come FG16OR16."
                    .to_string()
            },
        ));
        k = k.push(check_row(
            c.coordination,
            "Ib ≤ In ≤ Iz".into(),
            format!(
                "{} ≤ {} ≤ {}",
                format_si(l.ib, "A"),
                format_si(in_, "A"),
                format_si(c.iz, "A")
            ),
        ));
        k = k.push(check_row(
            c.overload,
            "Sovraccarico: I2 ≤ 1,45 Iz".into(),
            format!(
                "{} ≤ {}",
                format_si(d.conventional_trip(), "A"),
                format_si(1.45 * c.iz, "A")
            ),
        ));
        k = k.push(check_row(
            c.drop_ok,
            format!("Caduta di tensione {} %", num(c.drop_pct, 2)),
            format!(
                "Consigliato non oltre il {} % (CEI 64-8)",
                num(DROP_LIMIT_PCT, 0)
            ),
        ));
        if let Some(i_start) = positive(&self.start) {
            let d_start = l.drop_pct_at(i_start.max(l.ib));
            k = k.push(check_row(
                d_start <= START_DROP_LIMIT_PCT,
                format!("All'avviamento {} %", num(d_start, 1)),
                format!(
                    "Con lo spunto di {} la tensione al motore scende a {}: \
                     sopra il {} % il motore fatica a partire",
                    format_si(i_start, "A"),
                    format_si(l.voltage() * (1.0 - d_start / 100.0), "V"),
                    num(START_DROP_LIMIT_PCT, 0)
                ),
            ));
        }
        k = k.push(check_row(
            c.thermal_ok,
            "Il cavo regge il corto in fondo alla linea".into(),
            format!(
                "Con {} il cavo regge {}, la protezione apre entro {}",
                format_si(c.icc_end, "A"),
                time_text(c.withstand),
                time_text(d.max_time(c.icc_end))
            ),
        ));
        k = k.push(check_row(
            c.fast_trip,
            "Intervento magnetico sul guasto".into(),
            "Non obbligatorio nel sistema TT, dove c'è il differenziale; nel sistema TN serve per i contatti indiretti.".into(),
        ));
        k = k.push(
            text(if all {
                "La linea è verificata."
            } else {
                "Qualcosa non va: prova \"Scegli sezione e protezione\"."
            })
            .size(theme::TEXT_SM)
            .style(if all {
                theme::text_accent
            } else {
                theme::text_danger
            }),
        );
        col = col.push(card(k));

        let k = column![
            title("Portata del cavo".into()),
            kv(
                if l.method == Method::Buried {
                    "Portata con terreno a 20 °C"
                } else {
                    "Portata con aria a 30 °C"
                },
                format_si(
                    c.iz / l.temperature_factor() / cable::grouping_factor(l.circuits),
                    "A"
                )
            ),
            kv("Fattore temperatura", num(l.temperature_factor(), 2)),
            kv(
                "Fattore raggruppamento",
                num(cable::grouping_factor(l.circuits), 2)
            ),
            kv("Portata Iz", format_si(c.iz, "A")),
            text(
                "Portate per cavi in rame, IEC 60364-5-52 e CEI-UNEL 35024/1. \
                 Il corto in fondo alla linea è quello minimo fase-neutro, con la \
                 formula convenzionale (80 % della tensione, conduttori caldi)."
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        ]
        .spacing(5);
        col = col.push(card(k));
        thin(iced::widget::scrollable(col)).into()
    }
}
