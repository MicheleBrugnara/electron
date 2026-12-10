//! La sezione "Linee di trasmissione" dell'area Trasmissione.
//!
//! Tre strumenti:
//! - **Cavi**: l'impedenza caratteristica dalla geometria (coassiale, bifilare,
//!   microstriscia) e il catalogo dei cavi veri con l'attenuazione in frequenza;
//! - **Riflessioni**: un carico qualsiasi in fondo a una linea: onda stazionaria, Γ,
//!   VSWR, impedenza d'ingresso e la risposta a un gradino (come la vede un TDR);
//! - **Progetta**: la procedura guidata, dalle specifiche al cavo con i connettori.
//!
//! I calcoli sono in `electron_rf::tline` e in `electron_guide::line`.

pub mod draw;

use std::collections::HashMap;

use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, space, text, Column,
};
use iced::{Alignment, Color, Element, Length};

use electron_guide::line::cables::{CableKind, CABLES};
use electron_guide::line::{self as gl, App, Design, Specs, Speed, STEPS};
use electron_guide::{num, Status};
use electron_rf::tline;
use electron_rf::Complex;

use crate::guide::drawings::{Curve, Dot, Plot, Rule};
use crate::guide::wizard;
use crate::power::{card, field_row, kv, title};
use crate::rf::{number, segmented, thin};
use crate::{icons, theme, widgets, Message};
use draw::{CrossSection, LinkSketch, Shape, Stage};

/// Le schede di teoria della sezione.
pub const SHEETS: &[&str] = &["linee-trasmissione", "smith"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Cables,
    Reflections,
    Design,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geom {
    Coax,
    Twin,
    Microstrip,
}

impl Geom {
    const ALL: [Geom; 3] = [Geom::Coax, Geom::Twin, Geom::Microstrip];
}

impl std::fmt::Display for Geom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Geom::Coax => "Coassiale",
            Geom::Twin => "Bifilare / doppino",
            Geom::Microstrip => "Microstriscia su PCB",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    A,
    B,
    Er,
    Target,
    F,
    Len,
    RZ0,
    RR,
    RX,
    RLen,
    RF,
    RRs,
    RVf,
    DF,
    DLen,
    DBudget,
    DPower,
    DVswr,
    DSrc,
    DMin,
    DJoints,
}

/// Un cavo del catalogo nel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CableC(pub usize);

impl std::fmt::Display for CableC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let c = &CABLES[self.0];
        write!(
            f,
            "{} · {} Ω · Ø {} mm",
            c.name,
            num(c.z0, 0),
            num(c.od_mm, 1)
        )
    }
}

/// Il cavo nella procedura: automatico o fissato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixC(pub Option<usize>);

impl std::fmt::Display for FixC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Scelta automatica"),
            Some(i) => write!(f, "{}", CableC(i)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioC(pub usize);

impl std::fmt::Display for ScenarioC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(gl::scenarios()[self.0].name)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(Tool),
    Geom(Geom),
    Num(Field, String),
    Cable(CableC),
    Synthesize,
    Preset(usize),
    Scenario(ScenarioC),
    Step(usize),
    App(App),
    Speed(Speed),
    Outdoor(bool),
    Fix(FixC),
}

fn m(msg: Msg) -> Message {
    Message::Lines(msg)
}

/// I carichi pronti dello strumento Riflessioni: nome, R, X.
const PRESETS: [(&str, &str, &str); 5] = [
    ("Adattato", "50", "0"),
    ("Aperto", "1G", "0"),
    ("Corto", "0", "0"),
    ("75 Ω", "75", "0"),
    ("Antenna 30+j40", "30", "40"),
];

pub struct LinesState {
    tool: Tool,
    geom: Geom,
    buf: HashMap<Field, String>,
    cable: usize,
    scenario: usize,
    specs: Specs,
    step: usize,
    design: Option<Design>,
}

impl Default for LinesState {
    fn default() -> Self {
        let mut s = LinesState {
            tool: Tool::Cables,
            geom: Geom::Coax,
            buf: HashMap::new(),
            cable: CABLES.iter().position(|c| c.name == "LMR-400").unwrap_or(0),
            scenario: 0,
            specs: gl::scenarios()[0].specs.clone(),
            step: 0,
            design: None,
        };
        s.set_geom_defaults();
        for (k, v) in [
            (Field::F, "868M"),
            (Field::Len, "15"),
            (Field::Target, "50"),
            (Field::RZ0, "50"),
            (Field::RR, "100"),
            (Field::RX, "0"),
            (Field::RLen, "10"),
            (Field::RF, "100M"),
            (Field::RRs, "50"),
            (Field::RVf, "0.66"),
        ] {
            s.buf.insert(k, v.into());
        }
        s.load_specs();
        s
    }
}

/// Per le schermate: lo strumento per nome (cavi, riflessioni, progetta).
pub fn tool(name: &str) -> Msg {
    Msg::Tool(match name {
        "riflessioni" => Tool::Reflections,
        "progetta" => Tool::Design,
        _ => Tool::Cables,
    })
}

/// Per le schermate: l'esempio `n` della procedura.
pub fn scenario(n: usize) -> Msg {
    Msg::Scenario(ScenarioC(n % gl::scenarios().len()))
}

/// Per le schermate: il passo `n` della procedura.
pub fn step(n: usize) -> Msg {
    Msg::Step(n)
}

/// Per le schermate: la geometria (coassiale, bifilare, microstriscia).
pub fn geom(name: &str) -> Msg {
    Msg::Geom(match name {
        "bifilare" => Geom::Twin,
        "microstriscia" => Geom::Microstrip,
        _ => Geom::Coax,
    })
}

/// Per le schermate: un carico pronto dello strumento Riflessioni.
pub fn preset(n: usize) -> Msg {
    Msg::Preset(n % PRESETS.len())
}

impl LinesState {
    fn get(&self, f: Field) -> Option<f64> {
        self.buf.get(&f).and_then(|s| number(s))
    }

    fn pos(&self, f: Field, default: f64) -> f64 {
        self.get(f).filter(|v| *v > 0.0).unwrap_or(default)
    }

    fn set(&mut self, f: Field, v: f64) {
        self.buf.insert(f, crate::rf::field(v));
    }

    fn set_geom_defaults(&mut self) {
        let (a, b, er) = match self.geom {
            Geom::Coax => ("2.95", "0.9", "2.25"),
            Geom::Twin => ("7", "1", "1.1"),
            Geom::Microstrip => ("3", "1.6", "4.4"),
        };
        self.buf.insert(Field::A, a.into());
        self.buf.insert(Field::B, b.into());
        self.buf.insert(Field::Er, er.into());
    }

    /// Le specifiche della procedura nei campi.
    fn load_specs(&mut self) {
        let s = self.specs.clone();
        self.set(Field::DF, s.f);
        self.set(Field::DLen, s.len);
        self.set(Field::DBudget, s.budget_db);
        self.set(Field::DPower, s.power_w);
        self.set(Field::DVswr, s.load_vswr);
        self.set(Field::DSrc, s.src_dbuv);
        self.set(Field::DMin, s.min_dbuv);
        self.set(Field::DJoints, s.joints as f64);
        self.design = gl::evaluate(&self.specs);
    }

