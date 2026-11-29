//! Trifase: carico a stella o a triangolo, anche squilibrato, con il diagramma dei fasori,
//! le correnti di linea, il neutro e il rifasamento.

// Le tre fasi stanno in array paralleli: con l'indice il codice si legge meglio.
#![allow(clippy::needless_range_loop)]

use iced::widget::{button, checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_core::units::format_si;
use electron_power::correction::{self, THREE_PHASE_KVAR};
use electron_power::three::{balanced_impedance, Bank, Connection, Solution, System};
use electron_power::{omega, power_factor, Complex};

use super::phasor::{self, Arrow, Dot, PhasorDiagram, Quantity};
use super::{card, colored, field_row, kv, num, pf_text, title, within};
use crate::rf::{field, number, positive, thin};
use crate::{icons, plot, theme, widgets, Message};

/// I colori delle tre fasi e del neutro, leggibili sullo schermo scuro.
pub const PHASE_COLORS: [Color; 3] = [
    Color::from_rgb(0.984, 0.749, 0.141),
    Color::from_rgb(0.290, 0.871, 0.502),
    Color::from_rgb(0.957, 0.447, 0.714),
];
pub const NEUTRAL_COLOR: Color = Color::from_rgb(0.376, 0.647, 0.980);

/// Il collegamento nel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wiring(pub Connection);

impl Wiring {
    const ALL: [Wiring; 3] = [
        Wiring(Connection::Star { neutral: true }),
        Wiring(Connection::Star { neutral: false }),
        Wiring(Connection::Delta),
    ];
}

impl std::fmt::Display for Wiring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Connection::Star { neutral: true } => "Stella con neutro (4 fili)",
            Connection::Star { neutral: false } => "Stella senza neutro (3 fili)",
            Connection::Delta => "Triangolo (3 fili)",
        })
    }
}

/// Un esempio di carico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Example {
    pub label: &'static str,
    connection: Connection,
    /// Per fase: P (W) e cos φ induttivo; P = 0 vuol dire ramo aperto.
    phases: [(f64, f64); 3],
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

pub const EXAMPLES: [Example; 5] = [
    Example {
        label: "Motore asincrono da 7,5 kW a triangolo",
        connection: Connection::Delta,
        phases: [(2950.0, 0.84); 3],
    },
    Example {
        label: "Forno resistivo da 9 kW a stella",
        connection: Connection::Star { neutral: false },
        phases: [(3000.0, 1.0); 3],
    },
    Example {
        label: "Tre appartamenti diversi, con neutro",
        connection: Connection::Star { neutral: true },
        phases: [(3000.0, 0.95), (800.0, 0.9), (1800.0, 0.85)],
    },
    Example {
        label: "Gli stessi appartamenti con il neutro interrotto",
        connection: Connection::Star { neutral: false },
        phases: [(3000.0, 0.95), (800.0, 0.9), (1800.0, 0.85)],
    },
    Example {
        label: "Due lampade su due fasi, neutro interrotto",
        connection: Connection::Star { neutral: false },
        phases: [(100.0, 1.0), (25.0, 1.0), (0.0, 1.0)],
    },
];

#[derive(Debug, Clone)]
pub struct PhaseRow {
    on: bool,
    r: String,
    x: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    V(String),
    F(String),
    Wiring(Wiring),
    Example(Example),
    On(usize, bool),
    R(usize, String),
    X(usize, String),
    CopyFirst,
    Target(String),
    BankDelta(bool),
    Correct(bool),
}

pub struct ThreeState {
    v: String,
    f: String,
    connection: Connection,
    phases: [PhaseRow; 3],
    target: String,
    bank_delta: bool,
    correct: bool,
}

