//! Monofase: carichi in parallelo sulla rete, potenze, fasori e rifasamento.

use iced::widget::{button, checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_core::units::format_si;
use electron_power::correction::{self, SINGLE_PHASE_UF};
use electron_power::single::{Circuit, Load, Solution};
use electron_power::Complex;

use super::phasor::{self, AngleArc, Arrow, PhasorDiagram, PowerTriangle, Quantity};
use super::{card, colored, field_row, kv, num, pf_text, plain, title, within};
use crate::rf::{field, number, positive, thin};
use crate::{icons, plot, theme, widgets, Message};

const V_COLOR: Color = theme::CHANNELS[0];
const I_COLOR: Color = theme::CHANNELS[1];
const C_COLOR: Color = phasor::Q_COLOR;
const AFTER_COLOR: Color = phasor::AFTER_COLOR;
/// Colori delle correnti dei singoli carichi.
const LOAD_COLORS: [Color; 5] = [
    Color::from_rgb(0.65, 0.55, 0.98),
    Color::from_rgb(0.98, 0.57, 0.24),
    Color::from_rgb(0.53, 0.94, 0.67),
    Color::from_rgb(0.96, 0.62, 0.80),
    Color::from_rgb(0.75, 0.80, 0.88),
];

/// Come è descritto un carico.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Power,
    Impedance,
}

impl Kind {
    const ALL: [Kind; 2] = [Kind::Power, Kind::Impedance];
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Kind::Power => "Potenza e cos φ",
            Kind::Impedance => "Impedenza R + jX",
        })
    }
}

/// Un carico tipico da aggiungere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    pub label: &'static str,
    kind: Kind,
    /// P e cos φ, oppure R e X.
    a: f64,
    b: f64,
    lagging: bool,
}

impl std::fmt::Display for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

/// Valori tipici di targa (la potenza è quella assorbita dalla rete).
pub const PRESETS: [Preset; 7] = [
    Preset {
        label: "Stufetta elettrica, 2 kW",
        kind: Kind::Power,
        a: 2000.0,
        b: 1.0,
        lagging: true,
    },
    Preset {
        label: "Motore di un compressore, 1,1 kW resi",
        kind: Kind::Power,
        a: 1450.0,
        b: 0.78,
        lagging: true,
    },
    Preset {
        label: "Lampade fluorescenti non rifasate, 500 W",
        kind: Kind::Power,
        a: 500.0,
        b: 0.5,
        lagging: true,
    },
    Preset {
        label: "Pompa sommersa, 0,75 kW",
        kind: Kind::Power,
        a: 1050.0,
        b: 0.7,
        lagging: true,
    },
    Preset {
        label: "Alimentatore con PFC, 300 W",
        kind: Kind::Power,
        a: 300.0,
        b: 0.97,
        lagging: false,
    },
    Preset {
        label: "Bobina con nucleo: R 8 Ω, X 25 Ω",
        kind: Kind::Impedance,
        a: 8.0,
        b: 25.0,
        lagging: true,
    },
    Preset {
        label: "Resistenza 26,45 Ω (2 kW a 230 V)",
        kind: Kind::Impedance,
        a: 26.45,
        b: 0.0,
        lagging: true,
    },
];

#[derive(Debug, Clone)]
pub struct Row {
    name: String,
    kind: Kind,
    p: String,
    pf: String,
    lagging: bool,
    r: String,
    x: String,
}

impl Row {
    fn from_preset(p: &Preset) -> Self {
        let (pp, pf, r, x) = match p.kind {
            Kind::Power => (plain(p.a), plain(p.b), "20".into(), "15".into()),
            Kind::Impedance => ("1000".into(), "0.8".into(), field(p.a), field(p.b)),
        };
        Row {
            name: p.label.split(',').next().unwrap_or(p.label).to_string(),
            kind: p.kind,
            p: pp,
            pf,
            lagging: p.lagging,
            r,
            x,
        }
    }