    fn read_specs(&mut self) {
        let g = |st: &Self, f, lo: f64, hi: f64| st.get(f).filter(|v| *v >= lo && *v <= hi);
        if let Some(v) = g(self, Field::DF, 1e5, 20e9) {
            self.specs.f = v;
        }
        if let Some(v) = g(self, Field::DLen, 0.1, 2000.0) {
            self.specs.len = v;
        }
        if let Some(v) = g(self, Field::DBudget, 0.1, 60.0) {
            self.specs.budget_db = v;
        }
        if let Some(v) = g(self, Field::DPower, 1e-3, 5000.0) {
            self.specs.power_w = v;
        }
        if let Some(v) = g(self, Field::DVswr, 1.0, 50.0) {
            self.specs.load_vswr = v;
        }
        if let Some(v) = g(self, Field::DSrc, 0.0, 130.0) {
            self.specs.src_dbuv = v;
        }
        if let Some(v) = g(self, Field::DMin, 0.0, 130.0) {
            self.specs.min_dbuv = v;
        }
        if let Some(v) = g(self, Field::DJoints, 0.0, 20.0) {
            self.specs.joints = v.round() as u32;
        }
        self.design = gl::evaluate(&self.specs);
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Geom(g) => {
                self.geom = g;
                self.set_geom_defaults();
                self.buf.insert(
                    Field::Target,
                    match g {
                        Geom::Twin => "300".into(),
                        _ => "50".into(),
                    },
                );
            }
            Msg::Num(f, v) => {
                self.buf.insert(f, v);
                if matches!(
                    f,
                    Field::DF
                        | Field::DLen
                        | Field::DBudget
                        | Field::DPower
                        | Field::DVswr
                        | Field::DSrc
                        | Field::DMin
                        | Field::DJoints
                ) {
                    self.read_specs();
                }
            }
            Msg::Cable(c) => self.cable = c.0,
            Msg::Synthesize => {
                let z = self.pos(Field::Target, 50.0);
                let er = self.pos(Field::Er, 1.0);
                match self.geom {
                    Geom::Coax => {
                        let d_out = self.pos(Field::A, 2.95) * 1e-3;
                        self.set(Field::B, tline::coax_inner_for(z, d_out, er) * 1e3);
                    }
                    Geom::Twin => {
                        // s/d = cosh(Z0·√εr/120).
                        let d = self.pos(Field::B, 1.0);
                        self.set(Field::A, d * (z * er.sqrt() / 120.0).cosh());
                    }
                    Geom::Microstrip => {
                        let h = self.pos(Field::B, 1.6) * 1e-3;
                        self.set(Field::A, tline::microstrip_width_for(z, h, er) * 1e3);
                    }
                }
            }
            Msg::Preset(i) => {
                let (_, r, x) = PRESETS[i];
                self.buf.insert(Field::RR, r.into());
                self.buf.insert(Field::RX, x.into());
            }
            Msg::Scenario(sc) => {
                self.scenario = sc.0;
                self.specs = gl::scenarios()[sc.0].specs.clone();
                self.load_specs();
            }
            Msg::Step(n) => self.step = n.min(STEPS.len() - 1),
            Msg::App(a) => {
                self.specs.app = a;
                self.specs.cable = None;
                self.read_specs();
            }
            Msg::Speed(s) => {
                self.specs.speed = s;
                self.read_specs();
            }
            Msg::Outdoor(b) => {
                self.specs.outdoor = b;
                self.read_specs();
            }
            Msg::Fix(c) => {
                self.specs.cable = c.0;
                self.read_specs();
            }
        }
    }

    pub fn sheet(&self) -> &'static str {
        "linee-trasmissione"
    }

    pub fn title(&self) -> &'static str {
        match self.tool {
            Tool::Cables => "Trasmissione · linee · impedenza e cavi",
            Tool::Reflections => "Trasmissione · linee · riflessioni e onda stazionaria",
            Tool::Design => "Trasmissione · linee · progetta il collegamento via cavo",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.tool {
            Tool::Cables => "Cambia le misure e guarda Z0 · \"Calcola la misura\" trova la geometria per l'impedenza voluta · scegli un cavo per leggerne le perdite",
            Tool::Reflections => "Prova i carichi pronti: con il corto e l'aperto l'onda stazionaria ha zeri veri, con il carico adattato è piatta",
            Tool::Design => match self.step {
                0 => "Parti da un esempio e cambia lunghezza e frequenza · i passi si colorano con l'esito delle verifiche",
                2 => "Il punto è il cavo scelto: deve stare sotto la riga della perdita ammessa · fissa un altro cavo dal menu",
                4 => "Più il cavo è lungo, più la riflessione arriva attenuata alla radio: il VSWR in basso sembra migliore di quello vero",
                _ => "Avanti e indietro tra i passi con i pulsanti in basso",
            },
        }
    }

    // ---- Pannello sinistro ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, glyph, t: Tool| -> Element<'static, Message> {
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
            .on_press(m(Msg::Tool(t)))
            .into()
        };
        let tabs = segmented(vec![
            tab("Cavi", icons::Glyph::Cable, Tool::Cables),
            tab("Riflessioni", icons::Glyph::Wave, Tool::Reflections),
            tab("Progetta", icons::Glyph::Sparkle, Tool::Design),
        ]);
        let body: Element<'_, Message> = match self.tool {
            Tool::Cables => thin(scrollable(self.left_cables())).into(),
            Tool::Reflections => thin(scrollable(self.left_reflections())).into(),
            Tool::Design => self.left_design(),
        };
        container(column![tabs, body].spacing(10).padding(iced::Padding {
            top: 10.0,
            right: 10.0,
            bottom: 10.0,
            left: 12.0,
        }))
        .width(330)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    fn field<'a>(&self, label: &'static str, f: Field, unit: &'static str) -> Element<'a, Message> {
        let s = self.buf.get(&f).cloned().unwrap_or_default();
        let ok = number(&s).is_some_and(|v| v >= 0.0);
        field_row(label, &s, ok, unit, move |v| m(Msg::Num(f, v)))
    }

    fn hint_text<'a>(s: impl Into<String>) -> Element<'a, Message> {
        text(s.into())
            .size(theme::TEXT_XS)
            .style(theme::text_muted)
            .into()
    }

    fn left_cables(&self) -> Column<'_, Message> {
        let geom = pick_list(Geom::ALL.to_vec(), Some(self.geom), |g| m(Msg::Geom(g)))
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM);
        let (a, b, note) = match self.geom {
            Geom::Coax => (
                "D schermo",
                "d conduttore",
                "PE pieno εr 2,25 · PE espanso 1,4–1,6 · PTFE 2,1",
            ),
            Geom::Twin => (
                "s interasse",
                "d filo",
                "in aria εr ≈ 1; piattina TV ≈ 1,1; doppino di un cavo dati ≈ 2",
            ),
            Geom::Microstrip => (
                "w pista",
                "h substrato",
                "FR-4 εr ≈ 4,4 (1 GHz) · Rogers RO4350B 3,66",
            ),
        };
        let synth = button(text("Calcola la misura").size(theme::TEXT_SM))
            .padding([4, 10])
            .style(theme::secondary)
            .on_press(m(Msg::Synthesize));
        let cable = pick_list(
            (0..CABLES.len()).map(CableC).collect::<Vec<_>>(),
            Some(CableC(self.cable)),
            |c| m(Msg::Cable(c)),
        )
        .width(Length::Fill)
        .padding([5, 8])
        .text_size(theme::TEXT_SM);
        column![
            widgets::section("Geometria"),
            geom,
            self.field(a, Field::A, "mm"),
            self.field(b, Field::B, "mm"),
            self.field("εr dielettrico", Field::Er, ""),
            Self::hint_text(note),
            row![self.field("Z0 voluta", Field::Target, "Ω"),],
            row![space::horizontal(), synth],
            widgets::section("Cavo del catalogo"),
            cable,
            self.field("Frequenza", Field::F, "Hz"),
            self.field("Lunghezza", Field::Len, "m"),
            Self::hint_text(
                "Valori dei datasheet dei costruttori; per i cavi dati i limiti TIA-568."
            ),
        ]
        .spacing(8)
    }

    fn left_reflections(&self) -> Column<'_, Message> {
        let mut presets = Column::new().spacing(4);
        for (i, (name, _, _)) in PRESETS.iter().enumerate() {
            presets = presets.push(
                button(text(*name).size(theme::TEXT_SM))
                    .width(Length::Fill)
                    .padding([4, 10])
                    .style(theme::secondary)
                    .on_press(m(Msg::Preset(i))),
            );
        }
        column![
            widgets::section("Linea"),
            self.field("Z0", Field::RZ0, "Ω"),
            self.field("Lunghezza", Field::RLen, "m"),
            self.field("Fattore di velocità", Field::RVf, ""),
            self.field("Frequenza", Field::RF, "Hz"),
            widgets::section("Carico"),
            self.field("R", Field::RR, "Ω"),
            self.field("X", Field::RX, "Ω"),
            presets,
            widgets::section("Gradino (TDR)"),
            self.field("Rs generatore", Field::RRs, "Ω"),
            Self::hint_text(
                "Il gradino usa solo la parte resistiva del carico: una X diversa da zero \
                 darebbe rampe esponenziali invece di gradini.",
            ),
        ]
        .spacing(8)
    }

    fn left_design(&self) -> Element<'_, Message> {
        let s = &self.specs;
        let statuses = self
            .design
            .as_ref()
            .map(|d| d.status())
            .unwrap_or_else(|| vec![Status::Fail; STEPS.len()]);
        let stepper = wizard::stepper(&STEPS, self.step, &statuses, |i| m(Msg::Step(i)));
        let pick = |opts: Vec<ScenarioC>, sel| {
            pick_list(opts, sel, |c| m(Msg::Scenario(c)))
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM)
        };
        let mut body = Column::new().spacing(8);
        match self.step {
            0 => {
                body = body
                    .push(widgets::section("Esempio"))
                    .push(pick(
                        (0..gl::scenarios().len()).map(ScenarioC).collect(),
                        Some(ScenarioC(self.scenario)),
                    ))
                    .push(widgets::section("Applicazione"))
                    .push(
                        pick_list(App::ALL.to_vec(), Some(s.app), |a| m(Msg::App(a)))
                            .width(Length::Fill)
                            .padding([5, 8])
                            .text_size(theme::TEXT_SM),
                    );
                match s.app {
                    App::Ethernet => {
                        body = body.push(
                            pick_list(Speed::ALL.to_vec(), Some(s.speed), |v| m(Msg::Speed(v)))
                                .width(Length::Fill)
                                .padding([5, 8])
                                .text_size(theme::TEXT_SM),
                        );
                    }
                    _ => {
                        body = body.push(self.field("Frequenza", Field::DF, "Hz"));
                    }
                }
                body = body.push(self.field("Lunghezza", Field::DLen, "m"));
                match s.app {
                    App::Radio => {
                        body = body
                            .push(self.field("Potenza TX", Field::DPower, "W"))
                            .push(self.field("Perdita ammessa", Field::DBudget, "dB"))
                    }
                    App::Tv => {
                        body = body
                            .push(self.field("Livello sorgente", Field::DSrc, "dBµV"))
                            .push(self.field("Minimo alla presa", Field::DMin, "dBµV"))
                    }
                    App::Ethernet => {}
                }
                body = body.push(
                    checkbox(s.outdoor)
                        .label("posa all'esterno")
                        .on_toggle(|b| m(Msg::Outdoor(b)))
                        .text_size(theme::TEXT_SM),
                );
            }
            2 | 3 => {
                let mut opts = vec![FixC(None)];
                if let Some(d) = &self.design {
                    opts.extend(d.candidates.iter().map(|c| FixC(Some(c.index))));
                }
                body = body
                    .push(widgets::section("Cavo"))
                    .push(
                        pick_list(opts, Some(FixC(s.cable)), |c| m(Msg::Fix(c)))
                            .width(Length::Fill)
                            .padding([5, 8])
                            .text_size(theme::TEXT_SM),
                    )
                    .push(Self::hint_text(
                        "In automatico: il cavo più economico che sta nella perdita ammessa con \
                         un po' di margine, regge la potenza e va bene per la posa.",
                    ));
                if s.app != App::Ethernet {
                    body = body.push(self.field("Coppie di connettori", Field::DJoints, ""));
                }
            }
            4 => {
                if s.app != App::Ethernet {
                    body = body
                        .push(widgets::section("Carico"))
                        .push(self.field("VSWR del carico", Field::DVswr, ""))
                        .push(Self::hint_text(
                            "Dal datasheet dell'antenna, sulla banda che usi: 1,5 è buono, 2 \
                             accettabile.",
                        ));
                } else {
                    body = body.push(Self::hint_text(
                        "Nei cavi dati le riflessioni si controllano con il return loss di \
                         canale, misurato dal certificatore: basta non mescolare categorie e \
                         rispettare i raggi di curvatura.",
                    ));
                }
            }
            _ => {}
        }
        column![
            stepper,
            widgets::hrule(),
            thin(scrollable(container(body).padding(iced::Padding {
                top: 4.0,
                right: 12.0,
                bottom: 12.0,
                left: 2.0,
            }))),
            widgets::hrule(),
            wizard::nav(self.step, STEPS.len(), |i| m(Msg::Step(i))),
        ]
        .spacing(8)
        .into()
    }

    // ---- Centro ----

    pub fn view_center(&self) -> Element<'_, Message> {
        match self.tool {
            Tool::Cables => self.center_cables(),
            Tool::Reflections => self.center_reflections(),
            Tool::Design => self.center_design(),
        }
    }

    fn header<'a>(heading: String, sub: String) -> Element<'a, Message> {
        container(
            row![
                column![
                    text(heading)
                        .size(theme::TEXT_LG)
                        .font(theme::SANS_SEMIBOLD),
                    text(sub).size(theme::TEXT_SM).style(theme::text_secondary),
                ]
                .spacing(2),
                space::horizontal(),
                widgets::labeled_button(
                    icons::Glyph::Book,
                    "Linee di trasmissione",
                    icons::Tone::Normal,
                    Some(Message::ShowSheet("linee-trasmissione")),
                    theme::ghost,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .into()
    }

    /// La geometria in metri e i suoi risultati: (forma, Z0, εr efficace).
    fn geometry(&self) -> (Shape, f64, f64) {
        let a = self.pos(Field::A, 1.0) * 1e-3;
        let b = self.pos(Field::B, 1.0) * 1e-3;
        let er = self.pos(Field::Er, 1.0);
        match self.geom {
            Geom::Coax => {
                let (d_out, d_in) = (a.max(b * 1.01), b);
                (
                    Shape::Coax {
                        d_in,
                        d_out,
                        od: d_out * 1.7,
                    },
                    tline::coax_z0(d_out, d_in, er),
                    er,
                )
            }
            Geom::Twin => (
                Shape::Twin { s: a.max(b), d: b },
                tline::twin_z0(a, b, er),
                er,
            ),
            Geom::Microstrip => {
                let (z, ee) = tline::microstrip(a, b, er);
                (Shape::Microstrip { w: a, h: b }, z, ee)
            }
        }
    }

    fn center_cables(&self) -> Element<'_, Message> {
        let (shape, z0, ee) = self.geometry();
        let vf = tline::velocity_factor(ee);
        let section = CrossSection {
            shape,
            header: format!("Sezione · {}", self.geom),
            notes: vec![
                format!("Z0 = {} Ω", num(z0, 1)),
                format!("εr eff = {}   v = {} c", num(ee, 2), num(vf, 3)),
            ],
        };
        let c = &CABLES[self.cable];
        let f = self.pos(Field::F, 100e6);
        let plot = self.loss_plot(c.kind, Some(self.cable), f, None, 100.0);
        column![
            Self::header(
                "Impedenza e cavi".into(),
                "La geometria decide Z0; il cavo vero aggiunge le perdite".into()
            ),
            container(crate::export::chart(
                section,
                "sezione-linea",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(2))
            .padding([0, 14]),
            container(crate::export::chart(
                plot,
                "attenuazione-cavi",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(3))
            .padding(14),
        ]
        .height(Length::Fill)
        .into()
    }

    /// L'attenuazione in frequenza dei cavi dello stesso tipo; `hl` in evidenza.
    /// `len` in metri: 100 per i dB/100 m.
    fn loss_plot(
        &self,
        kind: CableKind,
        hl: Option<usize>,
        f: f64,
        budget: Option<f64>,
        len: f64,
    ) -> Plot {
        let (f_lo, f_hi) = match kind {
            CableKind::Coax => (10e6, 6e9),
            CableKind::TwistedPair => (1e6, 500e6),
        };
        let z0 = hl.map(|i| CABLES[i].z0);
        let mut curves = Vec::new();
        let mut y_max: f64 = 1.0;
        let palette = [
            Color::from_rgb(0.56, 0.78, 1.0),
            Color::from_rgb(0.98, 0.6, 0.3),
            Color::from_rgb(0.5, 0.85, 0.55),
            Color::from_rgb(0.85, 0.55, 0.95),
            Color::from_rgb(0.95, 0.45, 0.5),
            Color::from_rgb(0.4, 0.85, 0.85),
            Color::from_rgb(0.65, 0.55, 1.0),
            Color::from_rgb(0.75, 0.75, 0.8),
        ];
        let mut k = 0;
        for (i, c) in CABLES.iter().enumerate() {
            if c.kind != kind || z0.is_some_and(|z| z != c.z0) {
                continue;
            }
            let model = c.model();
            let n = 60;
            let top = c.f_max.min(f_hi);
            let pts: Vec<(f64, f64)> = (0..=n)
                .map(|j| {
                    let fr = f_lo * (top / f_lo).powf(j as f64 / n as f64);
                    (fr.log10(), model.db(fr, len))
                })
                .collect();
            if let Some(p) = pts.last() {
                y_max = y_max.max(p.1);
            }
            let strong = hl == Some(i);
            curves.push(Curve {
                label: c.name.to_string(),
                color: if strong {
                    theme::CHANNELS[0]
                } else {
                    palette[k % palette.len()]
                },
                points: pts,
                strong,
            });
            k += 1;
        }
        // Il cavo in evidenza disegnato per ultimo, sopra gli altri.
        curves.sort_by_key(|c| c.strong);
        let y_top = match budget {
            Some(b) => (b * 3.0).min(y_max).max(b * 1.5),
            // Oltre 120 dB/100 m i cavi sottili escono dal grafico: meglio leggere i buoni.
            None => y_max.min(120.0),
        };
        let step = crate::dsp::chart::nice_step(y_top, 6.0);
        let mut p = Plot::new(
            (f_lo.log10(), f_hi.log10()),
            (0.0, (y_top / step).ceil() * step),
        );
        p.x_fmt = |v| electron_guide::freq(10f64.powf(v));
        p.y_fmt = |v| format!("{} dB", num(v, 0));
        p.x_step = Some(1.0);
        p.x_label = "frequenza".into();
        p.y_label = if len == 100.0 {
            "attenuazione su 100 m".into()
        } else {
            format!("perdita su {} m", num(len, 0))
        };
        p.header = if len == 100.0 {
            "Attenuazione dei cavi (dB/100 m, scala logaritmica in frequenza)".into()
        } else {
            format!("Perdita dei cavi candidati su {} m", num(len, 0))
        };
        p.legend = true;
        p.curves = curves;
        p.rules.push(Rule {
            vertical: true,
            at: f.log10(),
            label: electron_guide::freq(f),
            color: Color::from_rgb(0.85, 0.87, 0.9),
        });
        if let Some(b) = budget {
            p.rules.push(Rule {
                vertical: false,
                at: b,
                label: format!("ammessa {} dB", num(b, 1)),
                color: Color::from_rgb(0.98, 0.45, 0.45),
            });
        }
        if let Some(i) = hl {
            let c = &CABLES[i];
            if f <= c.f_max * 1.001 {
                p.dots.push(Dot {
                    label: format!("{} dB", num(c.model().db(f, len), 1)),
                    x: f.log10(),
                    y: c.model().db(f, len),
                    color: theme::CHANNELS[0],
                });
            }
        }
        p
    }

    fn refl_values(&self) -> (tline::Line, Complex, f64, f64) {
        let z0 = self.pos(Field::RZ0, 50.0);
        let r = self.get(Field::RR).filter(|v| *v >= 0.0).unwrap_or(50.0);
        let x = self.get(Field::RX).unwrap_or(0.0);
        let line = tline::Line {
            z0,
            vf: self.pos(Field::RVf, 0.66).min(1.0),
            db_per_m: 0.0,
            len: self.pos(Field::RLen, 10.0),
        };
        let f = self.pos(Field::RF, 100e6);
        let rs = self.get(Field::RRs).filter(|v| *v >= 0.0).unwrap_or(50.0);
        (line, Complex::new(r, x), f, rs)
    }

    fn center_reflections(&self) -> Element<'_, Message> {
        let (line, zl, f, rs) = self.refl_values();
        let lambda = tline::wavelength(f, line.vf);
        // Onda stazionaria: dal generatore (sinistra) al carico (destra).
        let sw = line.standing_wave(zl, f, 400);
        let peak = sw.iter().fold(0.0f64, |a, p| a.max(p.1)).max(1.0);
        let pts: Vec<(f64, f64)> = sw.iter().map(|(x, v)| (line.len - x, *v)).collect();
        let mut p = Plot::new((0.0, line.len), (0.0, (peak * 1.15).max(2.0)));
        p.header = format!(
            "Onda stazionaria a {} · λ sulla linea = {} m · la linea è lunga {} λ",
            electron_guide::freq(f),
            num(lambda, 2),
            num(line.len / lambda, 2)
        );
        p.x_fmt = |v| format!("{} m", num(v, 1));
        p.y_fmt = |v| num(v, 1);
        p.x_label = "dal generatore al carico".into();
        p.y_label = "|V| / |V+|".into();
        p.curves.push(Curve {
            label: "|V(x)|".into(),
            color: theme::CHANNELS[0],
            points: pts,
            strong: true,
        });
        p.rules.push(Rule {
            vertical: false,
            at: 1.0,
            label: "adattato".into(),
            color: Color::from_rgb(0.6, 0.62, 0.68),
        });
        // Il gradino.
        let rl = if zl.re > 1e8 { f64::INFINITY } else { zl.re };
        let t_max = 10.0;
        let r = tline::step_response(1.0, rs, line.z0, rl, 1.0, t_max);
        let td = line.delay() * 1e9;
        let to_ns = |v: &Vec<(f64, f64)>| -> Vec<(f64, f64)> {
            v.iter().map(|(t, y)| (t * td, *y)).collect()
        };
        let src = to_ns(&r.at_source);
        let ld = to_ns(&r.at_load);
        let (lo, hi) = src
            .iter()
            .chain(ld.iter())
            .fold((0.0f64, 1.0f64), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let mut q = Plot::new((0.0, t_max * td), (lo.min(0.0) - 0.1, hi + 0.15));
        q.header = format!(
            "Gradino da 1 V · Γs = {} · ΓL = {} · un passaggio dura T = {} ns",
            num(r.gamma_s, 2),
            num(r.gamma_l, 2),
            num(td, 1)
        );
        q.x_fmt = |v| format!("{} ns", num(v, 0));
        q.y_fmt = |v| format!("{} V", num(v, 1));
        q.x_label = "tempo".into();
        q.y_label = "tensione".into();
        q.legend = true;
        q.curves.push(Curve {
            label: "al generatore (TDR)".into(),
            color: theme::CHANNELS[1],
            points: src,
            strong: true,
        });
        q.curves.push(Curve {
            label: "al carico".into(),
            color: theme::CHANNELS[0],
            points: ld,
            strong: true,
        });
        q.rules.push(Rule {
            vertical: false,
            at: r.v_final,
            label: format!("regime {} V", num(r.v_final, 2)),
            color: Color::from_rgb(0.6, 0.62, 0.68),
        });
        column![
            Self::header(
                "Riflessioni".into(),
                "Un carico diverso da Z0 rimanda indietro parte dell'onda".into()
            ),
            container(crate::export::chart(
                p,
                "onda-stazionaria",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(1))
            .padding([0, 14]),
            container(crate::export::chart(
                q,
                "gradino-tdr",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(1))
            .padding(14),
        ]
        .height(Length::Fill)
        .into()
    }

    fn center_design(&self) -> Element<'_, Message> {
        let Some(d) = &self.design else {
            return container(
                text("Nessun cavo del catalogo va bene per questa applicazione.")
                    .size(theme::TEXT_MD)
                    .style(theme::text_secondary),
            )
            .padding(24)
            .into();
        };
        let st = STEPS[self.step];
        let s = &self.specs;
        let c = d.chosen.cable;
        let f = s.f_eval();
        let body: Element<'_, Message> = match self.step {
            0 | 5 => {
                let (unit, start, stages) = self.levels(d);
                let sketch = LinkSketch {
                    source: match s.app {
                        App::Radio => format!("Radio · {} W", num(s.power_w, 1)),
                        App::Tv => format!("Antenna · {} dBµV", num(s.src_dbuv, 0)),
                        App::Ethernet => "Switch".into(),
                    },
                    load: match s.app {
                        App::Radio => "Antenna".into(),
                        App::Tv => "Presa TV".into(),
                        App::Ethernet => "Computer / AP".into(),
                    },
                    cable: if self.step == 0 {
                        "?".into()
                    } else {
                        c.name.into()
                    },
                    length: format!("{} m · {}", num(s.len, 0), electron_guide::freq(f)),
                    stages: if self.step == 5 {
                        let mut v = vec![Stage {
                            name: "uscita".into(),
                            detail: String::new(),
                            level: start,
                        }];
                        v.extend(stages);
                        v
                    } else {
                        Vec::new()
                    },
                    unit,
                    header: if self.step == 0 {
                        "Il collegamento da progettare".into()
                    } else {
                        "La linea finita con i livelli".into()
                    },
                    floor: (s.app == App::Tv && self.step == 5).then(|| {
                        (
                            s.min_dbuv,
                            format!("minimo alla presa {} dBµV", num(s.min_dbuv, 0)),
                        )
                    }),
                };
                let mut col = column![container(crate::export::chart(
                    sketch,
                    "collegamento-cavo",
                    Length::Fill,
                    Length::Fill
                ))
                .height(Length::FillPortion(3))
                .padding([0, 14])];
                if self.step == 5 {
                    col = col.push(container(self.bom(d)).padding(14));
                }
                col.into()
            }
            1 => {
                let shape = shape_of(c);
                let section = CrossSection {
                    shape,
                    header: format!("Sezione di {} ({})", c.name, c.maker),
                    notes: vec![
                        format!("Z0 = {} Ω   v = {} c", num(c.z0, 0), num(c.vf, 2)),
                        c.build.to_string(),
                    ],
                };
                container(crate::export::chart(
                    section,
                    "sezione-cavo",
                    Length::Fill,
                    Length::Fill,
                ))
                .height(Length::Fill)
                .padding([0, 14])
                .into()
            }
            2 => {
                let plot = self.loss_plot(c.kind, Some(d.chosen.index), f, Some(s.budget()), s.len);
                column![
                    container(crate::export::chart(
                        plot,
                        "perdita-candidati",
                        Length::Fill,
                        Length::Fill
                    ))
                    .height(Length::FillPortion(3))
                    .padding([0, 14]),
                    container(self.candidates_table(d)).padding(14),
                ]
                .into()
            }
            3 => self.power_view(d),
            _ => {
                let line = tline::Line {
                    z0: c.z0,
                    vf: c.vf,
                    db_per_m: c.db_per_100m(f) / 100.0,
                    len: s.len,
                };
                let g = d.gamma_load;
                // Un carico reale con quel |Γ| (resistivo, sopra Z0).
                let zl = Complex::from(c.z0 * (1.0 + g) / (1.0 - g).max(1e-9));
                let n = 600;
                let lam = tline::wavelength(f, c.vf);
                // Con molte lunghezze d'onda l'oscillazione si disegna solo vicino al
                // carico; sul resto del cavo bastano gli inviluppi dei massimi e dei minimi.
                let zoom = d.wavelengths > 6.0;
                let near = if zoom { (3.0 * lam).min(s.len) } else { s.len };
                let osc = tline::Line { len: near, ..line };
                let sw = osc.standing_wave(zl, f, n);
                let pts: Vec<(f64, f64)> = sw.iter().map(|(x, v)| (s.len - x, *v)).collect();
                let alpha = line.gamma_prop(f).re;
                let env = |sign: f64| -> Vec<(f64, f64)> {
                    (0..=200)
                        .map(|i| {
                            let x = s.len * i as f64 / 200.0;
                            let a = (alpha * x).exp();
                            (s.len - x, (a + sign * g / a).abs())
                        })
                        .collect()
                };
                let hi = env(1.0);
                let peak = hi.iter().fold(0.0f64, |a, p| a.max(p.1));
                let mut p = Plot::new((0.0, s.len), (0.0, (peak * 1.15).max(1.5)));
                if zoom {
                    p.legend = true;
                    p.curves.push(Curve {
                        label: "massimi".into(),
                        color: Color::from_rgb(0.98, 0.6, 0.3),
                        points: hi,
                        strong: false,
                    });
                    p.curves.push(Curve {
                        label: "minimi".into(),
                        color: Color::from_rgb(0.56, 0.78, 1.0),
                        points: env(-1.0),
                        strong: false,
                    });
                }
                p.header = format!(
                    "Tensione lungo {} m di {} con VSWR {} al carico · {} lunghezze d'onda",
                    num(s.len, 0),
                    c.name,
                    num(s.load_vswr, 2),
                    num(d.wavelengths, 0)
                );
                p.x_fmt = |v| format!("{} m", num(v, 1));
                p.y_fmt = |v| num(v, 2);
                p.x_label = "dalla sorgente al carico".into();
                p.y_label = "|V| / |V+ al carico|".into();
                p.curves.push(Curve {
                    label: if zoom {
                        "|V(x)| vicino al carico".into()
                    } else {
                        "|V(x)|".into()
                    },
                    color: theme::CHANNELS[0],
                    points: pts,
                    strong: true,
                });
                container(crate::export::chart(
                    p,
                    "onda-stazionaria-cavo",
                    Length::Fill,
                    Length::Fill,
                ))
                .height(Length::Fill)
                .padding([0, 14])
                .into()
            }
        };
        column![
            Self::header(
                format!("{} · {}", self.step + 1, st.title),
                st.subtitle.into()
            ),
            body
        ]
        .height(Length::Fill)
        .into()
    }

    /// I livelli lungo la linea: unità, livello di partenza e tratti.
    fn levels(&self, d: &Design) -> (&'static str, f64, Vec<Stage>) {
        let s = &self.specs;
        let c = d.chosen.cable;
        let conn = d.chosen.connector.map(|k| k.name).unwrap_or("connettore");
        let per_joint = if s.joints > 0 {
            d.chosen.loss_conn / s.joints as f64
        } else {
            0.0
        };
        let (unit, start) = match s.app {
            App::Radio => ("dBm", 10.0 * (s.power_w * 1000.0).log10()),
            App::Tv => ("dBµV", s.src_dbuv),
            App::Ethernet => ("dB", 0.0),
        };
        let mut lv = start;
        let mut v = Vec::new();
        if s.app == App::Ethernet {
            lv -= d.chosen.loss_conn / 2.0;
            v.push(Stage {
                name: "prese e bretelle".into(),
                detail: "2 connessioni".into(),
                level: lv,
            });
            lv -= d.chosen.loss_cable;
            v.push(Stage {
                name: c.name.into(),
                detail: format!("{} m", num(s.len, 0)),
                level: lv,
            });
            lv -= d.chosen.loss_conn / 2.0;
            v.push(Stage {
                name: "prese e bretelle".into(),
                detail: "2 connessioni".into(),
                level: lv,
            });
            return (unit, start, v);
        }
        let half = s.joints / 2;
        for _ in 0..half {
            lv -= per_joint;
            v.push(Stage {
                name: conn.into(),
                detail: format!("−{} dB", num(per_joint, 2)),
                level: lv,
            });
        }
        lv -= d.chosen.loss_cable;
        v.push(Stage {
            name: c.name.into(),
            detail: format!("{} m · −{} dB", num(s.len, 0), num(d.chosen.loss_cable, 2)),
            level: lv,
        });
        for _ in half..s.joints {
            lv -= per_joint;
            v.push(Stage {
                name: conn.into(),
                detail: format!("−{} dB", num(per_joint, 2)),
                level: lv,
            });
        }
        if s.app == App::Radio && d.mismatch_db > 0.005 {
            lv -= d.mismatch_db;
            v.push(Stage {
                name: "disadattamento".into(),
                detail: format!("VSWR {}", num(s.load_vswr, 1)),
                level: lv,
            });
        }
        (unit, start, v)
    }

    fn candidates_table(&self, d: &Design) -> Element<'_, Message> {
        let mut col = column![title("Cavi candidati".into())].spacing(4);
        for c in &d.candidates {
            let chosen = c.index == d.chosen.index;
            let line = row![
                wizard::dot(if c.fits { Status::Ok } else { Status::Fail }),
                text(c.cable.name)
                    .size(theme::TEXT_SM)
                    .font(if chosen {
                        theme::SANS_SEMIBOLD
                    } else {
                        theme::SANS
                    })
                    .width(Length::FillPortion(3)),
                text(format!("{} dB", num(c.loss(), 2)))
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(2)),
                text(format!("≈ {} €", num(c.cost, 0)))
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(2)),
                text(if c.fits {
                    if chosen {
                        "scelto".to_string()
                    } else {
                        "va bene".to_string()
                    }
                } else {
                    c.why_not.clone()
                })
                .size(theme::TEXT_XS)
                .style(theme::text_muted)
                .width(Length::FillPortion(5)),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            col = col.push(
                button(line)
                    .width(Length::Fill)
                    .padding([3, 6])
                    .style(theme::list_item(chosen))
                    .on_press(m(Msg::Fix(FixC(Some(c.index))))),
            );
        }
        card(col)
    }

    fn power_view(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let c = d.chosen.cable;
        let f = s.f_eval();
        let mut col = Column::new().spacing(theme::SPACE_MD).padding([0, 14]);
        if !c.power.is_empty() && s.app == App::Radio {
            let n = 60;
            let (lo, hi) = (10e6f64, c.f_max);
            let pts: Vec<(f64, f64)> = (0..=n)
                .map(|j| {
                    let fr = lo * (hi / lo).powf(j as f64 / n as f64);
                    (fr.log10(), c.max_power(fr).unwrap_or(0.0))
                })
                .collect();
            let top = pts.iter().fold(s.power_w, |a, p| a.max(p.1));
            let step = crate::dsp::chart::nice_step(top, 6.0);
            let mut p = Plot::new((lo.log10(), hi.log10()), (0.0, (top / step).ceil() * step));
            p.header = format!("Potenza massima di {} (40 °C, carico adattato)", c.name);
            p.x_fmt = |v| electron_guide::freq(10f64.powf(v));
            p.y_fmt = |v| format!("{} W", num(v, 0));
            p.x_step = Some(1.0);
            p.x_label = "frequenza".into();
            p.y_label = "potenza".into();
            p.curves.push(Curve {
                label: "massima".into(),
                color: theme::CHANNELS[0],
                points: pts,
                strong: true,
            });
            p.rules.push(Rule {
                vertical: false,
                at: s.power_w,
                label: format!("trasmetti {} W", num(s.power_w, 1)),
                color: Color::from_rgb(0.98, 0.45, 0.45),
            });
            p.rules.push(Rule {
                vertical: true,
                at: f.log10(),
                label: electron_guide::freq(f),
                color: Color::from_rgb(0.85, 0.87, 0.9),
            });
            col = col.push(
                container(crate::export::chart(
                    p,
                    "potenza-cavo",
                    Length::Fill,
                    Length::Fill,
                ))
                .height(Length::FillPortion(3)),
            );
        }
        let conn = d.chosen.connector;
        let mut k = column![title("Posa e connettori".into())].spacing(6);
        if let Some(k2) = conn {
            k = k
                .push(kv("Connettore", k2.name.to_string()))
                .push(kv("Frequenza massima", electron_guide::freq(k2.f_max)))
                .push(kv(
                    "Perdita per coppia",
                    format!("{} dB", num(k2.loss(f), 2)),
                ))
                .push(
                    text(k2.note)
                        .size(theme::TEXT_XS)
                        .style(theme::text_secondary),
                );
        }
        k = k
            .push(kv("Diametro del cavo", format!("{} mm", num(c.od_mm, 1))))
            .push(kv(
                "Raggio minimo di curvatura",
                format!("{} mm", num(c.bend_mm, 0)),
            ))
            .push(
                text(c.build)
                    .size(theme::TEXT_XS)
                    .style(theme::text_secondary),
            );
        col = col.push(card(k));
        col.into()
    }

    fn bom(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let c = d.chosen.cable;
        let mut k = column![title("Distinta".into())].spacing(6);
        k = k.push(kv(
            &format!("{} ({})", c.name, c.maker),
            format!("{} m · ≈ {} €", num(s.len, 0), num(d.chosen.cost, 0)),
        ));
        if let Some(conn) = d.chosen.connector {
            let n = if s.app == App::Ethernet {
                2
            } else {
                s.joints.max(2)
            };
            k = k.push(kv(
                &format!("Connettore {} per Ø {} mm", conn.name, num(c.od_mm, 1)),
                format!("{n} pezzi"),
            ));
        }
        if s.outdoor && s.app != App::Ethernet {
            k = k.push(kv("Nastro autoagglomerante + isolante", "1 rotolo".into()));
        }
        k = k.push(
            text("Prezzi indicativi per confrontare i cavi; verifica sul datasheet aggiornato.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        card(k)
    }

    // ---- Risultati ----

    pub fn view_results(&self) -> Element<'_, Message> {
        let col = match self.tool {
            Tool::Cables => self.results_cables(),
            Tool::Reflections => self.results_reflections(),
            Tool::Design => self.results_design(),
        };
        thin(scrollable(col.spacing(theme::SPACE_MD).padding(
            iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            },
        )))
        .into()
    }

    fn results_cables(&self) -> Column<'_, Message> {
        let (_, z0, ee) = self.geometry();
        let vf = tline::velocity_factor(ee);
        let (l, cap) = tline::per_unit_lc(z0, vf);
        let f = self.pos(Field::F, 100e6);
        let len = self.pos(Field::Len, 10.0);
        let geo = card(
            column![
                title(format!("{}", self.geom)),
                kv("Impedenza caratteristica", format!("{} Ω", num(z0, 1))),
                kv("εr efficace", num(ee, 3)),
                kv("Fattore di velocità", format!("{} c", num(vf, 3))),
                kv(
                    "Ritardo",
                    format!("{} ns/m", num(tline::delay_per_m(vf) * 1e9, 2))
                ),
                kv("Induttanza", format!("{} nH/m", num(l * 1e9, 0))),
                kv("Capacità", format!("{} pF/m", num(cap * 1e12, 1))),
                kv(
                    "λ sulla linea a f",
                    format!("{} cm", num(tline::wavelength(f, vf) * 100.0, 1))
                ),
            ]
            .spacing(6),
        );
        let c = &CABLES[self.cable];
        let loss100 = c.db_per_100m(f);
        let mut k = column![title(format!("{} · {}", c.name, c.maker))]
            .spacing(6)
            .push(kv("Impedenza", format!("{} Ω", num(c.z0, 0))))
            .push(kv("Fattore di velocità", num(c.vf, 2)))
            .push(kv("Diametro", format!("{} mm", num(c.od_mm, 1))))
            .push(kv(
                &format!("Attenuazione a {}", electron_guide::freq(f)),
                format!("{} dB/100 m", num(loss100, 1)),
            ))
            .push(kv(
                &format!("Su {} m", num(len, 0)),
                format!(
                    "{} dB ({} % esce)",
                    num(loss100 * len / 100.0, 2),
                    num(100.0 * 10f64.powf(-loss100 * len / 1000.0), 0)
                ),
            ));
        if let Some(p) = c.max_power(f) {
            k = k.push(kv("Potenza massima", format!("{} W", num(p, 0))));
        }
        if f > c.f_max {
            k = k.push(
                text(format!(
                    "Fuori banda: il cavo si usa fino a {}.",
                    electron_guide::freq(c.f_max)
                ))
                .size(theme::TEXT_XS)
                .style(theme::text_danger),
            );
        }
        k = k
            .push(
                text(c.build)
                    .size(theme::TEXT_XS)
                    .style(theme::text_secondary),
            )
            .push(
                text(c.uses)
                    .size(theme::TEXT_XS)
                    .style(theme::text_secondary),
            )
            .push(
                text(c.source)
                    .size(theme::TEXT_XS)
                    .style(theme::text_accent),
            );
        let m1 = c.model();
        let why = wizard::explain(
            "Perché",
            vec![
                format!(
                    "Z0 dipende solo dal rapporto tra le misure e dal dielettrico: un \
                     coassiale da {} Ω esiste in tutti i diametri. Il diametro decide le \
                     perdite e la potenza.",
                    num(z0, 0)
                ),
                format!(
                    "Il modello del datasheet è {}·√f + {}·f dB/100 m (f in MHz): il primo \
                     termine è il rame (effetto pelle, cresce come √f), il secondo il \
                     dielettrico (cresce come f).",
                    num(m1.k1, 3),
                    num(m1.k2, 4)
                ),
                "Ogni 3 dB persi dimezzano la potenza; ogni 10 dB la dividono per dieci.".into(),
            ],
        );
        column![geo, card(k), why]
    }

    fn results_reflections(&self) -> Column<'_, Message> {
        let (line, zl, f, rs) = self.refl_values();
        let g = tline::gamma(zl, line.z0);
        let ga = g.abs();
        let zin = line.input_impedance(zl, f);
        let open = zl.re > 1e8;
        let fmt_z = |z: Complex| {
            if z.re.abs() > 1e7 || z.im.abs() > 1e7 {
                "∞".to_string()
            } else {
                format!(
                    "{} {} j{} Ω",
                    num(z.re, 1),
                    if z.im < 0.0 { "−" } else { "+" },
                    num(z.im.abs(), 1)
                )
            }
        };
        let k = card(
            column![
                title("Al carico".into()),
                kv("Carico", if open { "aperto".into() } else { fmt_z(zl) }),
                kv(
                    "Γ",
                    format!("{} ∠ {}°", num(ga, 3), num(g.arg().to_degrees(), 1))
                ),
                kv(
                    "VSWR",
                    if ga >= 0.9999 {
                        "∞".into()
                    } else {
                        num(tline::vswr(ga), 2)
                    }
                ),
                kv(
                    "Return loss",
                    if ga < 1e-6 {
                        "∞".into()
                    } else {
                        format!("{} dB", num(tline::return_loss(ga), 1))
                    }
                ),
                kv("Potenza riflessa", format!("{} %", num(ga * ga * 100.0, 1))),
                kv(
                    "Perdita per disadattamento",
                    if ga >= 0.9999 {
                        "tutta".into()
                    } else {
                        format!("{} dB", num(tline::mismatch_loss(ga), 2))
                    }
                ),
            ]
            .spacing(6),
        );
        let lam = tline::wavelength(f, line.vf);
        let k2 = card(
            column![
                title("All'ingresso della linea".into()),
                kv("Zin", fmt_z(zin)),
                kv(
                    "Lunghezza elettrica",
                    format!(
                        "{} λ ({}°)",
                        num(line.len / lam, 3),
                        num(360.0 * (line.len / lam).fract(), 0)
                    )
                ),
                kv("Ritardo", format!("{} ns", num(line.delay() * 1e9, 1))),
                kv(
                    "Gradino lanciato",
                    format!("{} V", num(line.z0 / (rs + line.z0), 2))
                ),
            ]
            .spacing(6),
        );
        let why = wizard::explain(
            "Perché",
            vec![
                "Γ = (ZL − Z0)/(ZL + Z0): con il carico uguale a Z0 non torna niente, con un \
                 corto torna tutto capovolto (Γ = −1), con un aperto torna tutto uguale \
                 (Γ = +1)."
                    .into(),
                "Onda diretta e riflessa si sommano: dove sono in fase la tensione è \
                 1 + |Γ|, dove sono in opposizione 1 − |Γ|. Massimi e minimi distano λ/4; il \
                 loro rapporto è il VSWR."
                    .into(),
                "Nel tempo, un gradino arriva al carico dopo T, la riflessione torna al \
                 generatore dopo 2T: un TDR legge così dove sono i guasti in un cavo \
                 (distanza = v·t/2)."
                    .into(),
            ],
        );
        column![k, k2, why]
    }

    fn results_design(&self) -> Column<'_, Message> {
        let Some(d) = &self.design else {
            return column![wizard::verdict(
                Status::Fail,
                "Nessun cavo possibile".into(),
                "Il catalogo non ha cavi per questa applicazione.".into()
            )];
        };
        let s = &self.specs;
        let worst = Status::worst(d.checks.iter().map(|c| c.status));
        let c = d.chosen.cable;
        let line = match worst {
            Status::Fail => format!("{}: qualcosa non va", c.name),
            _ => format!("{} va bene", c.name),
        };
        let sub = format!(
            "{} dB su {} m · {}",
            num(d.chosen.loss(), 2),
            num(s.len, 0),
            match d.checks.iter().filter(|c| c.status != Status::Ok).count() {
                0 => "tutte le verifiche superate".to_string(),
                1 => "una verifica da guardare".to_string(),
                n => format!("{n} verifiche da guardare"),
            }
        );
        let mut col = Column::new();
        col = col.push(wizard::verdict(worst, line, sub));
        col = col.push(self.key_numbers(d));
        let checks: Vec<&electron_guide::Check> =
            d.checks.iter().filter(|c| c.step == self.step).collect();
        col = col.push(wizard::checks_card("Verifiche di questo passo", &checks));
        col = col.push(wizard::explain("Perché", self.explanation(d)));
        col
    }

    fn key_numbers(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let c = d.chosen.cable;
        let f = s.f_eval();
        let mut k = column![title("Numeri chiave".into())].spacing(6);
        k = k
            .push(kv("Frequenza", electron_guide::freq(f)))
            .push(kv("Perdita ammessa", format!("{} dB", num(s.budget(), 1))))
            .push(kv(
                "Perdita della linea",
                format!("{} dB", num(d.chosen.loss(), 2)),
            ));
        match s.app {
            App::Radio => {
                k = k.push(kv(
                    "Potenza all'antenna",
                    format!(
                        "{} W di {}",
                        num(d.p_load_w, if d.p_load_w < 1.0 { 3 } else { 1 }),
                        num(s.power_w, 1)
                    ),
                ));
            }
            App::Tv => {
                k = k.push(kv(
                    "Livello alla presa",
                    format!("{} dBµV", num(d.out_dbuv, 1)),
                ));
            }
            App::Ethernet => {}
        }
        k = k
            .push(kv("Ritardo", format!("{} ns", num(d.delay_ns, 0))))
            .push(kv(
                "Cavo",
                format!("{} · ≈ {} €", c.name, num(d.chosen.cost, 0)),
            ));
        card(k)
    }

    fn explanation(&self, d: &Design) -> Vec<String> {
        let s = &self.specs;
        let c = d.chosen.cable;
        let f = s.f_eval();
        let lam = tline::wavelength(f, c.vf);
        match self.step {
            0 => vec![
                format!(
                    "A {} la lunghezza d'onda nel cavo è {} cm: {} m di cavo sono {} \
                     lunghezze d'onda. Quando il cavo è lungo più di circa λ/10 non è più \
                     un semplice filo: è una linea di trasmissione e conta la sua impedenza.",
                    electron_guide::freq(f),
                    num(lam * 100.0, 1),
                    num(s.len, 0),
                    num(s.len / lam, 0)
                ),
                match s.app {
                    App::Radio => format!(
                        "Ogni dB perso nel cavo è un dB in meno di EIRP in trasmissione e un \
                         dB in più di cifra di rumore in ricezione: con {} dB ammessi arriva \
                         all'antenna il {} % della potenza.",
                        num(s.budget_db, 1),
                        num(100.0 * 10f64.powf(-s.budget_db / 10.0), 0)
                    ),
                    App::Tv => format!(
                        "La TV vuole almeno {} dBµV alla presa (CEI 100-7): con {} dBµV alla \
                         sorgente puoi perdere {} dB tra cavo, partitori e prese.",
                        num(s.min_dbuv, 0),
                        num(s.src_dbuv, 0),
                        num(s.budget(), 0)
                    ),
                    App::Ethernet => format!(
                        "{} chiede al canale una banda di {}: la norma fissa la perdita \
                         massima a quella frequenza ({} dB su 100 m).",
                        s.speed.label(),
                        electron_guide::freq(f),
                        num(s.budget(), 1)
                    ),
                },
            ],
            1 => vec![
                match s.app {
                    App::Radio => "50 Ω è un compromesso storico: un coassiale in aria ha la \
                                   minima perdita verso 77 Ω e la massima potenza verso 30 Ω. \
                                   50 sta in mezzo, e radio, antenne e strumenti lo usano tutti."
                        .to_string(),
                    App::Tv => "75 Ω è vicino al minimo di perdita: in ricezione la potenza è \
                                poca e conta solo attenuare il meno possibile."
                        .to_string(),
                    App::Ethernet => "Le coppie ritorte sono linee bilanciate da 100 Ω: il \
                                      ricevitore legge la differenza tra i due fili, così i \
                                      disturbi che entrano uguali su entrambi si cancellano."
                        .to_string(),
                },
                format!(
                    "Il fattore di velocità {} vuol dire che il segnale viaggia al {} % della \
                     luce: nel dielettrico εr ≈ {}.",
                    num(c.vf, 2),
                    num(c.vf * 100.0, 0),
                    num(1.0 / (c.vf * c.vf), 2)
                ),
            ],
            2 => {
                let m1 = c.model();
                vec![
                    format!(
                        "{} a {} perde {} dB/100 m, quindi {} dB su {} m; i connettori \
                         aggiungono {} dB.",
                        c.name,
                        electron_guide::freq(f),
                        num(c.db_per_100m(f), 1),
                        num(d.chosen.loss_cable, 2),
                        num(s.len, 0),
                        num(d.chosen.loss_conn, 2)
                    ),
                    format!(
                        "La perdita cresce con √f (rame, {} · √f) e con f (dielettrico, {} · f): \
                         a frequenza doppia un cavo perde circa il 40 % in più.",
                        num(m1.k1, 3),
                        num(m1.k2, 4)
                    ),
                    "Un cavo più grosso perde meno perché il rame ha più superficie, ma costa, \
                     pesa e si piega meno: la procedura prende il più economico che basta."
                        .into(),
                ]
            }
            3 => vec![
                "La potenza massima del cavo non è quella che lo brucia subito: è quella che \
                 porta il dielettrico alla temperatura massima. Cala con la frequenza perché \
                 le perdite crescono."
                    .into(),
                format!(
                    "Il connettore {} va bene fino a {}: oltre, nascono modi superiori e la \
                     perdita sale di colpo.",
                    d.chosen.connector.map(|k| k.name).unwrap_or("—"),
                    d.chosen
                        .connector
                        .map(|k| electron_guide::freq(k.f_max))
                        .unwrap_or_default()
                ),
                format!(
                    "Non piegare sotto {} mm: il dielettrico si schiaccia, Z0 cambia in quel \
                     punto e nasce una riflessione.",
                    num(c.bend_mm, 0)
                ),
            ],
            4 => vec![
                format!(
                    "Con VSWR {} al carico |Γ| = {}: torna indietro il {} % della potenza, \
                     cioè {} dB persi per disadattamento.",
                    num(s.load_vswr, 2),
                    num(d.gamma_load, 3),
                    num(d.gamma_load * d.gamma_load * 100.0, 1),
                    num(d.mismatch_db, 2)
                ),
                format!(
                    "La riflessione percorre il cavo due volte: arriva alla sorgente \
                     attenuata di 2 × {} dB, e il VSWR letto lì scende a {}. Un rosmetro in \
                     stazione con un cavo lungo dice sempre che va tutto bene.",
                    num(d.chosen.loss(), 2),
                    num(d.vswr_in, 2)
                ),
                "Lungo il cavo la tensione oscilla tra massimi e minimi distanti λ/4: con \
                 VSWR alto i massimi stressano dielettrico e PA."
                    .into(),
            ],
            _ => vec![
                "Il grafico dei livelli somma tutto: connettori, cavo e disadattamento. Lo \
                 stesso numero va nel bilancio del collegamento radio come perdita del cavo."
                    .into(),
                "Prima di posare: prova il cavo con i connettori montati (un analizzatore \
                 d'antenna o un NanoVNA misurano perdita e return loss)."
                    .into(),
            ],
        }
    }
}

/// La sezione di un cavo del catalogo, ricostruita da Z0, fattore di velocità e diametro.
pub fn shape_of(c: &electron_guide::line::cables::Cable) -> Shape {
    let od = c.od_mm * 1e-3;
    match c.kind {
        CableKind::Coax => {
            // Schermo a circa 3/4 del diametro esterno; εr dal fattore di velocità.
            let d_out = od * 0.72;
            let er = 1.0 / (c.vf * c.vf);
            Shape::Coax {
                d_in: tline::coax_inner_for(c.z0, d_out, er),
                d_out,
                od,
            }
        }
        CableKind::TwistedPair => Shape::Pairs {
            od,
            shielded: c.name.contains("FTP"),
        },
    }
}
