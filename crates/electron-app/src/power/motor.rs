//! Motori: asincrono trifase e in corrente continua, con le curve coppia-velocità, il
//! carico, l'avviamento (diretto, stella-triangolo, inverter) e il punto di lavoro.

use iced::widget::{checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_core::units::format_si;
use electron_power::motor::{Dc, Induction, LoadKind};

use super::phasor;
use super::{card, field_row, kv, num, plain, title, within};
use crate::rf::{number, positive, thin};
use crate::{icons, plot, theme, widgets, Message};

const MOTOR_COLOR: Color = theme::CHANNELS[1];
const LOAD_COLOR: Color = phasor::Q_COLOR;
const STAR_COLOR: Color = phasor::P_COLOR;
const CURRENT_COLOR: Color = phasor::AFTER_COLOR;

/// Il tipo di motore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Induction,
    Dc,
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Kind::Induction => "Asincrono trifase",
            Kind::Dc => "In corrente continua",
        })
    }
}

/// Come parte (e come è alimentato) il motore asincrono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Direct,
    StarDelta,
    Inverter,
}

impl Start {
    const ALL: [Start; 3] = [Start::Direct, Start::StarDelta, Start::Inverter];
}

impl std::fmt::Display for Start {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Start::Direct => "Avviamento diretto",
            Start::StarDelta => "Avviamento stella-triangolo",
            Start::Inverter => "Inverter (V/f costante)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadChoice(pub LoadKind);

impl std::fmt::Display for LoadChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            LoadKind::Constant => "Coppia costante (nastro, argano)",
            LoadKind::Quadratic => "Coppia quadratica (pompa, ventilatore)",
        })
    }
}

/// Un motore di esempio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Preset {
    Induction(&'static str, Induction, f64),
    Dc(&'static str, Dc, f64),
}

impl std::fmt::Display for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Preset::Induction(l, ..) | Preset::Dc(l, ..) => l,
        })
    }
}

const fn induction(
    r1: f64,
    x1: f64,
    r2: f64,
    x2: f64,
    xm: f64,
    deep_bar: f64,
    p_mech: f64,
) -> Induction {
    Induction {
        v_line: 400.0,
        f: 50.0,
        pole_pairs: 2,
        r1,
        x1,
        r2,
        x2,
        xm,
        deep_bar,
        p_mech,
    }
}

/// Parametri stimati perché i dati di targa somiglino a quelli dei cataloghi dei motori
/// IE3 a 4 poli (velocità, corrente, cos φ, rendimento, coppie di spunto e massima).
/// L'ultimo numero è la coppia del carico di partenza, circa quella nominale.
pub const PRESETS: [Preset; 6] = [
    Preset::Induction(
        "Asincrono 0,75 kW, 4 poli, 400 V",
        induction(10.0, 9.0, 7.0, 10.0, 200.0, 0.6, 15.0),
        5.0,
    ),
    Preset::Induction(
        "Asincrono 4 kW, 4 poli, 400 V",
        induction(1.5, 1.6, 1.0, 2.0, 48.0, 0.8, 60.0),
        26.0,
    ),
    Preset::Induction(
        "Asincrono 15 kW, 4 poli, 400 V",
        induction(0.3, 0.42, 0.22, 0.52, 13.0, 1.0, 180.0),
        98.0,
    ),
    Preset::Dc(
        "A magneti 12 V, tipo 385",
        Dc {
            v: 12.0,
            ra: 1.0,
            k: 0.0174,
            i0: 0.3,
        },
        0.02,
    ),
    Preset::Dc(
        "A magneti 12 V, tipo 775",
        Dc {
            v: 12.0,
            ra: 0.25,
            k: 0.0115,
            i0: 0.8,
        },
        0.1,
    ),
    Preset::Dc(
        "A magneti 24 V, 3000 giri/min",
        Dc {
            v: 24.0,
            ra: 0.8,
            k: 0.0764,
            i0: 0.25,
        },
        0.3,
    ),
];

