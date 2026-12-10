//! La sezione "Fibra ottica" dell'area Trasmissione.
//!
//! Tre strumenti:
//! - **Fibre**: monomodale e multimodale a confronto: attenuazione in lunghezza d'onda con
//!   le finestre e le bande, apertura numerica, numero di modi, lunghezza d'onda di
//!   taglio, la fibra disegnata con i raggi;
//! - **Dispersione**: cromatica e modale, con gli impulsi che si allargano fino a
//!   confondere i bit;
//! - **Progetta**: la procedura guidata, dal bit rate e dalla distanza ai moduli SFP veri
//!   con il bilancio di potenza.
//!
//! I calcoli sono in `electron_guide::fiber`.

pub mod draw;

use std::collections::HashMap;

use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, space, text, Column,
};
use iced::{Alignment, Color, Element, Length};

use electron_guide::fiber::parts::{self, Fiber, FIBERS, MODULES};
use electron_guide::fiber::physics::{self, Attenuation, BANDS};
use electron_guide::fiber::site::{self as gs, Laying};
use electron_guide::fiber::{self as gf, Design, Rate, Specs, STEPS};
use electron_guide::{num, Status};

use crate::guide::drawings::{Band, Curve, Dot, Plot, Rule};
use crate::guide::wizard;
use crate::lines::draw::{LinkSketch, Stage};
use crate::power::{card, field_row, kv, title};
use crate::rf::{number, segmented, thin};
use crate::{icons, theme, widgets, Message};
use draw::{ConduitView, FiberView, Pulses, SiteSketch};

pub const SHEETS: &[&str] = &["fibra-ottica"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Fibers,
    Dispersion,
    Design,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Lambda,
    Core,
    Na,
    Km,
    DLambda,
    DKm,
    DRate,
    Dist,
    Conn,
    Splices,
    Margin,
    Conduit,
    OtherCable,
    Cameras,
    Ptz,
    Intercoms,
    Aps,
    TMin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FiberC(pub usize);

impl std::fmt::Display for FiberC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(FIBERS[self.0].name)
    }
}

/// La sorgente di luce nello strumento Dispersione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Led,
    Vcsel,
    FabryPerot,
    Dfb,
}

impl Source {
    const ALL: [Source; 4] = [Source::Led, Source::Vcsel, Source::FabryPerot, Source::Dfb];

    /// Larghezza spettrale RMS (nm).
    fn width(&self) -> f64 {
        match self {
            Source::Led => 25.0,
            Source::Vcsel => 0.45,
            Source::FabryPerot => 1.5,
            // Un laser stretto si allarga quanto la banda del segnale: si usa una larghezza
            // efficace che riproduce la tolleranza ≈ 10⁵/B² ps/nm dei ricevitori NRZ.
            Source::Dfb => 0.0,
        }
    }
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Source::Led => "LED (Δλ ≈ 25 nm)",
            Source::Vcsel => "VCSEL (Δλ ≈ 0,45 nm)",
            Source::FabryPerot => "Laser Fabry-Pérot (Δλ ≈ 1,5 nm)",
            Source::Dfb => "Laser DFB (stretto: conta il segnale)",
        })
    }
}

/// La fibra nella procedura: automatica o fissata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixFiber(pub Option<&'static str>);

impl std::fmt::Display for FixFiber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Scelta automatica"),
            Some(id) => f.write_str(parts::fiber(id).name),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixModule(pub Option<usize>);

impl std::fmt::Display for FixModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("Scelta automatica"),
            Some(i) => write!(f, "{} · {}", MODULES[i].pn, MODULES[i].standard),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioC(pub usize);

impl std::fmt::Display for ScenarioC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(gf::scenarios()[self.0].name)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(Tool),
    Fiber(FiberC),
    DFiber(FiberC),
    Source(Source),
    Num(Field, String),
    Scenario(ScenarioC),
    Step(usize),
    Rate(Rate),
    Single(bool),
    Laying(Laying),
    FixFiber(FixFiber),
    FixModule(FixModule),
    /// Fissa fibra e modulo insieme (una riga della tabella).
    Pick(&'static str, usize),
}

fn m(msg: Msg) -> Message {
    Message::Fiber(msg)
}

pub struct FiberState {
    tool: Tool,
    fiber: usize,
    d_fiber: usize,
    source: Source,
    buf: HashMap<Field, String>,
    scenario: usize,
    specs: Specs,
    step: usize,
    design: Option<Design>,
}

impl Default for FiberState {
    fn default() -> Self {
        let mut s = FiberState {
            tool: Tool::Fibers,
            fiber: 0,
            d_fiber: 0,
            source: Source::Dfb,
            buf: HashMap::new(),
            scenario: 0,
            specs: gf::scenarios()[0].specs.clone(),
            step: 0,
            design: None,
        };
        s.set_fiber_defaults();
        for (k, v) in [
            (Field::Lambda, "1310"),
            (Field::Km, "10"),
            (Field::DLambda, "1550"),
            (Field::DKm, "40"),
            (Field::DRate, "10"),
        ] {
            s.buf.insert(k, v.into());
        }
        s.load_specs();
        s
    }
}

pub fn tool(name: &str) -> Msg {
    Msg::Tool(match name {
        "dispersione" => Tool::Dispersion,
        "progetta" => Tool::Design,
        _ => Tool::Fibers,
    })
}

pub fn scenario(n: usize) -> Msg {
    Msg::Scenario(ScenarioC(n % gf::scenarios().len()))
}

pub fn step(n: usize) -> Msg {
    Msg::Step(n)
}

/// Per le schermate: la fibra per id (OS2, OM3, ...) nello strumento Fibre.
pub fn fiber(id: &str) -> Msg {
    Msg::Fiber(FiberC(FIBERS.iter().position(|f| f.id == id).unwrap_or(0)))
}

/// Per le schermate: un campo dello strumento aperto (lambda, km).
pub fn set(name: &str, v: &str) -> Option<Msg> {
    let f = match name {
        "lambda" => Field::Lambda,
        "km" => Field::Km,
        "d-lambda" => Field::DLambda,
        "d-km" => Field::DKm,
        "d-rate" => Field::DRate,
        _ => return None,
    };
    Some(Msg::Num(f, v.into()))
}

impl FiberState {
    fn get(&self, f: Field) -> Option<f64> {
        self.buf.get(&f).and_then(|s| number(s))
    }

    fn pos(&self, f: Field, default: f64) -> f64 {
        self.get(f).filter(|v| *v > 0.0).unwrap_or(default)
    }

    fn set(&mut self, f: Field, v: f64) {
        self.buf.insert(f, crate::power::plain(v));
    }

    fn set_fiber_defaults(&mut self) {
        let fb = &FIBERS[self.fiber];
        self.set(Field::Core, fb.core_um);
        self.set(Field::Na, fb.na);
    }

    fn load_specs(&mut self) {
        let s = self.specs.clone();
        self.set(Field::Dist, s.distance);
        self.set(Field::Conn, s.connectors as f64);
        self.set(Field::Splices, s.splices as f64);
        self.set(Field::Margin, s.margin_db);
        self.set(Field::Conduit, s.site.conduit_mm);
        self.set(Field::OtherCable, s.site.other_cable_mm);
        self.set(Field::Cameras, s.site.cameras as f64);
        self.set(Field::Ptz, s.site.ptz as f64);
        self.set(Field::Intercoms, s.site.intercoms as f64);
        self.set(Field::Aps, s.site.access_points as f64);
        self.set(Field::TMin, s.site.t_min);
        self.design = gf::evaluate(&self.specs);
    }