    fn load(&self) -> Option<Load> {
        match self.kind {
            Kind::Power => Some(Load::Power {
                p: number(&self.p).filter(|v| *v >= 0.0)?,
                pf: within(&self.pf, 0.05, 1.0)?,
                lagging: self.lagging,
            }),
            Kind::Impedance => {
                let z = Complex::new(number(&self.r).filter(|v| *v >= 0.0)?, number(&self.x)?);
                (z.abs() > 1e-6).then_some(Load::Impedance(z))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    V(String),
    F(String),
    Add(Preset),
    Kind(usize, Kind),
    P(usize, String),
    Pf(usize, String),
    Lagging(usize, bool),
    R(usize, String),
    X(usize, String),
    Remove(usize),
    LineR(String),
    Target(String),
    Correct(bool),
    ShowPower(bool),
}

pub struct SingleState {
    v: String,
    f: String,
    rows: Vec<Row>,
    line_r: String,
    target: String,
    correct: bool,
    show_power: bool,
}

impl Default for SingleState {
    fn default() -> Self {
        SingleState {
            v: "230".into(),
            f: "50".into(),
            rows: vec![
                Row::from_preset(&PRESETS[1]),
                Row::from_preset(&PRESETS[2]),
                Row::from_preset(&PRESETS[0]),
            ],
            line_r: "0.4".into(),
            target: "0.95".into(),
            correct: false,
            show_power: false,
        }
    }
}

/// Il rifasamento calcolato: reattiva da compensare, capacità ideale e scelta.
struct Plan {
    qc: f64,
    c: f64,
    choice: correction::Choice,
    /// Capacità effettiva dei condensatori scelti, in F.
    c_std: f64,
}

/// Messaggio dell'area di elettrotecnica per il monofase.
fn m(msg: Msg) -> Message {
    Message::Power(super::Msg::Single(msg))
}

impl SingleState {
    fn circuit(&self) -> Option<Circuit> {
        Some(Circuit {
            v: positive(&self.v)?,
            f: positive(&self.f)?,
            loads: self
                .rows
                .iter()
                .map(Row::load)
                .collect::<Option<Vec<_>>>()?,
        })
    }

    fn plan(&self, s: &Solution) -> Option<Plan> {
        let target = within(&self.target, 0.5, 1.0)?;
        let qc = correction::reactive_to_compensate(s.p(), s.q(), target);
        let c = correction::capacitance(qc, s.v, s.f);
        let choice = correction::choose(c * 1e6, &SINGLE_PHASE_UF);
        Some(Plan {
            qc,
            c,
            c_std: choice.total * 1e-6,
            choice,
        })
    }

    /// Il circuito senza e con il condensatore scelto.
    fn solve(&self) -> Option<(Solution, Option<(Plan, Solution)>)> {
        let c = self.circuit()?;
        let before = c.solve();
        let after = self.plan(&before).map(|plan| {
            let mut c2 = c.clone();
            if plan.c_std > 0.0 {
                c2.loads.push(Load::Capacitor(plan.c_std));
            }
            let s = c2.solve();
            (plan, s)
        });
        Some((before, after))
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::V(s) => self.v = s,
            Msg::F(s) => self.f = s,
            Msg::Add(p) => {
                if self.rows.len() < LOAD_COLORS.len() {
                    self.rows.push(Row::from_preset(&p));
                }
            }
            Msg::Kind(i, k) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.kind = k;
                }
            }
            Msg::P(i, s) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.p = s;
                }
            }
            Msg::Pf(i, s) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.pf = s;
                }
            }
            Msg::Lagging(i, b) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.lagging = b;
                }
            }
            Msg::R(i, s) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.r = s;
                }
            }
            Msg::X(i, s) => {
                if let Some(r) = self.rows.get_mut(i) {
                    r.x = s;
                }
            }
            Msg::Remove(i) => {
                if i < self.rows.len() {
                    self.rows.remove(i);
                }
            }
            Msg::LineR(s) => self.line_r = s,
            Msg::Target(s) => self.target = s,
            Msg::Correct(b) => self.correct = b,
            Msg::ShowPower(b) => self.show_power = b,
        }
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Rete"));
        col = col.push(field_row(
            "Tensione",
            &self.v,
            positive(&self.v).is_some(),
            "V",
            |s| m(Msg::V(s)),
        ));
        col = col.push(field_row(
            "Frequenza",
            &self.f,
            positive(&self.f).is_some(),
            "Hz",
            |s| m(Msg::F(s)),
        ));
        col = col.push(field_row(
            "Resistenza della linea",
            &self.line_r,
            number(&self.line_r).is_some_and(|v| v >= 0.0),
            "Ω",
            |s| m(Msg::LineR(s)),
        ));
        col = col.push(
            text("Andata e ritorno: circa 0,4 Ω per 30 m di cavo da 2,5 mm².")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Carichi in parallelo"));
        if self.rows.is_empty() {
            col = col.push(
                text("Nessun carico: aggiungine uno dal menu.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted),
            );
        }
        for (i, r) in self.rows.iter().enumerate() {
            col = col.push(self.view_row(i, r));
        }
        col = col.push(
            pick_list(PRESETS, None::<Preset>, |p| m(Msg::Add(p)))
                .placeholder(if self.rows.len() < LOAD_COLORS.len() {
                    "Aggiungi un carico…"
                } else {
                    "Al massimo cinque carichi"
                })
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Rifasamento"));
        col = col.push(field_row(
            "cos φ da raggiungere",
            &self.target,
            within(&self.target, 0.5, 1.0).is_some(),
            "",
            |s| m(Msg::Target(s)),
        ));
        col = col.push(
            checkbox(self.correct)
                .label("Collega il condensatore in parallelo")
                .on_toggle(|b| m(Msg::Correct(b)))
                .text_size(theme::TEXT_SM),
        );
        if let Some((_, Some((plan, _)))) = self.solve() {
            let parts = if plan.choice.parts.is_empty() {
                "nessuno".to_string()
            } else {
                plan.choice
                    .parts
                    .iter()
                    .map(|v| format!("{} µF", trim(*v)))
                    .collect::<Vec<_>>()
                    .join(" + ")
            };
            col = col.push(
                container(
                    column![
                        kv("Reattiva da compensare", format_si(plan.qc, "var")),
                        kv("Capacità ideale", format_si(plan.c, "F")),
                        kv("In commercio (450 V~)", parts),
                    ]
                    .spacing(4),
                )
                .padding([8, 10])
                .width(Length::Fill)
                .style(theme::card),
            );
        }
        col.into()
    }

    fn view_row(&self, i: usize, r: &Row) -> Element<'_, Message> {
        let color = LOAD_COLORS[i % LOAD_COLORS.len()];
        let swatch = container(space())
            .width(4)
            .height(18)
            .style(move |_: &iced::Theme| {
                container::Style::default()
                    .background(color)
                    .border(iced::border::rounded(2))
            });
        let head = row![
            swatch,
            text(format!("I{}  {}", i + 1, r.name))
                .size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM)
                .width(Length::Fill),
            button(icons::icon(icons::Glyph::Close, 12.0, icons::Tone::Normal))
                .padding(3)
                .style(theme::ghost)
                .on_press(m(Msg::Remove(i))),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        let mut c = column![
            head,
            pick_list(Kind::ALL, Some(r.kind), move |k| m(Msg::Kind(i, k)))
                .width(Length::Fill)
                .padding([3, 8])
                .text_size(theme::TEXT_XS),
        ]
        .spacing(5);
        match r.kind {
            Kind::Power => {
                c = c.push(field_row(
                    "Potenza attiva",
                    &r.p,
                    number(&r.p).is_some_and(|v| v >= 0.0),
                    "W",
                    move |s| m(Msg::P(i, s)),
                ));
                c = c.push(field_row(
                    "cos φ",
                    &r.pf,
                    within(&r.pf, 0.05, 1.0).is_some(),
                    "",
                    move |s| m(Msg::Pf(i, s)),
                ));
                c = c.push(
                    checkbox(r.lagging)
                        .label("induttivo (corrente in ritardo)")
                        .on_toggle(move |b| m(Msg::Lagging(i, b)))
                        .text_size(theme::TEXT_XS),
                );
            }
            Kind::Impedance => {
                c = c.push(field_row(
                    "R",
                    &r.r,
                    number(&r.r).is_some_and(|v| v >= 0.0),
                    "Ω",
                    move |s| m(Msg::R(i, s)),
                ));
                c = c.push(field_row(
                    "X",
                    &r.x,
                    number(&r.x).is_some(),
                    "Ω",
                    move |s| m(Msg::X(i, s)),
                ));
            }
        }
        container(c)
            .padding([6, 8])
            .width(Length::Fill)
            .style(theme::card)
            .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let sol = self.solve();
        let mut d = PhasorDiagram {
            arrows: Vec::new(),
            dots: Vec::new(),
            arcs: Vec::new(),
            note: "Tensione e correnti hanno scale diverse.\nPassa sopra una punta per leggerla."
                .into(),
            hint: "Correggi i campi in rosso.".into(),
        };
        let mut triangle = PowerTriangle {
            p: 0.0,
            q: 0.0,
            q_after: None,
            hint: "Aggiungi un carico.".into(),
        };
        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "s",
            y_unit: if self.show_power { "W" } else { "V" },
            y2_unit: if self.show_power { "" } else { "A" },
            series: Vec::new(),
            header: String::new(),
            hint: "Correggi i campi in rosso.".into(),
        };
        if let Some((s, after)) = &sol {
            let after = after.as_ref().filter(|_| self.correct);
            d.arrows.push(Arrow::new(
                Complex::new(s.v, 0.0),
                Quantity::Voltage,
                V_COLOR,
                "V",
            ));
            // Correnti dei carichi testa a coda: la somma è la corrente di linea.
            let mut tip = Complex::ZERO;
            if s.i.len() > 1 {
                for (k, i) in s.i.iter().enumerate() {
                    d.arrows.push(
                        Arrow::new(
                            tip + *i,
                            Quantity::Current,
                            LOAD_COLORS[k % LOAD_COLORS.len()],
                            format!("I{}", k + 1),
                        )
                        .from(tip)
                        .thin(),
                    );
                    tip = tip + *i;
                }
            }
            if s.total_i.abs() > 1e-9 {
                d.arrows
                    .push(Arrow::new(s.total_i, Quantity::Current, I_COLOR, "I"));
                d.arcs.push(AngleArc {
                    from: 0.0,
                    to: s.total_i.arg(),
                    label: "φ".into(),
                    color: I_COLOR,
                });
            }
            if let Some((plan, s2)) = after {
                if plan.c_std > 0.0 {
                    let ic = s2.i[s2.i.len() - 1];
                    d.arrows.push(
                        Arrow::new(s.total_i + ic, Quantity::Current, C_COLOR, "Ic")
                            .from(s.total_i)
                            .thin(),
                    );
                    d.arrows
                        .push(Arrow::new(s2.total_i, Quantity::Current, AFTER_COLOR, "I'"));
                    d.arcs.push(AngleArc {
                        from: 0.0,
                        to: s2.total_i.arg(),
                        label: "φ'".into(),
                        color: AFTER_COLOR,
                    });
                }
            }
            triangle.p = s.p();
            triangle.q = s.q();
            triangle.q_after = after.map(|(_, s2)| s2.q());

            let shown = after.map(|(_, s2)| s2).unwrap_or(s);
            let w = shown.waveforms(2.0, 401);
            chart.x = w.t.clone();
            if self.show_power {
                chart.series.push(plot::Series {
                    label: "p(t)".into(),
                    values: w.p.clone(),
                    color: phasor::S_COLOR,
                    right_axis: false,
                    dashed: false,
                });
                chart.series.push(plot::Series {
                    label: "P media".into(),
                    values: vec![shown.p(); w.t.len()],
                    color: phasor::P_COLOR,
                    right_axis: false,
                    dashed: true,
                });
                chart.header = format!(
                    "p(t) oscilla a {} attorno a P",
                    format_si(2.0 * shown.f, "Hz")
                );
            } else {
                chart.series.push(plot::Series {
                    label: "v(t)".into(),
                    values: w.v,
                    color: V_COLOR,
                    right_axis: false,
                    dashed: false,
                });
                chart.series.push(plot::Series {
                    label: if after.is_some() { "i'(t)" } else { "i(t)" }.into(),
                    values: w.i,
                    color: if after.is_some() {
                        AFTER_COLOR
                    } else {
                        I_COLOR
                    },
                    right_axis: true,
                    dashed: false,
                });
                chart.header = format!(
                    "Picco = √2 × efficace · φ = {}°",
                    num(shown.phi().to_degrees(), 1)
                );
            }
        }
        let toolbar = row![
            icons::icon(icons::Glyph::Sine, 16.0, icons::Tone::Accent),
            text("Diagramma dei fasori")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            checkbox(self.show_power)
                .label("potenza istantanea")
                .on_toggle(|b| m(Msg::ShowPower(b)))
                .text_size(theme::TEXT_SM),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Fasori e potenze",
                icons::Tone::Normal,
                Some(Message::ShowSheet("fasori")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                d,
                "fasori-monofase",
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
            container(
                row![
                    crate::export::chart(triangle, "triangolo-potenze", 300, Length::Fill),
                    crate::export::chart(chart, "monofase-forme-onda", Length::Fill, Length::Fill),
                ]
                .spacing(8)
            )
            .height(210)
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
        let Some((s, after)) = self.solve() else {
            col = col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let r_line = number(&self.line_r).filter(|v| *v >= 0.0).unwrap_or(0.0);
        let summary = |head: &str, s: &Solution| {
            let i = s.total_i.abs();
            let mut c = column![
                title(head.to_string()),
                kv("Corrente di linea", format_si(i, "A")),
                kv("Potenza attiva P", format_si(s.p(), "W")),
                kv("Potenza reattiva Q", format_si(s.q(), "var")),
                kv("Potenza apparente S", format_si(s.apparent(), "VA")),
                kv("Fattore di potenza", pf_text(s.total_s)),
                kv("Sfasamento φ", format!("{}°", num(s.phi().to_degrees(), 1))),
            ]
            .spacing(5);
            if r_line > 0.0 {
                c = c.push(kv("Perdita nella linea", format_si(r_line * i * i, "W")));
                c = c.push(kv(
                    "Caduta di tensione",
                    format!("{} %", num(r_line * i * s.pf() / s.v * 100.0, 1)),
                ));
            }
            c
        };
        let mut c1 = summary("Senza rifasamento", &s);
        let pf = s.pf();
        let lagging = s.q() > 0.0;
        let (verdict, style): (&str, fn(&iced::Theme) -> text::Style) = if !lagging {
            (
                "Il carico è capacitivo: non va rifasato.",
                theme::text_secondary,
            )
        } else if pf >= 0.95 {
            ("cos φ ≥ 0,95: nessuna penale.", theme::text_accent)
        } else if pf >= 0.8 {
            (
                "cos φ sotto 0,95: oltre 16,5 kW si paga la reattiva.",
                theme::text_secondary,
            )
        } else {
            (
                "cos φ sotto 0,8: la reattiva si paga con la tariffa più alta.",
                theme::text_danger,
            )
        };
        c1 = c1.push(text(verdict).size(theme::TEXT_SM).style(style));
        col = col.push(card(c1));

        if let Some((plan, s2)) = &after {
            if plan.c_std > 0.0 {
                let mut c2 = summary(
                    &format!("Con {} in parallelo", format_si(plan.c_std, "F")),
                    s2,
                );
                let (i1, i2) = (s.total_i.abs(), s2.total_i.abs());
                if i1 > 0.0 {
                    c2 = c2.push(
                        text(format!(
                            "La corrente scende del {} % e le perdite nei cavi del {} %. \
                             P resta uguale.",
                            num((1.0 - i2 / i1) * 100.0, 0),
                            num((1.0 - (i2 / i1).powi(2)) * 100.0, 0)
                        ))
                        .size(theme::TEXT_SM)
                        .style(theme::text_accent),
                    );
                }
                if !self.correct {
                    c2 = c2.push(
                        text("Spunta \"Collega il condensatore\" per vederlo nel diagramma.")
                            .size(theme::TEXT_XS)
                            .style(theme::text_muted),
                    );
                }
                col = col.push(card(c2));
            } else {
                col = col.push(card(column![
                    title("Rifasamento".into()),
                    text("Il fattore di potenza è già sopra il valore voluto.")
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary),
                ]));
            }
        }

        let mut c3 = column![title("Carico per carico".into())].spacing(5);
        for (k, (sk, ik)) in s.s.iter().zip(&s.i).enumerate() {
            let name = self.rows.get(k).map(|r| r.name.as_str()).unwrap_or("");
            c3 = c3.push(
                text(format!("I{}  {name}", k + 1))
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM)
                    .style(colored(LOAD_COLORS[k % LOAD_COLORS.len()])),
            );
            c3 = c3.push(kv("  corrente", phasor::polar_si(*ik, "A")));
            c3 = c3.push(kv(
                "  P · Q",
                format!("{} · {}", format_si(sk.re, "W"), format_si(sk.im, "var")),
            ));
            c3 = c3.push(kv("  cos φ", pf_text(*sk)));
        }
        let sum_i: f64 = s.i.iter().map(|i| i.abs()).sum();
        if s.i.len() > 1 {
            c3 = c3.push(
                text(format!(
                    "Le correnti non si sommano in modulo: {} contro {} di linea. Si sommano \
                     le potenze attive e reattive (Boucherot).",
                    format_si(sum_i, "A"),
                    format_si(s.total_i.abs(), "A")
                ))
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
        }
        col = col.push(card(c3));
        thin(iced::widget::scrollable(col)).into()
    }
}

/// Un numero senza zeri inutili: 12,5 e non 12,50.
fn trim(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_condensatore_scelto_porta_sopra_il_cosfi_voluto() {
        let s = SingleState::default();
        let (before, after) = s.solve().expect("campi validi");
        assert!(before.pf() < 0.9, "{}", before.pf());
        let (plan, s2) = after.expect("rifasamento");
        assert!(plan.c_std >= plan.c);
        assert!(s2.pf() >= 0.95, "{}", s2.pf());
        assert!(s2.total_i.abs() < before.total_i.abs());
    }

    #[test]
    fn un_campo_sbagliato_ferma_il_calcolo() {
        let mut s = SingleState::default();
        s.update(Msg::Pf(0, "1.5".into()));
        assert!(s.solve().is_none());
    }
}