#[derive(Debug, Clone)]
pub enum Msg {
    Kind(Kind),
    Preset(Preset),
    V(String),
    Vdc(String),
    F(String),
    Poles(String),
    R1(String),
    X1(String),
    R2(String),
    X2(String),
    Xm(String),
    DeepBar(String),
    PMech(String),
    Start(Start),
    InverterF(String),
    Ra(String),
    K(String),
    I0(String),
    Load(LoadChoice),
    LoadTorque(String),
    LoadOn(bool),
}

pub struct MotorState {
    kind: Kind,
    // Asincrono.
    v: String,
    f: String,
    poles: String,
    r1: String,
    x1: String,
    r2: String,
    x2: String,
    xm: String,
    deep_bar: String,
    p_mech: String,
    start: Start,
    inverter_f: String,
    // Continua.
    v_dc: String,
    ra: String,
    k: String,
    i0: String,
    // Carico.
    load: LoadKind,
    load_torque: String,
    load_on: bool,
}

impl Default for MotorState {
    fn default() -> Self {
        let mut s = MotorState {
            kind: Kind::Induction,
            v: String::new(),
            f: String::new(),
            poles: String::new(),
            r1: String::new(),
            x1: String::new(),
            r2: String::new(),
            x2: String::new(),
            xm: String::new(),
            deep_bar: String::new(),
            p_mech: String::new(),
            start: Start::Direct,
            inverter_f: "30".into(),
            v_dc: String::new(),
            ra: String::new(),
            k: String::new(),
            i0: String::new(),
            load: LoadKind::Quadratic,
            load_torque: String::new(),
            load_on: true,
        };
        s.apply(&PRESETS[3]);
        s.apply(&PRESETS[1]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Power(super::Msg::Motor(msg))
}

/// Il punto di lavoro di un motore asincrono e la velocità del carico.
struct Work {
    motor: Induction,
    slip: Option<f64>,
}

impl MotorState {
    pub fn apply(&mut self, p: &Preset) {
        match p {
            Preset::Induction(_, mo, t) => {
                self.kind = Kind::Induction;
                self.v = plain(mo.v_line);
                self.f = plain(mo.f);
                self.poles = (2 * mo.pole_pairs).to_string();
                self.r1 = plain(mo.r1);
                self.x1 = plain(mo.x1);
                self.r2 = plain(mo.r2);
                self.x2 = plain(mo.x2);
                self.xm = plain(mo.xm);
                self.deep_bar = plain(mo.deep_bar);
                self.p_mech = plain(mo.p_mech);
                self.load_torque = plain(*t);
            }
            Preset::Dc(_, d, t) => {
                self.kind = Kind::Dc;
                self.v_dc = plain(d.v);
                self.ra = plain(d.ra);
                self.k = plain(d.k);
                self.i0 = plain(d.i0);
                self.load_torque = plain(*t);
            }
        }
    }

    fn induction(&self) -> Option<Induction> {
        let poles = within(&self.poles, 2.0, 16.0)?.round() as u32;
        Some(Induction {
            v_line: positive(&self.v)?,
            f: positive(&self.f)?,
            pole_pairs: (poles / 2).max(1),
            r1: number(&self.r1).filter(|v| *v >= 0.0)?,
            x1: number(&self.x1).filter(|v| *v >= 0.0)?,
            r2: positive(&self.r2)?,
            x2: number(&self.x2).filter(|v| *v >= 0.0)?,
            xm: positive(&self.xm)?,
            deep_bar: within(&self.deep_bar, 0.0, 10.0)?,
            p_mech: number(&self.p_mech).filter(|v| *v >= 0.0)?,
        })
    }

    fn dc(&self) -> Option<Dc> {
        Some(Dc {
            v: positive(&self.v_dc)?,
            ra: positive(&self.ra)?,
            k: positive(&self.k)?,
            i0: number(&self.i0).filter(|v| *v >= 0.0)?,
        })
    }

    fn load_torque(&self) -> Option<f64> {
        if self.load_on {
            number(&self.load_torque).filter(|v| *v >= 0.0)
        } else {
            Some(0.0)
        }
    }

    /// La coppia del carico alla velocità `rpm`; la coppia scritta vale alla velocità
    /// `n_ref` (la nominale, circa).
    fn load_at(&self, t: f64, n_ref: f64, rpm: f64) -> f64 {
        self.load.torque(t, n_ref, rpm)
    }

    /// Il motore con l'alimentazione scelta (rete o inverter) e il punto di lavoro.
    fn work(&self) -> Option<Work> {
        let base = self.induction()?;
        let motor = match self.start {
            Start::Inverter => {
                let f = within(&self.inverter_f, 1.0, 400.0)?;
                // V/f costante fino alla frequenza nominale, poi tensione massima.
                let v = base.v_line * (f / base.f).min(1.0);
                base.with_supply(v, f)
            }
            _ => base,
        };
        let t = self.load_torque()?;
        // La coppia del carico è riferita alla velocità nominale della rete.
        let n_ref = base.sync_rpm() * 0.97;
        let slip = motor.slip_for_torque(|n| self.load_at(t, n_ref, n));
        Some(Work { motor, slip })
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Kind(k) => {
                self.kind = k;
                let first = PRESETS.iter().find(|p| {
                    matches!(
                        (k, p),
                        (Kind::Induction, Preset::Induction(..)) | (Kind::Dc, Preset::Dc(..))
                    )
                });
                if let Some(p) = first {
                    let p = *p;
                    self.apply(&p);
                }
            }
            Msg::Preset(p) => self.apply(&p),
            Msg::V(s) => self.v = s,
            Msg::Vdc(s) => self.v_dc = s,
            Msg::F(s) => self.f = s,
            Msg::Poles(s) => self.poles = s,
            Msg::R1(s) => self.r1 = s,
            Msg::X1(s) => self.x1 = s,
            Msg::R2(s) => self.r2 = s,
            Msg::X2(s) => self.x2 = s,
            Msg::Xm(s) => self.xm = s,
            Msg::DeepBar(s) => self.deep_bar = s,
            Msg::PMech(s) => self.p_mech = s,
            Msg::Start(s) => self.start = s,
            Msg::InverterF(s) => self.inverter_f = s,
            Msg::Ra(s) => self.ra = s,
            Msg::K(s) => self.k = s,
            Msg::I0(s) => self.i0 = s,
            Msg::Load(l) => self.load = l.0,
            Msg::LoadTorque(s) => self.load_torque = s,
            Msg::LoadOn(b) => self.load_on = b,
        }
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Motore"));
        col = col.push(
            pick_list([Kind::Induction, Kind::Dc], Some(self.kind), |k| {
                m(Msg::Kind(k))
            })
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        let presets: Vec<Preset> = PRESETS
            .iter()
            .copied()
            .filter(|p| match self.kind {
                Kind::Induction => matches!(p, Preset::Induction(..)),
                Kind::Dc => matches!(p, Preset::Dc(..)),
            })
            .collect();
        col = col.push(
            pick_list(presets, None::<Preset>, |p| m(Msg::Preset(p)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        match self.kind {
            Kind::Induction => {
                let ok = self.induction().is_some();
                col = col.push(field_row("Tensione concatenata", &self.v, ok, "V", |s| {
                    m(Msg::V(s))
                }));
                col = col.push(field_row("Frequenza", &self.f, ok, "Hz", |s| m(Msg::F(s))));
                col = col.push(field_row("Poli", &self.poles, ok, "", |s| m(Msg::Poles(s))));
                col = col.push(space::vertical().height(4));
                col = col.push(widgets::section("Circuito equivalente (per fase)"));
                for (label, value, on) in [
                    ("R1 statore", &self.r1, Msg::R1 as fn(String) -> Msg),
                    ("X1 dispersione statore", &self.x1, Msg::X1),
                    ("R2' rotore", &self.r2, Msg::R2),
                    ("X2' dispersione rotore", &self.x2, Msg::X2),
                    ("Xm magnetizzazione", &self.xm, Msg::Xm),
                ] {
                    col = col.push(field_row(label, value, ok, "Ω", move |s| m(on(s))));
                }
                col = col.push(field_row("Barre profonde", &self.deep_bar, ok, "", |s| {
                    m(Msg::DeepBar(s))
                }));
                col = col.push(field_row(
                    "Perdite meccaniche",
                    &self.p_mech,
                    ok,
                    "W",
                    |s| m(Msg::PMech(s)),
                ));
                col = col.push(
                    text(
                        "\"Barre profonde\" fa crescere R2' da fermo (R2'·(1 + k·s)): \
                         più coppia di spunto, come nei rotori veri.",
                    )
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
                );
                col = col.push(space::vertical().height(4));
                col = col.push(widgets::section("Alimentazione"));
                col = col.push(
                    pick_list(Start::ALL, Some(self.start), |s| m(Msg::Start(s)))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .text_size(theme::TEXT_SM),
                );
                if self.start == Start::Inverter {
                    col = col.push(field_row(
                        "Frequenza dell'inverter",
                        &self.inverter_f,
                        within(&self.inverter_f, 1.0, 400.0).is_some(),
                        "Hz",
                        |s| m(Msg::InverterF(s)),
                    ));
                }
            }
            Kind::Dc => {
                let ok = self.dc().is_some();
                col = col.push(field_row("Tensione", &self.v_dc, ok, "V", |s| {
                    m(Msg::Vdc(s))
                }));
                col = col.push(field_row(
                    "Resistenza d'armatura",
                    &self.ra,
                    ok,
                    "Ω",
                    |s| m(Msg::Ra(s)),
                ));
                col = col.push(field_row("Costante k", &self.k, ok, "Nm/A", |s| {
                    m(Msg::K(s))
                }));
                col = col.push(field_row("Corrente a vuoto", &self.i0, ok, "A", |s| {
                    m(Msg::I0(s))
                }));
                col = col.push(
                    text(
                        "k è sia la costante di coppia (T = k·I) sia quella di tensione \
                         (E = k·ω, con ω in rad/s).",
                    )
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
                );
            }
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Carico"));
        col = col.push(
            checkbox(self.load_on)
                .label("Collega il carico all'albero")
                .on_toggle(|b| m(Msg::LoadOn(b)))
                .text_size(theme::TEXT_SM),
        );
        if self.kind == Kind::Induction {
            col = col.push(
                pick_list(
                    [
                        LoadChoice(LoadKind::Constant),
                        LoadChoice(LoadKind::Quadratic),
                    ],
                    Some(LoadChoice(self.load)),
                    |l| m(Msg::Load(l)),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
            );
        }
        col = col.push(field_row(
            if self.kind == Kind::Induction {
                "Coppia alla velocità nominale"
            } else {
                "Coppia richiesta"
            },
            &self.load_torque,
            number(&self.load_torque).is_some_and(|v| v >= 0.0),
            "N·m",
            |s| m(Msg::LoadTorque(s)),
        ));
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let (top, bottom) = match self.kind {
            Kind::Induction => self.induction_charts(),
            Kind::Dc => self.dc_charts(),
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Motor, 16.0, icons::Tone::Accent),
            text(match self.kind {
                Kind::Induction => "Coppia e corrente in funzione della velocità",
                Kind::Dc => "Velocità e corrente in funzione della coppia",
            })
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "I motori elettrici",
                icons::Tone::Normal,
                Some(Message::ShowSheet("motori")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                top,
                "motore-caratteristica",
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
                bottom,
                "motore-curve",
                Length::Fill,
                210
            ))
            .padding([8, 12])
            .style(theme::panel),
        ]
        .into()
    }

    fn empty_chart(x_unit: &'static str, y: &'static str, y2: &'static str) -> plot::Chart {
        plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit,
            y_unit: y,
            y2_unit: y2,
            series: Vec::new(),
            header: String::new(),
            hint: "Correggi i campi in rosso.".into(),
        }
    }

    fn induction_charts(&self) -> (plot::Chart, plot::Chart) {
        let mut top = Self::empty_chart("rpm", "N·m", "A");
        let mut bottom = Self::empty_chart("N·m", "%", "");
        let (Some(w), Some(t)) = (self.work(), self.load_torque()) else {
            return (top, bottom);
        };
        let mo = w.motor;
        let base = self.induction().expect("work() l'ha già controllato");
        let n_ref = base.sync_rpm() * 0.97;
        let ns = mo.sync_rpm();
        let n = 241;
        let xs: Vec<f64> = (0..n).map(|i| ns * i as f64 / (n - 1) as f64).collect();
        let pts: Vec<_> = xs
            .iter()
            .map(|rpm| mo.at_slip((1.0 - rpm / ns).max(1e-4)))
            .collect();
        top.x = xs.clone();
        top.series.push(plot::Series {
            label: "coppia".into(),
            values: pts.iter().map(|p| p.shaft_torque.max(0.0)).collect(),
            color: MOTOR_COLOR,
            right_axis: false,
            dashed: false,
        });
        if self.start == Start::StarDelta {
            // A stella ogni fase vede V/√3: coppia e corrente di linea diventano un terzo.
            top.series.push(plot::Series {
                label: "coppia a stella".into(),
                values: pts.iter().map(|p| (p.torque / 3.0).max(0.0)).collect(),
                color: STAR_COLOR,
                right_axis: false,
                dashed: true,
            });
        }
        if self.load_on {
            top.series.push(plot::Series {
                label: "carico".into(),
                values: xs.iter().map(|r| self.load_at(t, n_ref, *r)).collect(),
                color: LOAD_COLOR,
                right_axis: false,
                dashed: false,
            });
        }
        top.series.push(plot::Series {
            label: "corrente".into(),
            values: pts.iter().map(|p| p.current).collect(),
            color: CURRENT_COLOR,
            right_axis: true,
            dashed: true,
        });
        top.header = match w.slip {
            Some(s) => {
                let p = mo.at_slip(s);
                format!(
                    "Punto di lavoro: {} giri/min, {} N·m, {} A",
                    num(p.rpm, 0),
                    num(p.shaft_torque, 1),
                    num(p.current, 1)
                )
            }
            None => "Il motore non ce la fa: la coppia del carico supera la massima".into(),
        };

        // Rendimento e cos φ al variare della coppia, fino alla coppia massima.
        let (s_max, _) = mo.breakdown();
        let mut rows = Vec::new();
        for i in 1..=160 {
            let s = s_max * i as f64 / 160.0;
            let p = mo.at_slip(s);
            if p.shaft_torque > 0.0 {
                rows.push(p);
            }
        }
        rows.sort_by(|a, b| a.shaft_torque.total_cmp(&b.shaft_torque));
        bottom.x = rows.iter().map(|p| p.shaft_torque).collect();
        bottom.series.push(plot::Series {
            label: "rendimento".into(),
            values: rows.iter().map(|p| p.efficiency * 100.0).collect(),
            color: CURRENT_COLOR,
            right_axis: false,
            dashed: false,
        });
        bottom.series.push(plot::Series {
            label: "cos φ ×100".into(),
            values: rows.iter().map(|p| p.pf * 100.0).collect(),
            color: STAR_COLOR,
            right_axis: false,
            dashed: true,
        });
        bottom.header = "Rendimento e cos φ: a vuoto o poco carico il motore lavora male".into();
        (top, bottom)
    }

    fn dc_charts(&self) -> (plot::Chart, plot::Chart) {
        let mut top = Self::empty_chart("N·m", "rpm", "A");
        let mut bottom = Self::empty_chart("N·m", "%", "W");
        let (Some(d), Some(t)) = (self.dc(), self.load_torque()) else {
            return (top, bottom);
        };
        let pts = d.curve(201);
        top.x = pts.iter().map(|p| p.torque).collect();
        top.series.push(plot::Series {
            label: "velocità".into(),
            values: pts.iter().map(|p| p.rpm).collect(),
            color: MOTOR_COLOR,
            right_axis: false,
            dashed: false,
        });
        top.series.push(plot::Series {
            label: "corrente".into(),
            values: pts.iter().map(|p| p.current).collect(),
            color: CURRENT_COLOR,
            right_axis: true,
            dashed: true,
        });
        top.header = match d.operate(|_| t) {
            Some(p) if self.load_on => format!(
                "Con {} N·m: {} giri/min, {} A",
                num(t, 3),
                num(p.rpm, 0),
                num(p.current, 2)
            ),
            Some(_) => format!("A vuoto: {} giri/min", num(d.no_load_rpm(), 0)),
            None => "Il carico supera la coppia di stallo: il motore resta fermo".into(),
        };
        bottom.x = top.x.clone();
        bottom.series.push(plot::Series {
            label: "rendimento".into(),
            values: pts.iter().map(|p| p.efficiency * 100.0).collect(),
            color: CURRENT_COLOR,
            right_axis: false,
            dashed: false,
        });
        bottom.series.push(plot::Series {
            label: "potenza resa".into(),
            values: pts.iter().map(|p| p.p_out).collect(),
            color: STAR_COLOR,
            right_axis: true,
            dashed: true,
        });
        bottom.header = "Potenza massima a metà della coppia di stallo".into();
        (top, bottom)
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
        let bad = |col: Column<'static, Message>| {
            col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            )
        };
        match self.kind {
            Kind::Induction => {
                let (Some(w), Some(t)) = (self.work(), self.load_torque()) else {
                    return thin(iced::widget::scrollable(bad(col))).into();
                };
                let mo = w.motor;
                let base = self.induction().expect("controllato");
                let n_ref = base.sync_rpm() * 0.97;
                let mut c = column![title("Punto di lavoro".into())].spacing(5);
                match w.slip {
                    Some(s) => {
                        let p = mo.at_slip(s);
                        c = c.push(kv("Velocità", format!("{} giri/min", num(p.rpm, 0))));
                        c = c.push(kv("Scorrimento", format!("{} %", num(s * 100.0, 2))));
                        c = c.push(kv("Coppia", format!("{} N·m", num(p.shaft_torque, 1))));
                        c = c.push(kv("Corrente di linea", format_si(p.current, "A")));
                        c = c.push(kv("Fattore di potenza", num(p.pf, 3)));
                        c = c.push(kv("Potenza assorbita", format_si(p.p_in, "W")));
                        c = c.push(kv("Potenza resa", format_si(p.p_out, "W")));
                        c = c.push(kv(
                            "Rendimento",
                            format!("{} %", num(p.efficiency * 100.0, 1)),
                        ));
                    }
                    None => {
                        c = c.push(
                            text("Il carico chiede più della coppia massima: il motore si ferma e assorbe la corrente di spunto finché la protezione non interviene.")
                                .size(theme::TEXT_SM)
                                .style(theme::text_danger),
                        );
                    }
                }
                col = col.push(card(c));

                let st = mo.at_slip(1.0);
                let (s_max, t_max) = mo.breakdown();
                let mut c = column![
                    title("Caratteristica".into()),
                    kv(
                        "Velocità di sincronismo",
                        format!("{} giri/min", num(mo.sync_rpm(), 0))
                    ),
                    kv(
                        "Coppia massima",
                        format!(
                            "{} N·m a {} giri/min",
                            num(t_max, 1),
                            num(mo.sync_rpm() * (1.0 - s_max), 0)
                        )
                    ),
                    kv("Coppia di spunto", format!("{} N·m", num(st.torque, 1))),
                    kv("Corrente di spunto", format_si(st.current, "A")),
                ]
                .spacing(5);
                if self.start == Start::StarDelta {
                    c = c.push(kv(
                        "Spunto a stella: coppia",
                        format!("{} N·m", num(st.torque / 3.0, 1)),
                    ));
                    c = c.push(kv(
                        "Spunto a stella: corrente",
                        format_si(st.current / 3.0, "A"),
                    ));
                }
                let spunto = if self.start == Start::StarDelta {
                    st.torque / 3.0
                } else {
                    st.torque
                };
                let need = self.load_at(t, n_ref, 0.0);
                let (msg, style): (String, fn(&iced::Theme) -> text::Style) = if spunto > need * 1.1
                {
                    (
                        format!("Parte: lo spunto ({} N·m) supera la coppia del carico da fermo ({} N·m).", num(spunto, 1), num(need, 1)),
                        theme::text_accent,
                    )
                } else {
                    (
                        format!("Non parte: lo spunto ({} N·m) non basta per il carico da fermo ({} N·m).", num(spunto, 1), num(need, 1)),
                        theme::text_danger,
                    )
                };
                c = c.push(text(msg).size(theme::TEXT_SM).style(style));
                if self.start == Start::Inverter {
                    c = c.push(
                        text(format!(
                            "Con l'inverter a {} la curva si sposta: la velocità si regola variando la frequenza, e la corrente di spunto resta vicina a quella nominale.",
                            format_si(mo.f, "Hz")
                        ))
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                    );
                }
                col = col.push(card(c));
            }
            Kind::Dc => {
                let (Some(d), Some(t)) = (self.dc(), self.load_torque()) else {
                    return thin(iced::widget::scrollable(bad(col))).into();
                };
                let mut c = column![title("Punto di lavoro".into())].spacing(5);
                match d.operate(|_| t) {
                    Some(p) => {
                        c = c.push(kv("Velocità", format!("{} giri/min", num(p.rpm, 0))));
                        c = c.push(kv("Coppia", format!("{} N·m", num(p.torque, 3))));
                        c = c.push(kv("Corrente", format_si(p.current, "A")));
                        c = c.push(kv("Potenza resa", format_si(p.p_out, "W")));
                        c = c.push(kv(
                            "Rendimento",
                            format!("{} %", num(p.efficiency * 100.0, 1)),
                        ));
                    }
                    None => {
                        c = c.push(
                            text("Il carico supera la coppia di stallo: il motore resta fermo e assorbe la corrente di stallo, che lo scalda in fretta.")
                                .size(theme::TEXT_SM)
                                .style(theme::text_danger),
                        );
                    }
                }
                col = col.push(card(c));
                let best = d
                    .curve(401)
                    .into_iter()
                    .max_by(|a, b| a.efficiency.total_cmp(&b.efficiency));
                let half = d.at_torque(d.stall_torque() / 2.0);
                let mut c = column![
                    title("Caratteristica".into()),
                    kv(
                        "Velocità a vuoto",
                        format!("{} giri/min", num(d.no_load_rpm(), 0))
                    ),
                    kv(
                        "Coppia di stallo",
                        format!("{} N·m", num(d.stall_torque(), 3))
                    ),
                    kv("Corrente di stallo", format_si(d.stall_current(), "A")),
                    kv("Potenza massima", format_si(half.p_out, "W")),
                ]
                .spacing(5);
                if let Some(b) = best {
                    c = c.push(kv(
                        "Rendimento massimo",
                        format!(
                            "{} % a {} N·m",
                            num(b.efficiency * 100.0, 1),
                            num(b.torque, 3)
                        ),
                    ));
                }
                c = c.push(
                    text("Per un motore in continua la velocità si regola con la tensione (o con il PWM): la retta si sposta in parallelo.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
                col = col.push(card(c));
            }
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pompa_di_partenza_gira_vicino_alla_nominale() {
        let s = MotorState::default();
        let w = s.work().expect("campi validi");
        let p = w.motor.at_slip(w.slip.expect("ce la fa"));
        assert!(p.rpm > 1400.0 && p.rpm < 1500.0, "{}", p.rpm);
    }

    #[test]
    fn con_l_inverter_a_25_hz_gira_a_meta() {
        let mut s = MotorState::default();
        s.update(Msg::Start(Start::Inverter));
        s.update(Msg::InverterF("25".into()));
        let w = s.work().expect("campi validi");
        let p = w.motor.at_slip(w.slip.expect("ce la fa"));
        assert!(p.rpm > 650.0 && p.rpm < 750.0, "{}", p.rpm);
    }

    #[test]
    fn i_motori_in_continua_di_esempio_hanno_senso() {
        for p in PRESETS {
            if let Preset::Dc(_, d, t) = p {
                let op = d
                    .operate(|_| t)
                    .expect("il carico di esempio è sotto lo stallo");
                assert!(op.efficiency > 0.4, "{p}: {}", op.efficiency);
            }
        }
    }
}