    fn read_specs(&mut self) {
        let g = |st: &Self, f, lo: f64, hi: f64| st.get(f).filter(|v| *v >= lo && *v <= hi);
        if let Some(v) = g(self, Field::Dist, 1.0, 200_000.0) {
            self.specs.distance = v;
        }
        if let Some(v) = self.buf.get(&Field::Conn).and_then(|s| number(s)) {
            if (0.0..=20.0).contains(&v) {
                self.specs.connectors = v.round() as u32;
            }
        }
        if let Some(v) = self.buf.get(&Field::Splices).and_then(|s| number(s)) {
            if (0.0..=100.0).contains(&v) {
                self.specs.splices = v.round() as u32;
            }
        }
        if let Some(v) = self.buf.get(&Field::Margin).and_then(|s| number(s)) {
            if (0.0..=20.0).contains(&v) {
                self.specs.margin_db = v;
            }
        }
        let any = |st: &Self, f| st.buf.get(&f).and_then(|s| number(s));
        if let Some(v) = any(self, Field::Conduit).filter(|v| (0.0..=300.0).contains(v)) {
            self.specs.site.conduit_mm = v;
        }
        if let Some(v) = any(self, Field::OtherCable).filter(|v| (0.0..=150.0).contains(v)) {
            self.specs.site.other_cable_mm = v;
        }
        let count = |st: &Self, f| {
            any(st, f)
                .filter(|v| (0.0..=16.0).contains(v))
                .map(|v| v.round() as u32)
        };
        if let Some(v) = count(self, Field::Cameras) {
            self.specs.site.cameras = v;
        }
        if let Some(v) = count(self, Field::Ptz) {
            self.specs.site.ptz = v;
        }
        if let Some(v) = count(self, Field::Intercoms) {
            self.specs.site.intercoms = v;
        }
        if let Some(v) = count(self, Field::Aps) {
            self.specs.site.access_points = v;
        }
        if let Some(v) = any(self, Field::TMin).filter(|v| (-60.0..=60.0).contains(v)) {
            self.specs.site.t_min = v;
        }
        self.design = gf::evaluate(&self.specs);
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Fiber(c) => {
                self.fiber = c.0;
                self.set_fiber_defaults();
                let lam = if FIBERS[c.0].single_mode {
                    "1310"
                } else {
                    "850"
                };
                self.buf.insert(Field::Lambda, lam.into());
            }
            Msg::DFiber(c) => {
                self.d_fiber = c.0;
                if FIBERS[c.0].single_mode {
                    self.source = Source::Dfb;
                    self.buf.insert(Field::DLambda, "1550".into());
                    self.buf.insert(Field::DKm, "40".into());
                } else {
                    self.source = Source::Vcsel;
                    self.buf.insert(Field::DLambda, "850".into());
                    self.buf.insert(Field::DKm, "0.3".into());
                }
            }
            Msg::Source(s) => self.source = s,
            Msg::Num(f, v) => {
                self.buf.insert(f, v);
                if matches!(
                    f,
                    Field::Dist
                        | Field::Conn
                        | Field::Splices
                        | Field::Margin
                        | Field::Conduit
                        | Field::OtherCable
                        | Field::Cameras
                        | Field::Ptz
                        | Field::Intercoms
                        | Field::Aps
                        | Field::TMin
                ) {
                    self.read_specs();
                }
            }
            Msg::Scenario(sc) => {
                self.scenario = sc.0;
                self.specs = gf::scenarios()[sc.0].specs.clone();
                self.load_specs();
            }
            Msg::Step(n) => self.step = n.min(STEPS.len() - 1),
            Msg::Rate(r) => {
                self.specs.rate = r;
                self.specs.module = None;
                self.read_specs();
            }
            Msg::Single(b) => {
                self.specs.single_fiber = b;
                self.specs.module = None;
                self.read_specs();
            }
            Msg::Laying(l) => {
                self.specs.site.laying = l;
                if l != Laying::PowerConduit {
                    self.specs.site.other_cable_mm = 0.0;
                    self.set(Field::OtherCable, 0.0);
                }
                self.read_specs();
            }
            Msg::FixFiber(f) => {
                self.specs.fiber = f.0;
                self.specs.module = None;
                self.read_specs();
            }
            Msg::Pick(f, i) => {
                self.specs.fiber = Some(f);
                self.specs.module = Some(i);
                self.read_specs();
            }
            Msg::FixModule(md) => {
                self.specs.module = md.0;
                self.read_specs();
            }
        }
    }

    pub fn sheet(&self) -> &'static str {
        "fibra-ottica"
    }

    pub fn title(&self) -> &'static str {
        match self.tool {
            Tool::Fibers => "Trasmissione · fibra · monomodale e multimodale",
            Tool::Dispersion => "Trasmissione · fibra · dispersione",
            Tool::Design => "Trasmissione · fibra · progetta il collegamento ottico",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.tool {
            Tool::Fibers => "Cambia lunghezza d'onda e nucleo: sotto V = 2,405 la fibra diventa monomodale · le bande colorate sono le finestre di lavoro",
            Tool::Dispersion => "Allunga la fibra o alza il bit rate finché i bit in rosso vengono letti sbagliati",
            Tool::Design => match self.step {
                0 => "Parti da un esempio e cambia velocità e distanza · i passi si colorano con l'esito delle verifiche",
                2 => "Clic su una riga per fissare quel modulo · \"Scelta automatica\" torna al più economico che va",
                3 => "La riga rossa è la sensibilità: il livello deve restarle sopra di almeno il margine",
                _ => "Avanti e indietro tra i passi con i pulsanti in basso",
            },
        }
    }

    // ---- Sinistra ----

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
            tab("Fibre", icons::Glyph::Fiber, Tool::Fibers),
            tab("Dispersione", icons::Glyph::Wave, Tool::Dispersion),
            tab("Progetta", icons::Glyph::Sparkle, Tool::Design),
        ]);
        let body: Element<'_, Message> = match self.tool {
            Tool::Fibers => thin(scrollable(self.left_fibers())).into(),
            Tool::Dispersion => thin(scrollable(self.left_dispersion())).into(),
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
        let ok = number(&s).is_some_and(|v| v >= 0.0 || f == Field::TMin);
        field_row(label, &s, ok, unit, move |v| m(Msg::Num(f, v)))
    }

    fn hint_text<'a>(s: impl Into<String>) -> Element<'a, Message> {
        text(s.into())
            .size(theme::TEXT_XS)
            .style(theme::text_muted)
            .into()
    }

    fn fiber_picker(&self, sel: usize, on: fn(FiberC) -> Msg) -> Element<'_, Message> {
        pick_list(
            (0..FIBERS.len()).map(FiberC).collect::<Vec<_>>(),
            Some(FiberC(sel)),
            move |c| m(on(c)),
        )
        .width(Length::Fill)
        .padding([5, 8])
        .text_size(theme::TEXT_SM)
        .into()
    }

    fn left_fibers(&self) -> Column<'_, Message> {
        let fb = &FIBERS[self.fiber];
        column![
            widgets::section("Fibra"),
            self.fiber_picker(self.fiber, Msg::Fiber),
            Self::hint_text(fb.note),
            self.field("Lunghezza d'onda", Field::Lambda, "nm"),
            self.field("Diametro del nucleo", Field::Core, "µm"),
            self.field("Apertura numerica", Field::Na, ""),
            self.field("Lunghezza", Field::Km, "km"),
            Self::hint_text(
                "Prova la monomodale a 850 nm: il nucleo da 8 µm a quella lunghezza d'onda \
                 porta più di un modo.",
            ),
        ]
        .spacing(8)
    }

    fn left_dispersion(&self) -> Column<'_, Message> {
        column![
            widgets::section("Fibra e sorgente"),
            self.fiber_picker(self.d_fiber, Msg::DFiber),
            pick_list(Source::ALL.to_vec(), Some(self.source), |s| m(Msg::Source(
                s
            )))
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
            self.field("Lunghezza d'onda", Field::DLambda, "nm"),
            self.field("Lunghezza", Field::DKm, "km"),
            self.field("Bit rate", Field::DRate, "Gbit/s"),
            Self::hint_text(
                "Un LED a 1550 nm su 2 km e 1 Gbit/s: i bit si confondono. Un DFB a 1310 nm \
                 quasi non si allarga.",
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
        let mut body = Column::new().spacing(8);
        match self.step {
            0 => {
                body = body
                    .push(widgets::section("Esempio"))
                    .push(
                        pick_list(
                            (0..gf::scenarios().len())
                                .map(ScenarioC)
                                .collect::<Vec<_>>(),
                            Some(ScenarioC(self.scenario)),
                            |c| m(Msg::Scenario(c)),
                        )
                        .width(Length::Fill)
                        .padding([5, 8])
                        .text_size(theme::TEXT_SM),
                    )
                    .push(widgets::section("Specifiche"))
                    .push(
                        pick_list(Rate::ALL.to_vec(), Some(s.rate), |r| m(Msg::Rate(r)))
                            .width(Length::Fill)
                            .padding([5, 8])
                            .text_size(theme::TEXT_SM),
                    )
                    .push(self.field("Distanza", Field::Dist, "m"))
                    .push(self.field("Connessioni (pannelli)", Field::Conn, ""))
                    .push(self.field("Giunti a fusione", Field::Splices, ""))
                    .push(Self::hint_text(
                        "Connessioni: le coppie di connettori lungo il percorso, di solito una \
                         per pannello. Giunti: le saldature tra le bobine e sui pigtail.",
                    ))
                    .push(
                        checkbox(s.single_fiber)
                            .label("c'è una sola fibra libera")
                            .on_toggle(|b| m(Msg::Single(b)))
                            .text_size(theme::TEXT_SM),
                    );
            }
            1 => {
                let opts: Vec<FixFiber> = std::iter::once(FixFiber(None))
                    .chain(["OM3", "OM4", "OS2"].iter().map(|id| FixFiber(Some(id))))
                    .collect();
                body = body
                    .push(widgets::section("Fibra"))
                    .push(
                        pick_list(opts, Some(FixFiber(s.fiber)), |f| m(Msg::FixFiber(f)))
                            .width(Length::Fill)
                            .padding([5, 8])
                            .text_size(theme::TEXT_SM),
                    )
                    .push(Self::hint_text(
                        "In automatico si confrontano OM3, OM4 e OS2 con tutti i moduli e si \
                         prende la coppia più economica che supera le verifiche.",
                    ));
            }
            2 => {
                let mut opts = vec![FixModule(None)];
                if let Some(d) = &self.design {
                    let mut seen = Vec::new();
                    for o in &d.options {
                        if !seen.contains(&o.module_index) {
                            seen.push(o.module_index);
                            opts.push(FixModule(Some(o.module_index)));
                        }
                    }
                }
                body = body.push(widgets::section("Modulo")).push(
                    pick_list(opts, Some(FixModule(s.module)), |x| m(Msg::FixModule(x)))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .text_size(theme::TEXT_SM),
                );
            }
            3 => {
                body = body
                    .push(widgets::section("Bilancio"))
                    .push(self.field("Margine (monomodale)", Field::Margin, "dB"))
                    .push(self.field("Connessioni", Field::Conn, ""))
                    .push(self.field("Giunti", Field::Splices, ""))
                    .push(Self::hint_text(
                        "Valori di progetto TIA-568.3-D: 0,75 dB per connessione e 0,3 dB per \
                         giunto (tipici 0,3 e 0,05).",
                    ));
            }
            5 => {
                body = body.push(widgets::section("Posa")).push(
                    pick_list(Laying::ALL.to_vec(), Some(s.site.laying), |l| {
                        m(Msg::Laying(l))
                    })
                    .width(Length::Fill)
                    .padding([5, 8])
                    .text_size(theme::TEXT_SM),
                );
                if matches!(s.site.laying, Laying::Conduit | Laying::PowerConduit) {
                    body = body.push(self.field("Ø interno del tubo", Field::Conduit, "mm"));
                }
                if s.site.laying == Laying::PowerConduit {
                    body = body.push(self.field("Ø del cavo di energia", Field::OtherCable, "mm"));
                }
                body = body.push(Self::hint_text(
                    "Un corrugato da 63 mm ha circa 52 mm di diametro interno, uno da 90 mm \
                     circa 76. Un FG16OR16 3G10 misura intorno ai 20 mm.",
                ));
            }
            6 => {
                body = body
                    .push(widgets::section("Al capo remoto"))
                    .push(self.field("Telecamere fisse", Field::Cameras, ""))
                    .push(self.field("Telecamere PTZ", Field::Ptz, ""))
                    .push(self.field("Videocitofoni IP", Field::Intercoms, ""))
                    .push(self.field("Access point Wi-Fi", Field::Aps, ""))
                    .push(self.field("Temperatura minima", Field::TMin, "°C"))
                    .push(Self::hint_text(
                        "Tutto a zero e temperatura sopra lo zero: ai due capi ci sono due \
                         switch in armadio. Con dei servizi da alimentare il capo remoto \
                         diventa un quadretto con switch PoE e alimentatore.",
                    ));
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
                    "Fibra ottica",
                    icons::Tone::Normal,
                    Some(Message::ShowSheet("fibra-ottica")),
                    theme::ghost,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        match self.tool {
            Tool::Fibers => self.center_fibers(),
            Tool::Dispersion => self.center_dispersion(),
            Tool::Design => self.center_design(),
        }
    }

    /// L'attenuazione in lunghezza d'onda con le bande; `hl` la fibra in evidenza.
    fn spectrum_plot(hl: &Fiber, lambda: f64) -> Plot {
        let mut p = Plot::new((750.0, 1700.0), (0.0, 3.5));
        p.header = "Attenuazione della fibra nuda (dB/km) e finestre di lavoro".into();
        p.x_fmt = |v| format!("{} nm", num(v, 0));
        p.y_fmt = |v| num(v, 1);
        p.x_step = Some(100.0);
        p.y_step = Some(0.5);
        p.x_label = "lunghezza d'onda".into();
        p.y_label = "dB/km".into();
        p.legend = true;
        let band_cols = [
            Color::from_rgba(0.55, 0.7, 1.0, 0.12),
            Color::from_rgba(0.5, 0.85, 0.55, 0.12),
            Color::from_rgba(0.75, 0.75, 0.8, 0.08),
            Color::from_rgba(0.9, 0.75, 0.4, 0.1),
            Color::from_rgba(0.98, 0.55, 0.35, 0.16),
            Color::from_rgba(0.85, 0.55, 0.95, 0.12),
            Color::from_rgba(0.75, 0.75, 0.8, 0.08),
        ];
        for (i, (_, lo, hi)) in BANDS.iter().enumerate() {
            p.bands.push(Band {
                x: (*lo, *hi),
                y: (0.0, 3.5),
                color: band_cols[i],
            });
            p.rules.push(Rule {
                vertical: true,
                at: (lo + hi) / 2.0,
                label: BANDS[i].0.to_string(),
                color: Color::from_rgba(0.8, 0.82, 0.88, 0.18),
            });
        }
        let curve = |a: Attenuation, from: f64| -> Vec<(f64, f64)> {
            (0..=190)
                .map(|i| {
                    let l = from + (1700.0 - from) * i as f64 / 190.0;
                    (l, a.db_per_km(l).min(3.5))
                })
                .collect()
        };
        let legacy = Attenuation {
            oh_peak: 1.2,
            ..parts::fiber("OS2").bare
        };
        let curves = [
            (
                "monomodale G.652.D",
                parts::fiber("OS2").bare,
                1150.0,
                Color::from_rgb(0.98, 0.85, 0.3),
                hl.single_mode,
            ),
            (
                "monomodale vecchia (picco OH)",
                legacy,
                1150.0,
                Color::from_rgb(0.75, 0.75, 0.8),
                false,
            ),
            (
                "multimodale 50/125",
                parts::fiber("OM3").bare,
                750.0,
                Color::from_rgb(0.4, 0.85, 0.85),
                !hl.single_mode,
            ),
        ];
        for (label, a, from, col, strong) in curves {
            p.curves.push(Curve {
                label: label.into(),
                color: col,
                points: curve(a, from),
                strong,
            });
        }
        p.rules.push(Rule {
            vertical: true,
            at: lambda,
            label: format!("{} nm", num(lambda, 0)),
            color: Color::from_rgb(0.85, 0.87, 0.9),
        });
        let v = hl.bare.db_per_km(lambda);
        if v < 3.5 {
            p.dots.push(Dot {
                label: format!("{} dB/km", num(v, 2)),
                x: lambda,
                y: v,
                color: theme::CHANNELS[0],
            });
        }
        p
    }

    fn fiber_values(&self) -> (f64, f64, f64, f64, f64) {
        let lambda = self.pos(Field::Lambda, 1310.0).clamp(400.0, 2000.0);
        let core = self.pos(Field::Core, 8.2);
        let na = self.pos(Field::Na, 0.12).min(0.9);
        let v = physics::v_number(core, na, lambda);
        let km = self.pos(Field::Km, 10.0);
        (lambda, core, na, v, km)
    }

    fn center_fibers(&self) -> Element<'_, Message> {
        let fb = &FIBERS[self.fiber];
        let (lambda, core, na, v, _) = self.fiber_values();
        let single = v < physics::V_SINGLE;
        let view = FiberView {
            core_um: core,
            graded: fb.graded,
            single,
            mfd_um: physics::mode_field_um(core, v.max(1.2)),
            accept_deg: physics::acceptance_deg(na),
            header: format!("{} a {} nm", fb.name, num(lambda, 0)),
            notes: vec![format!(
                "V = {}  ·  {}",
                num(v, 2),
                if single {
                    "un solo modo".to_string()
                } else {
                    format!("circa {} modi", num(physics::modes(v, fb.graded), 0))
                }
            )],
        };
        column![
            Self::header(
                "Monomodale e multimodale".into(),
                "La luce resta nel nucleo per riflessione totale; quanti modi passano lo \
                 decidono nucleo, apertura e lunghezza d'onda"
                    .into()
            ),
            container(crate::export::chart(
                Self::spectrum_plot(fb, lambda),
                "attenuazione-fibra",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(3))
            .padding([0, 14]),
            container(crate::export::chart(
                view,
                "fibra-modi",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(2))
            .padding(14),
        ]
        .height(Length::Fill)
        .into()
    }

    /// σ (ps) di dispersione cromatica e modale con i valori dello strumento.
    fn dispersion_values(&self) -> (f64, f64, f64, f64, f64) {
        let fb = &FIBERS[self.d_fiber];
        let lambda = self.pos(Field::DLambda, 1550.0).clamp(700.0, 1700.0);
        let km = self.pos(Field::DKm, 10.0);
        let rate = self.pos(Field::DRate, 10.0) * 1e9;
        // La dispersione del materiale delle multimodali è simile a quella della silice.
        let d = physics::chromatic_dispersion(
            lambda,
            if fb.single_mode { 1312.0 } else { 1300.0 },
            if fb.single_mode { 0.092 } else { 0.101 },
        );
        let width = if self.source == Source::Dfb {
            0.0025 * rate / 1e9
        } else {
            self.source.width()
        };
        let chrom = physics::chromatic_spread_ps(d, km, width);
        let modal = if fb.single_mode {
            0.0
        } else {
            // La banda modale a 1300 nm è circa 500 MHz·km per tutte le OM.
            let emb = if lambda < 1000.0 { fb.emb_850 } else { 500.0 };
            physics::modal_spread_ps(emb, km)
        };
        (d, chrom, modal, rate, km)
    }

    fn center_dispersion(&self) -> Element<'_, Message> {
        let fb = &FIBERS[self.d_fiber];
        let lambda = self.pos(Field::DLambda, 1550.0).clamp(700.0, 1700.0);
        let (d, chrom, modal, rate, km) = self.dispersion_values();
        let sigma = (chrom * chrom + modal * modal).sqrt();
        let t_bit = 1e12 / rate;
        // D(λ) della G.652 e della silice delle multimodali.
        let mut p = Plot::new((800.0, 1650.0), (-110.0, 30.0));
        p.header = "Dispersione cromatica D(λ), ps/(nm·km)".into();
        p.x_fmt = |v| format!("{} nm", num(v, 0));
        p.y_fmt = |v| num(v, 0);
        p.x_step = Some(100.0);
        p.y_step = Some(20.0);
        p.x_label = "lunghezza d'onda".into();
        p.y_label = "D".into();
        p.legend = true;
        let pts = |l0: f64, s0: f64| -> Vec<(f64, f64)> {
            (0..=170)
                .map(|i| {
                    let l = 800.0 + 850.0 * i as f64 / 170.0;
                    (l, physics::chromatic_dispersion(l, l0, s0).max(-110.0))
                })
                .collect()
        };
        p.curves.push(Curve {
            label: "monomodale G.652".into(),
            color: Color::from_rgb(0.98, 0.85, 0.3),
            points: pts(1312.0, 0.092),
            strong: fb.single_mode,
        });
        p.curves.push(Curve {
            label: "multimodale (silice drogata)".into(),
            color: Color::from_rgb(0.4, 0.85, 0.85),
            points: pts(1300.0, 0.101),
            strong: !fb.single_mode,
        });
        p.rules.push(Rule {
            vertical: false,
            at: 0.0,
            label: "dispersione nulla".into(),
            color: Color::from_rgb(0.6, 0.62, 0.68),
        });
        p.rules.push(Rule {
            vertical: true,
            at: lambda,
            label: format!("{} nm", num(lambda, 0)),
            color: Color::from_rgb(0.85, 0.87, 0.9),
        });
        p.dots.push(Dot {
            label: num(d, 1).to_string(),
            x: lambda,
            y: d.max(-110.0),
            color: theme::CHANNELS[0],
        });
        let pulses = Pulses {
            bits: vec![
                true, false, true, true, false, false, true, false, true, false,
            ],
            sigma_bits: sigma / t_bit,
            header: format!(
                "{} Gbit/s su {} km · σ = {} ps su un bit di {} ps",
                num(rate / 1e9, 1),
                num(km, 1),
                num(sigma, 0),
                num(t_bit, 0)
            ),
        };
        column![
            Self::header(
                "Dispersione".into(),
                "Colori diversi e modi diversi arrivano in tempi diversi: l'impulso si allarga"
                    .into()
            ),
            container(crate::export::chart(
                p,
                "dispersione-cromatica",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(1))
            .padding([0, 14]),
            container(crate::export::chart(
                pulses,
                "impulsi-fibra",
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
                text(
                    "Nessun modulo del catalogo fa questa velocità con queste condizioni (per \
                     esempio 25 o 100 Gbit/s su una sola fibra).",
                )
                .size(theme::TEXT_MD)
                .style(theme::text_secondary),
            )
            .padding(24)
            .into();
        };
        let st = STEPS[self.step];
        let s = &self.specs;
        let o = &d.chosen;
        let body: Element<'_, Message> = match self.step {
            0 | 3 | 7 => {
                let mut stages = Vec::new();
                let start = o.module.tx.0;
                let mut lv = start;
                let half = s.connectors / 2;
                let per_c = parts::CONNECTOR_DESIGN_DB;
                for _ in 0..half {
                    lv -= per_c;
                    stages.push(Stage {
                        name: "connessione".into(),
                        detail: format!("−{} dB", num(per_c, 2)),
                        level: lv,
                    });
                }
                if s.splices > 0 {
                    lv -= o.loss_splice;
                    stages.push(Stage {
                        name: format!("{} giunti", s.splices),
                        detail: format!("−{} dB", num(o.loss_splice, 2)),
                        level: lv,
                    });
                }
                lv -= o.loss_fiber;
                stages.push(Stage {
                    name: format!("fibra {}", o.fiber.id),
                    detail: format!(
                        "{} · −{} dB",
                        electron_guide::distance(s.distance),
                        num(o.loss_fiber, 2)
                    ),
                    level: lv,
                });
                for _ in half..s.connectors {
                    lv -= per_c;
                    stages.push(Stage {
                        name: "connessione".into(),
                        detail: format!("−{} dB", num(per_c, 2)),
                        level: lv,
                    });
                }
                let mut all = vec![Stage {
                    name: "Tx minimo".into(),
                    detail: String::new(),
                    level: start,
                }];
                all.extend(stages);
                let near_name = if self.step == 7 {
                    d.plan.near.name
                } else {
                    "Switch A"
                };
                let far_name = if self.step == 7 {
                    d.plan.far.name
                } else {
                    "Switch B"
                };
                let sketch = LinkSketch {
                    source: format!(
                        "{near_name} · {}",
                        if self.step == 0 {
                            "?"
                        } else {
                            o.module.form.label()
                        }
                    ),
                    load: far_name.into(),
                    cable: if self.step == 0 {
                        "?".into()
                    } else {
                        format!("{} · {}", o.fiber.id, o.module.pn)
                    },
                    length: format!(
                        "{} · {}",
                        electron_guide::distance(s.distance),
                        s.rate.label()
                    ),
                    stages: if self.step == 0 { Vec::new() } else { all },
                    unit: "dBm",
                    header: match self.step {
                        0 => "Il collegamento da progettare".into(),
                        3 => format!(
                            "Bilancio nel caso peggiore: Tx minimo {} dBm, sensibilità {} dBm",
                            num(o.module.tx.0, 1),
                            num(o.module.rx.0, 1)
                        ),
                        _ => "Il collegamento finito con i livelli".into(),
                    },
                    floor: (self.step != 0).then(|| {
                        (
                            o.module.rx.0 + o.required_margin,
                            if o.required_margin > 0.0 {
                                format!(
                                    "sensibilità {} dBm + margine {} dB",
                                    num(o.module.rx.0, 1),
                                    num(o.required_margin, 0)
                                )
                            } else {
                                format!("sensibilità {} dBm", num(o.module.rx.0, 1))
                            },
                        )
                    }),
                };
                let mut col = column![container(crate::export::chart(
                    sketch,
                    "collegamento-fibra",
                    Length::Fill,
                    Length::Fill
                ))
                .height(Length::FillPortion(3))
                .padding([0, 14])];
                if self.step == 7 {
                    col = col.push(container(self.bom(d)).padding(14));
                }
                col.into()
            }
            1 => {
                let fb = o.fiber;
                let lambda = o.module.lambda_nm;
                let v = physics::v_number(fb.core_um, fb.na, lambda);
                let view = FiberView {
                    core_um: fb.core_um,
                    graded: fb.graded,
                    single: v < physics::V_SINGLE,
                    mfd_um: physics::mode_field_um(fb.core_um, v.max(1.2)),
                    accept_deg: physics::acceptance_deg(fb.na),
                    header: format!("{} a {} nm", fb.name, num(lambda, 0)),
                    notes: vec![format!("guaina {} · {}", fb.jacket, fb.source)],
                };
                column![
                    container(crate::export::chart(
                        Self::spectrum_plot(fb, lambda),
                        "attenuazione-fibra-scelta",
                        Length::Fill,
                        Length::Fill
                    ))
                    .height(Length::FillPortion(1))
                    .padding([0, 14]),
                    container(crate::export::chart(
                        view,
                        "fibra-scelta",
                        Length::Fill,
                        Length::Fill
                    ))
                    .height(Length::FillPortion(1))
                    .padding(14),
                ]
                .into()
            }
            2 => thin(scrollable(
                container(self.options_table(d)).padding([0, 14]),
            ))
            .into(),
            5 => self.center_cable(d),
            6 => self.center_site(d),
            _ => {
                let t_bit = 1e12 / s.rate.lane_rate();
                let sigma = if o.fiber.single_mode {
                    // Rapportata alla tolleranza: al limite, σ = T/4.
                    o.dispersion / o.dispersion_max.max(1e-9) * t_bit / 4.0
                } else {
                    o.modal_ps
                };
                let pulses = Pulses {
                    bits: vec![
                        true, false, true, true, false, false, true, false, true, false,
                    ],
                    sigma_bits: sigma / t_bit,
                    header: format!(
                        "{} su {} · allargamento ≈ {} ps su un bit di {} ps",
                        crate::guide::drawings::short(o.module.standard, 24),
                        electron_guide::distance(s.distance),
                        num(sigma, 0),
                        num(t_bit, 0)
                    ),
                };
                container(crate::export::chart(
                    pulses,
                    "impulsi-collegamento",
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

    fn center_cable(&self, d: &Design) -> Element<'_, Message> {
        let site = &self.specs.site;
        let c = &d.cable;
        let in_conduit = matches!(site.laying, Laying::Conduit | Laying::PowerConduit);
        let mut notes = vec![format!(
            "{} · {} fibre {} · ≈ {} €/m",
            c.cable.name,
            c.fibers,
            d.chosen.fiber.id,
            num(c.eur_m, 2)
        )];
        if let Some(fill) = c.fill {
            notes.push(format!(
                "tubo pieno al {} % · minimo Ø {} mm",
                num(fill * 100.0, 0),
                num(c.conduit_min_mm, 0)
            ));
        }
        let view = ConduitView {
            conduit_mm: if in_conduit { site.conduit_mm } else { 0.0 },
            other_mm: if site.laying == Laying::PowerConduit {
                site.other_cable_mm
            } else {
                0.0
            },
            cable_mm: c.cable.diameter_mm,
            fibers: c.fibers,
            used: c.used,
            dielectric: c.cable.dielectric,
            header: format!("{} · sezione in scala", site.laying.label()),
            notes,
        };
        let mut list = column![title("Cavi per questa posa".into())].spacing(4);
        for k in gs::CABLES {
            let ok = k.layings.contains(&site.laying)
                && (site.laying != Laying::PowerConduit || k.dielectric);
            let chosen = std::ptr::eq(k, c.cable);
            list = list.push(
                container(
                    row![
                        wizard::dot(if ok { Status::Ok } else { Status::Fail }),
                        column![
                            text(k.name).size(theme::TEXT_SM).font(if chosen {
                                theme::SANS_SEMIBOLD
                            } else {
                                theme::SANS_MEDIUM
                            }),
                            text(format!("{} · es. {}", k.construction, k.example))
                                .size(theme::TEXT_XS)
                                .style(theme::text_muted),
                        ]
                        .width(Length::FillPortion(6)),
                        text(format!("Ø {} mm", num(k.diameter_mm, 1)))
                            .size(theme::TEXT_SM)
                            .font(theme::MONO)
                            .width(Length::FillPortion(1)),
                        text(k.cpr)
                            .size(theme::TEXT_XS)
                            .style(theme::text_muted)
                            .width(Length::FillPortion(1)),
                        text(if chosen {
                            "scelto"
                        } else if ok {
                            "va bene"
                        } else if site.laying == Laying::PowerConduit && !k.dielectric {
                            "metallico"
                        } else {
                            "non per questa posa"
                        })
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted)
                        .width(Length::FillPortion(1)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([4, 6])
                .style(theme::list_item_container(chosen)),
            );
        }
        column![
            container(crate::export::chart(
                view,
                "cavo-e-tubo",
                Length::Fill,
                Length::Fill
            ))
            .height(Length::FillPortion(3))
            .padding([0, 14]),
            container(thin(scrollable(card(list))))
                .height(Length::FillPortion(2))
                .padding(14),
        ]
        .into()
    }

    fn center_site(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let p = &d.plan;
        let o = &d.chosen;
        let services: Vec<(String, String)> = s
            .site
            .services()
            .iter()
            .map(|(sv, n)| {
                (
                    if *n > 1 {
                        format!("{n} × {}", sv.name)
                    } else {
                        sv.name.to_string()
                    },
                    format!(
                        "{} W · ≈ {} W tipici · {} Mbit/s",
                        num(sv.class_w * *n as f64, 1),
                        num(sv.typ_w * *n as f64, 0),
                        num(sv.mbps * *n as f64, 0)
                    ),
                )
            })
            .collect();
        let device_lines = |dv: &gs::Device| {
            vec![
                dv.name.to_string(),
                dv.kind.to_string(),
                format!("{} SFP · {} RJ45", dv.sfp, dv.rj45),
                if dv.poe_ports > 0 {
                    format!(
                        "{} PoE+ · {} W · {} … {} °C",
                        dv.poe_ports,
                        num(dv.poe_budget_w, 0),
                        num(dv.t_min, 0),
                        num(dv.t_max, 0)
                    )
                } else {
                    format!("{} … {} °C", num(dv.t_min, 0), num(dv.t_max, 0))
                },
            ]
        };
        let mut near = device_lines(&p.near);
        if p.psu.is_some() {
            near.push("al router di casa".into());
        }
        let sketch = SiteSketch {
            near,
            link: format!(
                "{} · {} · {}",
                o.module.pn,
                o.fiber.id,
                electron_guide::distance(s.distance)
            ),
            far: device_lines(&p.far),
            psu: p.psu.map(|x| x.name.to_string()),
            mains: format!(
                "230 V · ≈ {} W, max {} W",
                num(p.mains_typ_w, 0),
                num(p.mains_max_w, 0)
            ),
            services,
            header: if p.psu.is_some() {
                format!(
                    "PoE: {} W riservati su {} W dello switch",
                    num(p.poe_class_w, 1),
                    num(p.far.poe_budget_w, 0)
                )
            } else {
                "Due switch in armadio: nessun servizio da alimentare al capo remoto".into()
            },
        };
        container(crate::export::chart(
            sketch,
            "apparati-e-alimentazione",
            Length::Fill,
            Length::Fill,
        ))
        .height(Length::Fill)
        .padding([0, 14])
        .into()
    }

    fn options_table(&self, d: &Design) -> Element<'_, Message> {
        let mut col = column![title("Fibre e moduli possibili".into())].spacing(4);
        for o in &d.options {
            let chosen = o.module_index == d.chosen.module_index && o.fiber.id == d.chosen.fiber.id;
            let line = row![
                wizard::dot(if o.fits { Status::Ok } else { Status::Fail }),
                column![
                    text(o.module.pn).size(theme::TEXT_SM).font(if chosen {
                        theme::SANS_SEMIBOLD
                    } else {
                        theme::SANS_MEDIUM
                    }),
                    text(format!(
                        "{} · {} · {} nm · {}",
                        o.module.standard,
                        o.module.form.label(),
                        num(o.module.lambda_nm, 0),
                        o.module.connector
                    ))
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
                ]
                .width(Length::FillPortion(5)),
                text(o.fiber.id)
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(1)),
                text(format!("≤ {}", electron_guide::distance(o.reach)))
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(2)),
                text(format!("{} dB", electron_guide::signed(o.margin, 1)))
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(2)),
                text(format!("≈ {} €", num(o.cost, 0)))
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(2)),
                text(if o.fits {
                    if chosen {
                        "scelto".to_string()
                    } else {
                        "va bene".to_string()
                    }
                } else {
                    o.why_not.clone()
                })
                .size(theme::TEXT_XS)
                .style(theme::text_muted)
                .width(Length::FillPortion(4)),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            let (fid, idx) = (o.fiber.id, o.module_index);
            col = col.push(
                button(line)
                    .width(Length::Fill)
                    .padding([4, 6])
                    .style(theme::list_item(chosen))
                    .on_press(m(Msg::Pick(fid, idx))),
            );
        }
        col = col.push(
            text(
                "Costo: due moduli compatibili più il cavo da 4 fibre, prezzi indicativi. \
                 Margine con i valori di progetto TIA (0,75 dB a connessione, 0,3 a giunto).",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        card(col)
    }

    fn bom(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let o = &d.chosen;
        let mut k = column![title("Distinta".into())].spacing(6);
        k = k.push(kv(
            &format!("{} ({})", o.module.pn, o.module.standard),
            if o.module.fibers == 1 {
                "1 coppia U + D".into()
            } else {
                "2 pezzi".into()
            },
        ));
        k = k.push(kv(
            &format!(
                "Cavo {} {} fibre, {}",
                o.fiber.id, d.cable.fibers, d.cable.cable.name
            ),
            format!(
                "{} · ≈ {} €",
                electron_guide::distance(s.distance),
                num(d.cable.eur_m * s.distance, 0)
            ),
        ));
        k = k.push(kv(
            &format!(
                "Bretelle {} {} 2 m",
                o.module.connector,
                if o.fiber.single_mode {
                    "OS2"
                } else {
                    o.fiber.id
                }
            ),
            "2 pezzi".into(),
        ));
        if s.connectors > 0 {
            k = k.push(kv(
                "Pannelli di permutazione",
                format!("{} pezzi", s.connectors),
            ));
        }
        if s.splices > 0 {
            k = k.push(kv(
                "Giunti a fusione con protezione",
                format!("{} pezzi", s.splices),
            ));
        }
        if let Some(a) = o.attenuator() {
            k = k.push(kv(
                &format!("Attenuatore LC {} dB", num(a, 0)),
                "2 pezzi".into(),
            ));
        }
        let p = &d.plan;
        if p.near.eur > 0.0 {
            k = k.push(kv(
                &format!("{} ({}), lato casa", p.near.name, p.near.kind),
                format!("≈ {} €", num(p.near.eur, 0)),
            ));
        }
        if let Some(psu) = p.psu {
            k = k.push(kv(
                &format!("{} ({}), capo remoto", p.far.name, p.far.kind),
                format!("≈ {} €", num(p.far.eur, 0)),
            ));
            k = k.push(kv(
                &format!("Alimentatore {} su barra DIN", psu.name),
                format!("≈ {} €", num(psu.eur, 0)),
            ));
            k = k.push(kv(
                "Quadretto IP66 con barra DIN, MT differenziale, SPD",
                "1".into(),
            ));
        }
        if s.splices > 0 {
            k = k.push(kv(
                "Cassetta di giunzione con pigtail LC",
                "2 (una per lato)".into(),
            ));
        }
        k = k.push(kv("Kit di pulizia connettori", "1".into())).push(
            text(
                "Moduli in classe 1 (IEC 60825-1): sicuri per gli occhi, ma non guardare mai \
                 dentro una fibra accesa con un microscopio.",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        card(k)
    }

    // ---- Risultati ----

    pub fn view_results(&self) -> Element<'_, Message> {
        let col = match self.tool {
            Tool::Fibers => self.results_fibers(),
            Tool::Dispersion => self.results_dispersion(),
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

    fn results_fibers(&self) -> Column<'_, Message> {
        let fb = &FIBERS[self.fiber];
        let (lambda, core, na, v, km) = self.fiber_values();
        let single = v < physics::V_SINGLE;
        let a_bare = fb.bare.db_per_km(lambda);
        let a_cab = fb.cabled_at(lambda);
        let mut k = column![title(fb.name.to_string())]
            .spacing(6)
            .push(kv("Apertura numerica", num(na, 3)))
            .push(kv(
                "Cono d'accettazione",
                format!("±{}°", num(physics::acceptance_deg(na), 1)),
            ))
            .push(kv("Frequenza normalizzata V", num(v, 2)))
            .push(kv(
                "Modi guidati",
                if single {
                    "1 (monomodale)".into()
                } else {
                    format!("≈ {}", num(physics::modes(v, fb.graded), 0))
                },
            ))
            .push(kv(
                "λ di taglio",
                format!("{} nm", num(physics::cutoff_nm(core, na), 0)),
            ));
        if single {
            k = k.push(kv(
                "Diametro del campo modale",
                format!("{} µm", num(physics::mode_field_um(core, v), 1)),
            ));
        }
        k = k
            .push(kv(
                &format!("Fibra nuda a {} nm", num(lambda, 0)),
                format!("{} dB/km", num(a_bare, 2)),
            ))
            .push(kv(
                "Cavo, valore di progetto",
                if a_cab.is_nan() {
                    "non si usa qui".into()
                } else {
                    format!("{} dB/km", num(a_cab, 2))
                },
            ))
            .push(kv(
                &format!("Su {} km", num(km, 1)),
                format!(
                    "{} dB ({} % arriva)",
                    num(a_bare * km, 1),
                    num(100.0 * 10f64.powf(-a_bare * km / 10.0), 1)
                ),
            ))
            .push(
                text(fb.source)
                    .size(theme::TEXT_XS)
                    .style(theme::text_accent),
            );
        let why = wizard::explain(
            "Perché",
            vec![
                format!(
                    "V = 2π·a·NA/λ = {}. Sotto 2,405 passa solo il modo fondamentale: con \
                     un nucleo di {} µm succede sopra {} nm.",
                    num(v, 2),
                    num(core, 1),
                    num(physics::cutoff_nm(core, na), 0)
                ),
                "La perdita scende come 1/λ⁴ (diffusione di Rayleigh) finché l'assorbimento \
                 infrarosso della silice la fa risalire: il minimo è attorno a 1550 nm, \
                 0,18 dB/km. Il picco a 1383 nm è l'acqua (ioni OH), tolta nelle G.652.D."
                    .into(),
                "La multimodale ha un nucleo grande, facile da accoppiare a sorgenti \
                 economiche (VCSEL a 850 nm), ma i modi viaggiano a velocità diverse: per \
                 questo arriva a qualche centinaio di metri."
                    .into(),
            ],
        );
        column![card(k), why]
    }

    fn results_dispersion(&self) -> Column<'_, Message> {
        let fb = &FIBERS[self.d_fiber];
        let (d, chrom, modal, rate, km) = self.dispersion_values();
        let sigma = (chrom * chrom + modal * modal).sqrt();
        let t_bit = 1e12 / rate;
        let ok = sigma <= t_bit / 4.0;
        // La lunghezza massima a questo bit rate (σ cresce linearmente con L).
        let l_max = if sigma > 0.0 {
            km * (t_bit / 4.0) / sigma
        } else {
            f64::INFINITY
        };
        let k = card(
            column![
                title(fb.name.to_string()),
                kv(
                    "D alla lunghezza d'onda",
                    format!("{} ps/(nm·km)", num(d, 1))
                ),
                kv(
                    if self.source == Source::Dfb {
                        "Larghezza efficace del segnale"
                    } else {
                        "Larghezza della sorgente"
                    },
                    format!(
                        "{} nm",
                        num(
                            if self.source == Source::Dfb {
                                0.0025 * rate / 1e9
                            } else {
                                self.source.width()
                            },
                            3
                        )
                    )
                ),
                kv("Allargamento cromatico", format!("{} ps", num(chrom, 0))),
                kv(
                    "Allargamento modale",
                    if fb.single_mode {
                        "nessuno".into()
                    } else {
                        format!("{} ps", num(modal, 0))
                    }
                ),
                kv("Totale σ", format!("{} ps", num(sigma, 0))),
                kv("Durata di un bit", format!("{} ps", num(t_bit, 0))),
                kv(
                    "Bit rate massimo qui",
                    electron_guide::rate(physics::max_rate(sigma).min(1e15))
                ),
                kv(
                    "Lunghezza massima a questo bit rate",
                    if l_max.is_finite() {
                        format!("{} km", num(l_max, 1))
                    } else {
                        "senza limite".into()
                    }
                ),
            ]
            .spacing(6),
        );
        let verdict = wizard::verdict(
            if ok { Status::Ok } else { Status::Fail },
            if ok {
                "Gli impulsi restano separati".into()
            } else {
                "Gli impulsi si sovrappongono".into()
            },
            "regola: σ ≤ T/4 (circa 1 dB di penalità)".into(),
        );
        let why = wizard::explain(
            "Perché",
            vec![
                "Dispersione cromatica: la sorgente non è di un colore solo e ogni colore \
                 viaggia a velocità diversa. Allargamento = |D| · L · Δλ."
                    .into(),
                "Nella G.652 D è zero attorno a 1310 nm: lì un laser economico va lontano \
                 senza allargarsi. A 1550 nm si perde meno ma D vale 17 ps/(nm·km): servono \
                 laser DFB stretti e, oltre 80 km a 10G, la compensazione."
                    .into(),
                "Dispersione modale (solo multimodale): i modi fanno strade diverse. La fibra \
                 la dichiara come banda modale EMB in MHz·km: OM3 2000, OM4 4700 a 850 nm."
                    .into(),
            ],
        );
        column![verdict, k, why]
    }

    fn results_design(&self) -> Column<'_, Message> {
        let Some(d) = &self.design else {
            return column![wizard::verdict(
                Status::Fail,
                "Nessun modulo possibile".into(),
                "Cambia velocità o togli il vincolo della fibra singola.".into()
            )];
        };
        let s = &self.specs;
        let o = &d.chosen;
        let worst = Status::worst(d.checks.iter().map(|c| c.status));
        let line = if worst == Status::Fail {
            format!("{} su {}: non basta", o.module.pn, o.fiber.id)
        } else {
            format!("{} su {}", o.module.pn, o.fiber.id)
        };
        let sub = format!(
            "margine {} dB · {}",
            electron_guide::signed(o.margin, 1),
            match d.checks.iter().filter(|c| c.status != Status::Ok).count() {
                0 => "tutte le verifiche superate".to_string(),
                1 => "una verifica da guardare".to_string(),
                n => format!("{n} verifiche da guardare"),
            }
        );
        let key = card(
            column![
                title("Numeri chiave".into()),
                kv("Velocità", s.rate.label().to_string()),
                kv("Distanza", electron_guide::distance(s.distance)),
                kv(
                    "Lunghezza d'onda",
                    format!("{} nm", num(o.module.lambda_nm, 0))
                ),
                kv(
                    "Bilancio del modulo",
                    format!(
                        "{} dB ({} → {} dBm)",
                        num(o.module.budget(), 1),
                        num(o.module.tx.0, 1),
                        num(o.module.rx.0, 1)
                    )
                ),
                kv("Perdite", format!("{} dB", num(o.loss(), 2))),
                kv(
                    "Margine",
                    format!("{} dB", electron_guide::signed(o.margin, 1))
                ),
                kv(
                    "Moduli e cavo da 4 fibre",
                    format!("≈ {} €", num(o.cost, 0))
                ),
                kv(
                    "Totale con cavo scelto e apparati",
                    format!(
                        "≈ {} €",
                        num(
                            2.0 * o.module.eur + d.cable.eur_m * s.distance + d.plan.eur(),
                            0
                        )
                    )
                ),
            ]
            .spacing(6),
        );
        let checks: Vec<&electron_guide::Check> =
            d.checks.iter().filter(|c| c.step == self.step).collect();
        column![
            wizard::verdict(worst, line, sub),
            key,
            wizard::checks_card("Verifiche di questo passo", &checks),
            wizard::explain("Perché", self.explanation(d)),
        ]
    }

    fn explanation(&self, d: &Design) -> Vec<String> {
        let s = &self.specs;
        let o = &d.chosen;
        match self.step {
            0 => vec![
                format!(
                    "{} su {}: oltre i 100 m il rame non arriva, e la fibra non teme \
                     disturbi, fulmini né differenze di potenziale tra gli edifici.",
                    s.rate.label(),
                    electron_guide::distance(s.distance)
                ),
                "Ogni connessione (un pannello di permutazione) costa fino a 0,75 dB, ogni \
                 giunto a fusione fino a 0,3 dB: sui collegamenti corti pesano più della \
                 fibra."
                    .into(),
            ],
            1 => vec![
                if o.fiber.single_mode {
                    format!(
                        "Monomodale {}: nucleo di 8 µm, un solo modo, niente dispersione \
                         modale. Va a qualsiasi distanza e velocità; i moduli costano un po' \
                         di più, il cavo meno.",
                        o.fiber.id
                    )
                } else {
                    format!(
                        "Multimodale {}: nucleo di 50 µm e moduli VCSEL economici, ma la \
                         dispersione modale limita la portata (EMB {} MHz·km).",
                        o.fiber.id,
                        num(o.fiber.emb_850, 0)
                    )
                },
                "Regola pratica: dentro un edificio o un data center la multimodale OM4 basta \
                 e avanza; tra edifici e per tutto quello che deve durare vent'anni, la \
                 monomodale OS2."
                    .into(),
            ],
            2 => vec![
                format!(
                    "{} ({}) trasmette a {} nm, almeno {} dBm, e riceve fino a {} dBm: \
                     bilancio di {} dB.",
                    o.module.pn,
                    o.module.standard,
                    num(o.module.lambda_nm, 0),
                    num(o.module.tx.0, 1),
                    num(o.module.rx.0, 1),
                    num(o.module.budget(), 1)
                ),
                o.module.note.to_string(),
                "Le portate dichiarate (SR 300/400 m, LR 10 km, ER 40 km) già comprendono \
                 dispersione e penalità: sono il primo filtro."
                    .into(),
            ],
            3 => vec![
                format!(
                    "Perdite = fibra {} dB ({} dB/km × {}) + connessioni {} dB + giunti {} dB \
                     = {} dB.",
                    num(o.loss_fiber, 2),
                    num(o.fiber.cabled_at(o.module.lambda_nm), 2),
                    electron_guide::distance(s.distance),
                    num(o.loss_conn, 2),
                    num(o.loss_splice, 2),
                    num(o.loss(), 2)
                ),
                format!(
                    "Margine = {} − {} = {} dB. Per le monomodali si tengono 3 dB per \
                     riparazioni (ogni giunta in più) e invecchiamento.",
                    num(o.module.budget(), 1),
                    num(o.loss(), 2),
                    num(o.margin, 1)
                ),
                "Al contrario, con un collegamento troppo corto un modulo potente satura il \
                 ricevitore: si mette un attenuatore."
                    .into(),
            ],
            4 => {
                if o.fiber.single_mode {
                    vec![
                        format!(
                            "A {} nm la G.652 ha D = {} ps/(nm·km): su {} si accumulano {} \
                             ps/nm.",
                            num(o.module.lambda_nm, 0),
                            num(
                                physics::chromatic_dispersion(o.module.lambda_nm, 1312.0, 0.092),
                                1
                            ),
                            electron_guide::distance(s.distance),
                            num(o.dispersion, 0)
                        ),
                        format!(
                            "Un ricevitore NRZ a {} ne tollera circa {}: la tolleranza scende \
                             con il quadrato del bit rate, per questo i 25G restano a 1310 nm.",
                            electron_guide::rate(s.rate.lane_rate()),
                            num(o.dispersion_max, 0)
                        ),
                    ]
                } else {
                    vec![
                        format!(
                            "Su {} di {} la dispersione modale allarga l'impulso di circa {} \
                             ps; un bit dura {} ps.",
                            electron_guide::distance(s.distance),
                            o.fiber.id,
                            num(o.modal_ps, 0),
                            num(1e12 / s.rate.lane_rate(), 0)
                        ),
                        "È questo che fissa la portata delle multimodali: a 25G gli OM4 \
                         arrivano a 100 m, a 10G a 400."
                            .into(),
                    ]
                }
            }
            5 => {
                let c = &d.cable;
                let mut v = vec![format!(
                    "{}: {}. Ø {} mm, tiro massimo {} N.",
                    c.cable.name,
                    c.cable.construction,
                    num(c.cable.diameter_mm, 1),
                    num(c.cable.max_pull_n, 0)
                )];
                v.push(format!(
                    "{} fibre: ne usi {}, le altre sono la scorta per un guasto o per un \
                     secondo collegamento indipendente. Il costo in più è di pochi centesimi \
                     al metro, uno scavo nuovo no.",
                    c.fibers, c.used
                ));
                if s.site.laying == Laying::PowerConduit {
                    v.push(
                        "Nel tubo della linea elettrica va solo un cavo interamente dielettrico: \
                         niente armatura né tiranti metallici da mettere a terra. Se lo scavo è \
                         ancora aperto, un corrugato a parte da 40–50 mm costa poco e ti \
                         lascia cambiare la fibra senza toccare la linea."
                            .into(),
                    );
                }
                v
            }
            6 => {
                let p = &d.plan;
                if p.psu.is_some() {
                    vec![
                        format!(
                            "Lato casa basta un {} ({}): converte la fibra in RJ45 per il \
                             router. Al capo remoto serve un {} da {} a {} °C, perché un \
                             apparato da ufficio si ferma sotto zero.",
                            p.near.name,
                            p.near.kind,
                            p.far.kind,
                            num(p.far.t_min, 0),
                            num(p.far.t_max, 0)
                        ),
                        format!(
                            "Il PoE porta dati e alimentazione nello stesso cavo di rete: \
                             {} W riservati per classe, {} W consumati davvero.",
                            num(p.poe_class_w, 1),
                            num(p.poe_typ_w, 0)
                        ),
                        format!(
                            "Dalla linea a 230 V il quadretto prende circa {} W (al massimo \
                             {} W): si sommano agli altri carichi della linea.",
                            num(p.mains_typ_w, 0),
                            num(p.mains_max_w, 0)
                        ),
                    ]
                } else {
                    vec![
                        "Ai due capi due switch con porte SFP, in armadi al chiuso: nessun \
                         servizio da alimentare."
                            .into(),
                    ]
                }
            }
            _ => vec![
                "Prima di accendere: pulisci ogni connettore (anche quelli nuovi) e misura il \
                 collegamento con un power meter o un OTDR; il valore va confrontato con il \
                 bilancio."
                    .into(),
                "Le fibre si incrociano: il Tx di un capo va nell'Rx dell'altro (A→B, B→A \
                 sul pannello)."
                    .into(),
            ],
        }
    }
}