impl Default for ThreeState {
    fn default() -> Self {
        let mut s = ThreeState {
            v: "400".into(),
            f: "50".into(),
            connection: Connection::Delta,
            phases: std::array::from_fn(|_| PhaseRow {
                on: true,
                r: "0".into(),
                x: "0".into(),
            }),
            target: "0.95".into(),
            bank_delta: true,
            correct: false,
        };
        s.apply(&EXAMPLES[0]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Power(super::Msg::Three(msg))
}

/// Il rifasamento: reattiva, capacità a stella e a triangolo e condensatori in kvar.
struct Plan {
    qc: f64,
    c_star: f64,
    c_delta: f64,
    choice: correction::Choice,
    /// La reattiva che danno davvero i condensatori scelti alla tensione di rete.
    q_std: f64,
}

impl ThreeState {
    pub fn apply(&mut self, e: &Example) {
        self.connection = e.connection;
        let v = positive(&self.v).unwrap_or(400.0);
        for (k, (p, pf)) in e.phases.iter().enumerate() {
            let row = &mut self.phases[k];
            row.on = *p > 0.0;
            if *p > 0.0 {
                // La potenza di una sola fase: un terzo di quella di un carico equilibrato.
                let z = balanced_impedance(3.0 * p, *pf, true, v, e.connection);
                row.r = field(round3(z.re));
                row.x = field(round3(z.im));
            }
        }
    }

    fn system(&self, bank: Option<Bank>) -> Option<System> {
        let mut z = [None; 3];
        for (k, r) in self.phases.iter().enumerate() {
            let zr = number(&r.r).filter(|v| *v >= 0.0)?;
            let zx = number(&r.x)?;
            z[k] = r.on.then_some(Complex::new(zr, zx));
        }
        Some(System {
            v_line: positive(&self.v)?,
            f: positive(&self.f)?,
            connection: self.connection,
            z,
            bank,
        })
    }

    fn plan(&self, s: &Solution, v: f64, f: f64) -> Option<Plan> {
        let target = within(&self.target, 0.5, 1.0)?;
        let qc = correction::reactive_to_compensate(s.total.re, s.total.im, target);
        // I condensatori sono dati a 400 V e 50 Hz: a un'altra tensione rendono diverso.
        let scale = correction::bank_reactive(1.0, v, f) / 1e3;
        let choice = correction::choose(qc / 1e3 / scale, &THREE_PHASE_KVAR);
        Some(Plan {
            qc,
            c_star: correction::capacitance_star(qc, v, f),
            c_delta: correction::capacitance_delta(qc, v, f),
            q_std: correction::bank_reactive(choice.total, v, f),
            choice,
        })
    }

    #[allow(clippy::type_complexity)]
    fn solve(&self) -> Option<(System, Solution, Option<(Plan, Solution)>)> {
        let sys = self.system(None)?;
        let s = sys.solve();
        let after = self.plan(&s, sys.v_line, sys.f).map(|plan| {
            // La capacità dei condensatori scelti, nel collegamento scelto.
            let c = if self.bank_delta {
                correction::capacitance_delta(plan.q_std, sys.v_line, sys.f)
            } else {
                correction::capacitance_star(plan.q_std, sys.v_line, sys.f)
            };
            let s2 = System {
                bank: (c > 0.0).then_some(Bank {
                    c,
                    delta: self.bank_delta,
                }),
                ..sys.clone()
            }
            .solve();
            (plan, s2)
        });
        Some((sys, s, after))
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::V(s) => self.v = s,
            Msg::F(s) => self.f = s,
            Msg::Wiring(w) => self.connection = w.0,
            Msg::Example(e) => self.apply(&e),
            Msg::On(k, b) => self.phases[k % 3].on = b,
            Msg::R(k, s) => self.phases[k % 3].r = s,
            Msg::X(k, s) => self.phases[k % 3].x = s,
            Msg::CopyFirst => {
                let first = self.phases[0].clone();
                self.phases[1] = first.clone();
                self.phases[2] = first;
            }
            Msg::Target(s) => self.target = s,
            Msg::BankDelta(b) => self.bank_delta = b,
            Msg::Correct(b) => self.correct = b,
        }
    }

    fn phase_name(&self, k: usize) -> &'static str {
        match self.connection {
            Connection::Delta => ["Lato 1-2", "Lato 2-3", "Lato 3-1"][k],
            Connection::Star { .. } => ["Fase L1", "Fase L2", "Fase L3"][k],
        }
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Rete"));
        col = col.push(field_row(
            "Tensione concatenata",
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
        if let Some(v) = positive(&self.v) {
            col = col.push(
                text(format!(
                    "Tensione di fase: {} (V/√3).",
                    format_si(v / 3f64.sqrt(), "V")
                ))
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Carico"));
        col = col.push(
            pick_list(EXAMPLES, None::<Example>, |e| m(Msg::Example(e)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            pick_list(Wiring::ALL, Some(Wiring(self.connection)), |w| {
                m(Msg::Wiring(w))
            })
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        for k in 0..3 {
            let r = &self.phases[k];
            let color = PHASE_COLORS[k];
            let swatch = container(space())
                .width(4)
                .height(18)
                .style(move |_: &iced::Theme| {
                    container::Style::default()
                        .background(color)
                        .border(iced::border::rounded(2))
                });
            let mut c = column![row![
                swatch,
                text(self.phase_name(k))
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM)
                    .width(Length::Fill),
                checkbox(r.on)
                    .label("collegato")
                    .on_toggle(move |b| m(Msg::On(k, b)))
                    .text_size(theme::TEXT_XS),
            ]
            .spacing(6)
            .align_y(Alignment::Center)]
            .spacing(5);
            if r.on {
                c = c.push(field_row(
                    "R",
                    &r.r,
                    number(&r.r).is_some_and(|v| v >= 0.0),
                    "Ω",
                    move |s| m(Msg::R(k, s)),
                ));
                c = c.push(field_row(
                    "X",
                    &r.x,
                    number(&r.x).is_some(),
                    "Ω",
                    move |s| m(Msg::X(k, s)),
                ));
            } else {
                c = c.push(
                    text("Ramo aperto: non passa corrente.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
            }
            col = col.push(
                container(c)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }
        col = col.push(
            button(text("Carico equilibrato: copia la prima fase").size(theme::TEXT_XS))
                .padding([3, 8])
                .style(theme::secondary)
                .on_press(m(Msg::CopyFirst)),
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
            checkbox(self.bank_delta)
                .label("Condensatori a triangolo")
                .on_toggle(|b| m(Msg::BankDelta(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.correct)
                .label("Collega i condensatori")
                .on_toggle(|b| m(Msg::Correct(b)))
                .text_size(theme::TEXT_SM),
        );
        if let Some((_, _, Some((plan, _)))) = self.solve() {
            let parts = if plan.choice.parts.is_empty() {
                "nessuno".to_string()
            } else {
                plan.choice
                    .parts
                    .iter()
                    .map(|v| format!("{} kvar", trim(*v)))
                    .collect::<Vec<_>>()
                    .join(" + ")
            };
            col = col.push(
                container(
                    column![
                        kv("Reattiva da compensare", format_si(plan.qc, "var")),
                        kv("C per fase a stella", format_si(plan.c_star, "F")),
                        kv("C per lato a triangolo", format_si(plan.c_delta, "F")),
                        kv("In commercio (400 V)", parts),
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

    pub fn view_center(&self) -> Element<'_, Message> {
        let sol = self.solve();
        let mut d = PhasorDiagram {
            arrows: Vec::new(),
            dots: Vec::new(),
            arcs: Vec::new(),
            note: String::new(),
            hint: "Correggi i campi in rosso.".into(),
        };
        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "s",
            y_unit: "A",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: "Correggi i campi in rosso.".into(),
        };
        if let Some((sys, s0, after)) = &sol {
            let s = match after {
                Some((_, s2)) if self.correct => s2,
                _ => s0,
            };
            let muted = |c: Color| Color { a: 0.45, ..c };
            let star = matches!(sys.connection, Connection::Star { .. });
            let names = ["1", "2", "3"];
            for k in 0..3 {
                d.arrows.push(
                    Arrow::new(
                        s.e[k],
                        Quantity::Voltage,
                        if star {
                            muted(PHASE_COLORS[k])
                        } else {
                            muted(theme::SCREEN_TEXT)
                        },
                        format!("E{}", names[k]),
                    )
                    .thin(),
                );
            }
            if star {
                let shifted = s.v_shift.abs() > 1e-6 * sys.v_line;
                for k in 0..3 {
                    if sys.z[k].is_some() && shifted {
                        d.arrows.push(
                            Arrow::new(
                                s.e[k],
                                Quantity::Voltage,
                                PHASE_COLORS[k],
                                format!("V{}", names[k]),
                            )
                            .from(s.v_shift),
                        );
                    }
                }
                if shifted {
                    d.arrows.push(
                        Arrow::new(s.v_shift, Quantity::Voltage, NEUTRAL_COLOR, "")
                            .thin()
                            .dashed(),
                    );
                    d.dots.push(Dot {
                        at: s.v_shift,
                        quantity: Quantity::Voltage,
                        color: NEUTRAL_COLOR,
                        label: "N'",
                    });
                }
            } else {
                // Le concatenate, tra le punte delle tensioni di fase.
                let pairs = [(0, 1), (1, 2), (2, 0)];
                for (k, (a, b)) in pairs.iter().enumerate() {
                    d.arrows.push(
                        Arrow::new(s.e[*a], Quantity::Voltage, PHASE_COLORS[k], "")
                            .from(s.e[*b])
                            .thin(),
                    );
                }
            }
            d.dots.push(Dot {
                at: Complex::ZERO,
                quantity: Quantity::Voltage,
                color: theme::SCREEN_TEXT,
                label: "N",
            });
            for k in 0..3 {
                if s.i_line[k].abs() > 1e-9 {
                    d.arrows.push(Arrow::new(
                        s.i_line[k],
                        Quantity::Current,
                        PHASE_COLORS[k],
                        format!("I{}", names[k]),
                    ));
                }
            }
            if s.i_n.abs() > 1e-6 {
                d.arrows
                    .push(Arrow::new(s.i_n, Quantity::Current, NEUTRAL_COLOR, "IN"));
            }
            d.note = if star {
                "Tensioni di fase dal neutro N; correnti di linea.\nPassa sopra una punta per \
                 leggerla."
                    .into()
            } else {
                "Tensioni di fase e concatenate (i lati del triangolo); correnti di linea.\n\
                 Passa sopra una punta per leggerla."
                    .into()
            };

            // Correnti di linea nel tempo, su due periodi.
            let w = omega(sys.f);
            let n = 401;
            let t_end = 2.0 / sys.f;
            chart.x = (0..n).map(|i| t_end * i as f64 / (n - 1) as f64).collect();
            let wave = |z: Complex| -> Vec<f64> {
                chart_x(n, t_end)
                    .map(|t| z.abs() * 2f64.sqrt() * (w * t + z.arg()).sin())
                    .collect()
            };
            for k in 0..3 {
                chart.series.push(plot::Series {
                    label: format!("i{}", names[k]),
                    values: wave(s.i_line[k]),
                    color: PHASE_COLORS[k],
                    right_axis: false,
                    dashed: false,
                });
            }
            if matches!(sys.connection, Connection::Star { neutral: true }) {
                chart.series.push(plot::Series {
                    label: "iN".into(),
                    values: wave(s.i_n),
                    color: NEUTRAL_COLOR,
                    right_axis: false,
                    dashed: true,
                });
            }
            chart.header = "Correnti di linea istantanee".into();
        }
        let toolbar = row![
            icons::icon(icons::Glyph::ThreePhase, 16.0, icons::Tone::Accent),
            text("Diagramma dei fasori")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Sistemi trifase",
                icons::Tone::Normal,
                Some(Message::ShowSheet("trifase")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                d,
                "fasori-trifase",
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
                chart,
                "trifase-forme-onda",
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
        let Some((sys, s0, after)) = self.solve() else {
            col = col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let s = match &after {
            Some((_, s2)) if self.correct => s2,
            _ => &s0,
        };
        let e = sys.v_line / 3f64.sqrt();

        // Totali.
        let mut c = column![
            title(if self.correct && after.is_some() {
                "Totale, con il rifasamento".into()
            } else {
                "Totale".into()
            }),
            kv("Potenza attiva P", format_si(s.total.re, "W")),
            kv("Potenza reattiva Q", format_si(s.total.im, "var")),
            kv("Potenza apparente S", format_si(s.total.abs(), "VA")),
            kv("Fattore di potenza", pf_text(s.total)),
        ]
        .spacing(5);
        let neutral = matches!(sys.connection, Connection::Star { neutral: true });
        if !neutral {
            c = c.push(kv(
                "Aron W1 + W2",
                format!(
                    "{} + {}",
                    format_si(s.aron.0, "W"),
                    format_si(s.aron.1, "W")
                ),
            ));
        }
        col = col.push(card(c));

        // Correnti di linea e neutro.
        let mut c = column![title("Correnti di linea".into())].spacing(5);
        for k in 0..3 {
            c = c.push(
                row![
                    text(format!("I{}", k + 1))
                        .size(theme::TEXT_SM)
                        .style(colored(PHASE_COLORS[k]))
                        .width(Length::Fill),
                    text(phasor::polar_si(s.i_line[k], "A"))
                        .size(theme::TEXT_SM)
                        .font(theme::MONO),
                ]
                .spacing(8),
            );
        }
        if neutral {
            c = c.push(
                row![
                    text("IN (neutro)")
                        .size(theme::TEXT_SM)
                        .style(colored(NEUTRAL_COLOR))
                        .width(Length::Fill),
                    text(phasor::polar_si(s.i_n, "A"))
                        .size(theme::TEXT_SM)
                        .font(theme::MONO),
                ]
                .spacing(8),
            );
        }
        col = col.push(card(c));

        // Fase per fase: tensione, corrente, potenze.
        let mut c = column![title(match sys.connection {
            Connection::Delta => "Lato per lato".into(),
            Connection::Star { .. } => "Fase per fase".into(),
        })]
        .spacing(5);
        let mut worst: Option<(usize, f64)> = None;
        for k in 0..3 {
            c = c.push(
                text(self.phase_name(k))
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM)
                    .style(colored(PHASE_COLORS[k])),
            );
            if sys.z[k].is_none() {
                c = c.push(kv("  ", "aperto".into()));
                continue;
            }
            let v = s.v_load[k].abs();
            c = c.push(kv("  tensione", format_si(v, "V")));
            c = c.push(kv("  corrente", format_si(s.i_load[k].abs(), "A")));
            c = c.push(kv(
                "  P · Q",
                format!(
                    "{} · {}",
                    format_si(s.s_load[k].re, "W"),
                    format_si(s.s_load[k].im, "var")
                ),
            ));
            if matches!(sys.connection, Connection::Star { .. }) {
                let dev = v / e - 1.0;
                if worst.is_none_or(|(_, w)| dev.abs() > w.abs()) {
                    worst = Some((k, dev));
                }
            }
        }
        col = col.push(card(c));

        if let Connection::Star { neutral: false } = sys.connection {
            let mut c = column![
                title("Centro stella del carico".into()),
                kv("Spostamento N' − N", phasor::polar_si(s.v_shift, "V")),
            ]
            .spacing(5);
            match worst {
                Some((k, dev)) if dev.abs() > 0.1 => {
                    c = c.push(
                        text(format!(
                            "Pericolo: {} vede {} ({}{} %). Oltre il ±10 % le apparecchiature \
                             si guastano: con utenze monofase il neutro non si interrompe mai.",
                            self.phase_name(k),
                            format_si(s.v_load[k].abs(), "V"),
                            if dev > 0.0 { "+" } else { "" },
                            num(dev * 100.0, 0)
                        ))
                        .size(theme::TEXT_SM)
                        .style(theme::text_danger),
                    );
                }
                _ => {
                    c = c.push(
                        text("Con il carico equilibrato il centro stella resta sul neutro.")
                            .size(theme::TEXT_SM)
                            .style(theme::text_secondary),
                    );
                }
            }
            col = col.push(card(c));
        }

        if let Some((plan, s2)) = &after {
            let mut c = column![title("Rifasamento".into())].spacing(5);
            if plan.q_std > 0.0 {
                let i1 = s0.i_line.iter().map(|i| i.abs()).fold(0.0, f64::max);
                let i2 = s2.i_line.iter().map(|i| i.abs()).fold(0.0, f64::max);
                c = c.push(kv(
                    "Condensatori",
                    format!(
                        "{} a {}",
                        format_si(plan.q_std, "var"),
                        if self.bank_delta {
                            "triangolo"
                        } else {
                            "stella"
                        }
                    ),
                ));
                c = c.push(kv("cos φ prima", pf_text(s0.total)));
                c = c.push(kv("cos φ dopo", pf_text(s2.total)));
                c = c.push(kv(
                    "Corrente di linea più alta",
                    format!("{} → {}", format_si(i1, "A"), format_si(i2, "A")),
                ));
                if power_factor(s2.total) < 0.999 && s2.total.im < 0.0 {
                    c = c.push(
                        text("Attenzione: con questi condensatori il carico diventa capacitivo.")
                            .size(theme::TEXT_SM)
                            .style(theme::text_danger),
                    );
                }
            } else {
                c = c.push(
                    text("Il fattore di potenza è già sopra il valore voluto.")
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary),
                );
            }
            col = col.push(card(c));
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

fn chart_x(n: usize, t_end: f64) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| t_end * i as f64 / (n - 1) as f64)
}

/// Tre cifre significative.
fn round3(v: f64) -> f64 {
    if v.abs() < 1e-9 {
        return 0.0;
    }
    let k = 10f64.powi(2 - v.abs().log10().floor() as i32);
    (v * k).round() / k
}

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
    fn il_motore_di_esempio_assorbe_circa_8_8_kw() {
        let s = ThreeState::default();
        let (_, sol, after) = s.solve().expect("campi validi");
        assert!((sol.total.re - 8850.0).abs() < 60.0, "{}", sol.total.re);
        assert!((power_factor(sol.total) - 0.84).abs() < 0.01);
        let (plan, s2) = after.expect("rifasamento");
        assert!(plan.q_std >= plan.qc);
        assert!(power_factor(s2.total) >= 0.95);
    }

    #[test]
    fn il_neutro_interrotto_alza_la_tensione_della_fase_scarica() {
        let mut s = ThreeState::default();
        s.update(Msg::Example(EXAMPLES[3]));
        let (_, sol, _) = s.solve().expect("campi validi");
        let e = 400.0 / 3f64.sqrt();
        // La fase con 800 W vede molto più di 230 V.
        assert!(sol.v_load[1].abs() > 1.2 * e, "{}", sol.v_load[1].abs());
        s.update(Msg::Wiring(Wiring(Connection::Star { neutral: true })));
        let (_, sol, _) = s.solve().expect("campi validi");
        assert!((sol.v_load[1].abs() - e).abs() < 1e-6);
    }
}
