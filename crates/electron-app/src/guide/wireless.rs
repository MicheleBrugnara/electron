//! La procedura guidata del collegamento radio: i campi di ogni passo, i disegni al centro
//! e i risultati con le verifiche a destra.

use std::collections::HashMap;

use iced::widget::{
    button, column, container, pick_list, row, scrollable, space, text, text_input, Column, Row,
};
use iced::{Alignment, Color, Element, Length, Task};

use electron_guide::wireless::parts::{self, Kind, Part, PARTS};
use electron_guide::wireless::standards::{self, Modulation, STANDARDS};
use electron_guide::wireless::terrain;
use electron_guide::wireless::{
    self, scenarios, AntennaPref, Design, Environment, Pick, Slot, Specs, STEPS,
};
use electron_guide::{dbm, distance, freq, rate, signed, step_status, Status};
use electron_rf::modulation::{self, Analog, Digital};
use electron_rf::propagation::{self, Model};

use super::drawings::{
    Band, Block, BlockDiagram, Constellation, Curve, Dot, Levels, Plot, Rule, Sketch, Step, Symbol,
};
use super::map::{MapMsg, MapState, MapView};
use super::wizard;
use crate::power::{card, kv, num, title};
use crate::rf::{number, thin};
use crate::{icons, theme, widgets, Message};

/// I campi numerici.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Freq,
    Distance,
    MinDistance,
    Rate,
    Ht,
    Hr,
    Walls,
    Vdd,
    Cable,
    Payload,
    SnrOut,
    AltA,
    AltB,
    SymRate,
    Battery,
    Temp,
    Duty,
    Hours,
    Extra,
}

impl Field {
    const ALL: [Field; 19] = [
        Field::AltA,
        Field::AltB,
        Field::SymRate,
        Field::Battery,
        Field::Temp,
        Field::Duty,
        Field::Hours,
        Field::Extra,
        Field::Freq,
        Field::Distance,
        Field::MinDistance,
        Field::Rate,
        Field::Ht,
        Field::Hr,
        Field::Walls,
        Field::Vdd,
        Field::Cable,
        Field::Payload,
        Field::SnrOut,
    ];

    /// Campo ammesso e se il valore è intero.
    fn range(&self) -> (f64, f64, bool) {
        match self {
            Field::Freq => (1e6, 100e9, false),
            Field::Distance => (0.5, 1e6, false),
            Field::MinDistance => (0.05, 1e5, false),
            Field::Rate => (1.0, 1e10, false),
            Field::Ht | Field::Hr => (0.1, 500.0, false),
            Field::Walls => (0.0, 20.0, true),
            Field::Vdd => (0.9, 60.0, false),
            Field::Cable => (0.0, 30.0, false),
            Field::Payload => (1.0, 255.0, true),
            Field::SnrOut => (0.0, 70.0, false),
            Field::AltA | Field::AltB => (-430.0, 8850.0, false),
            Field::SymRate => (10.0, 1e10, false),
            Field::Battery => (0.0, 1e6, false),
            Field::Temp => (-40.0, 60.0, false),
            Field::Duty => (0.0, 100.0, false),
            Field::Hours => (0.1, 1e5, false),
            Field::Extra => (0.0, 1e4, false),
        }
    }

    fn get(&self, s: &Specs) -> f64 {
        match self {
            Field::Freq => s.f,
            Field::Distance => s.distance,
            Field::MinDistance => s.min_distance,
            Field::Rate => s.rate_needed,
            Field::Ht => s.ht,
            Field::Hr => s.hr,
            Field::Walls => s.walls as f64,
            Field::Vdd => s.vdd,
            Field::Cable => s.cable_db,
            Field::Payload => s.payload as f64,
            Field::SnrOut => s.snr_out_db,
            Field::AltA => s.alt_a,
            Field::AltB => s.alt_b,
            Field::SymRate => s.sym_rate,
            Field::Battery => s.battery_wh,
            Field::Temp => s.temp_c,
            Field::Duty => s.duty_tx * 100.0,
            Field::Hours => s.hours_needed,
            Field::Extra => s.extra_w,
        }
    }

    fn set(&self, s: &mut Specs, v: f64) {
        match self {
            Field::Freq => s.f = v,
            Field::Distance => s.distance = v,
            Field::MinDistance => s.min_distance = v,
            Field::Rate => s.rate_needed = v,
            Field::Ht => s.ht = v,
            Field::Hr => s.hr = v,
            Field::Walls => s.walls = v as u32,
            Field::Vdd => s.vdd = v,
            Field::Cable => s.cable_db = v,
            Field::Payload => s.payload = v as u32,
            Field::SnrOut => s.snr_out_db = v,
            Field::AltA => {
                s.alt_a = v;
                s.profile = None;
            }
            Field::AltB => {
                s.alt_b = v;
                s.profile = None;
            }
            Field::SymRate => s.sym_rate = v,
            Field::Battery => s.battery_wh = v,
            Field::Temp => s.temp_c = v,
            Field::Duty => s.duty_tx = v / 100.0,
            Field::Hours => s.hours_needed = v,
            Field::Extra => s.extra_w = v,
        }
    }

    /// Il valore come si scrive nel campo.
    fn show(&self, v: f64) -> String {
        match self {
            Field::Freq | Field::Rate | Field::Distance | Field::MinDistance | Field::SymRate => {
                crate::rf::field(v)
            }
            _ => crate::power::plain(v),
        }
    }
}

macro_rules! choice {
    ($name:ident, $inner:ty, $fmt:expr) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct $name(pub $inner);
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                #[allow(clippy::redundant_closure_call)]
                f.write_str(&($fmt)(self.0))
            }
        }
    };
}

choice!(ScenarioC, usize, |i: usize| scenarios()[i].name.to_string());
choice!(StdC, usize, |i: usize| STANDARDS[i].name.to_string());
choice!(EnvC, Environment, |e: Environment| e.label().to_string());
choice!(PrefC, AntennaPref, |p: AntennaPref| p.label().to_string());
choice!(AvailC, f64, |a: f64| format!(
    "{} % ({})",
    num(a * 100.0, if a > 0.99 { 1 } else { 0 }),
    match a {
        a if a >= 0.999 => "ponte radio",
        a if a >= 0.99 => "affidabile",
        a if a >= 0.95 => "normale",
        _ => "di massima",
    }
));
choice!(BerC, f64, |b: f64| format!("BER {}", wireless::sci(b)));
choice!(WidthC, u32, |w: u32| format!("canale da {w} MHz"));
choice!(McsC, (u32, &'static str), |m: (u32, &'static str)| m
    .1
    .to_string());
choice!(CodeC, f64, |r: f64| standards::code_name(r).to_string());

/// Un modo dello standard nel menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModeC(pub usize, pub &'static str);

impl std::fmt::Display for ModeC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.1)
    }
}

/// Una voce del menu di un posto della catena.
#[derive(Debug, Clone, PartialEq)]
pub struct PickC(pub Pick, pub String);

impl std::fmt::Display for PickC {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

/// Che cosa mostra il centro al passo del canale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChanView {
    Profile,
    Loss,
}

/// Un messaggio della mappa, per il modulo della mappa.
pub fn map_msg(msg: MapMsg) -> Message {
    m(Msg::Map(msg))
}

/// Che cosa mostra il grafico della modulazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModView {
    Ber,
    Shannon,
    Constellation,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Step(usize),
    Scenario(ScenarioC),
    Standard(StdC),
    Mode(ModeC),
    Env(EnvC),
    Pref(PrefC),
    Avail(AvailC),
    Ber(BerC),
    Num(Field, String),
    Pick(Slot, PickC),
    AllAuto,
    View(ModView),
    Width(WidthC),
    Mcs(McsC),
    Code(CodeC),
    ImportProfile,
    ProfileLoaded(Result<(String, String), String>),
    ClearProfile,
    ChanView(ChanView),
    Map(MapMsg),
    /// Al primo passo: la mappa (`true`) o lo schizzo del percorso.
    WhereMap(bool),
    /// La nuvola della costellazione al limite richiesto (`true`) o con il collegamento.
    CloudAtLimit(bool),
}

pub struct WirelessState {
    step: usize,
    scenario: usize,
    specs: Specs,
    picks: HashMap<Slot, Pick>,
    buf: HashMap<Field, String>,
    design: Option<Design>,
    view: ModView,
    /// Al passo del canale: il profilo del terreno invece delle curve d'attenuazione.
    chan_view: ChanView,
    map: MapState,
    where_map: bool,
    /// L'ultimo errore nel leggere un profilo.
    profile_error: Option<String>,
    cloud_at_limit: bool,
}

impl Default for WirelessState {
    fn default() -> Self {
        let mut s = WirelessState {
            step: 0,
            scenario: 0,
            specs: Specs::default(),
            picks: HashMap::new(),
            buf: HashMap::new(),
            design: None,
            view: ModView::Ber,
            chan_view: ChanView::Loss,
            map: MapState::default(),
            where_map: false,
            profile_error: None,
            cloud_at_limit: false,
        };
        s.load(0);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Guide(super::Msg::Wireless(msg))
}

fn part(i: usize) -> &'static Part {
    &PARTS[i]
}

/// I colori dei blocchi.
const C_RADIO: Color = Color::from_rgb(0.36, 0.62, 1.0);
const C_AMP: Color = Color::from_rgb(0.29, 0.87, 0.5);
const C_FILTER: Color = Color::from_rgb(0.75, 0.52, 0.99);
const C_ANT: Color = Color::from_rgb(0.98, 0.75, 0.2);

impl WirelessState {
    pub fn step(&self) -> usize {
        self.step
    }

    pub fn sheet(&self) -> &'static str {
        STEPS[self.step].sheet
    }

    fn load(&mut self, n: usize) {
        let all = scenarios();
        self.scenario = n % all.len();
        self.specs = all[self.scenario].specs.clone();
        self.where_map = self.specs.env.outdoor() && self.specs.distance >= 300.0;
        self.chan_view = if self.terrain() {
            ChanView::Profile
        } else {
            ChanView::Loss
        };
        self.profile_error = None;
        self.picks.clear();
        self.fill();
        self.recompute();
    }

    /// Se il percorso ha un dislivello o un profilo: allora conta il terreno.
    fn terrain(&self) -> bool {
        self.specs.profile.is_some() || (self.specs.alt_a - self.specs.alt_b).abs() > 1.0
    }

    fn fill(&mut self) {
        for f in Field::ALL {
            self.buf.insert(f, f.show(f.get(&self.specs)));
        }
    }

    fn pick(&self, s: Slot) -> Pick {
        self.picks.get(&s).copied().unwrap_or(Pick::Auto)
    }

    fn recompute(&mut self) {
        // Una scelta fissata che non vale più (altra banda) torna automatica.
        let specs = self.specs.clone();
        self.picks.retain(|slot, p| match p {
            Pick::Part(i) => slot.candidates(&specs).contains(i),
            _ => true,
        });
        let picks = self.picks.clone();
        let fixed = move |s: Slot| picks.get(&s).copied().unwrap_or(Pick::Auto);
        self.design =
            wireless::propose(&self.specs, &fixed).map(|c| wireless::evaluate(&self.specs, &c));
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Step(i) => {
                self.step = i.min(STEPS.len() - 1);
                if self.step == 0 && self.where_map {
                    return self.map.request_tiles();
                }
                return Task::none();
            }
            Msg::Scenario(c) => {
                self.load(c.0);
                if self.step == 0 && self.where_map {
                    return self.map.request_tiles();
                }
                return Task::none();
            }
            Msg::Width(w) => {
                let (_, mcs) = standards::wifi_parts(self.specs.mode().id).unwrap_or((20, 0));
                let st = self.specs.standard();
                // La stessa MCS con la nuova larghezza, o la più alta che c'è.
                let pick = (0..=mcs)
                    .rev()
                    .find_map(|k| {
                        let id = standards::wifi_id(st.id, w.0, k);
                        st.modes.iter().position(|m| m.id == id)
                    })
                    .unwrap_or(self.specs.mode);
                self.specs.mode = pick;
            }
            Msg::Mcs(c) => {
                let (w, _) = standards::wifi_parts(self.specs.mode().id).unwrap_or((20, 0));
                let st = self.specs.standard();
                let id = standards::wifi_id(st.id, w, c.0 .0);
                if let Some(i) = st.modes.iter().position(|m| m.id == id) {
                    self.specs.mode = i;
                }
            }
            Msg::Code(c) => self.specs.code_rate = c.0,
            Msg::ImportProfile => {
                return Task::perform(
                    async {
                        // Annullato: un errore vuoto, che non si mostra.
                        let h = rfd::AsyncFileDialog::new()
                            .add_filter("Traccia GPX o KML", &["gpx", "kml"])
                            .pick_file()
                            .await
                            .ok_or_else(String::new)?;
                        let name = h.file_name();
                        String::from_utf8(h.read().await)
                            .map(|t| (name, t))
                            .map_err(|_| "Il file non è di testo.".to_string())
                    },
                    |r| m(Msg::ProfileLoaded(r)),
                );
            }
            Msg::ProfileLoaded(r) => match r.and_then(|(name, t)| terrain::parse(&name, &t)) {
                Ok(p) => {
                    self.specs.set_profile(p);
                    self.specs.env = Environment::LineOfSight;
                    self.specs.walls = 0;
                    self.chan_view = ChanView::Profile;
                    self.profile_error = None;
                    self.fill();
                }
                Err(e) if e.is_empty() => return Task::none(),
                Err(e) => self.profile_error = Some(e),
            },
            Msg::ClearProfile => {
                self.specs.profile = None;
                self.fill();
            }
            Msg::ChanView(v) => {
                self.chan_view = v;
                return Task::none();
            }
            Msg::WhereMap(v) => {
                self.where_map = v;
                if v {
                    return self.map.request_tiles();
                }
                return Task::none();
            }
            Msg::Map(mm) => {
                let clicked = matches!(mm, MapMsg::Click(..));
                let (task, prof) = self.map.update(mm);
                if let (true, Some(a), Some(b)) = (clicked, self.map.a, self.map.b) {
                    // La distanza in pianta si aggiorna subito, senza aspettare le quote:
                    // il vecchio profilo non vale più per i punti nuovi.
                    self.specs.distance = terrain::haversine(a.0, a.1, b.0, b.1).round().max(1.0);
                    self.specs.profile = None;
                    self.fill();
                }
                match prof {
                    Some(p) => {
                        self.specs.set_profile(p);
                        self.specs.env = Environment::LineOfSight;
                        self.specs.walls = 0;
                        self.profile_error = None;
                        self.fill();
                    }
                    None if !clicked => return task,
                    None => {}
                }
                self.recompute();
                return task;
            }
            Msg::CloudAtLimit(v) => {
                self.cloud_at_limit = v;
                return Task::none();
            }
            Msg::Standard(c) => {
                self.specs.set_standard(c.0);
                self.picks.clear();
                self.fill();
            }
            Msg::Mode(c) => self.specs.mode = c.0,
            Msg::Env(c) => {
                self.specs.env = c.0;
                if c.0.indoor() && self.specs.walls == 0 {
                    self.specs.walls = 1;
                }
                if c.0.outdoor() {
                    self.specs.walls = 0;
                }
                self.fill();
            }
            Msg::Pref(c) => {
                self.specs.antennas = c.0;
                self.picks.remove(&Slot::TxAnt);
                self.picks.remove(&Slot::RxAnt);
            }
            Msg::Avail(c) => self.specs.availability = c.0,
            Msg::Ber(c) => self.specs.ber = c.0,
            Msg::Num(f, s) => {
                let (lo, hi, int) = f.range();
                if let Some(v) = number(&s).filter(|v| *v >= lo && *v <= hi) {
                    if !int || v.fract() == 0.0 {
                        f.set(&mut self.specs, v);
                    }
                }
                self.buf.insert(f, s);
            }
            Msg::Pick(slot, p) => {
                self.picks.insert(slot, p.0);
                // Radio e antenna integrate vanno insieme: scegliendo l'una si fissa
                // l'altra, e una parte separata libera il posto accanto.
                let (other, extra) = match slot {
                    Slot::TxRadio => (Some(Slot::TxAnt), [Slot::TxFem, Slot::TxFilter]),
                    Slot::TxAnt => (Some(Slot::TxRadio), [Slot::TxFem, Slot::TxFilter]),
                    Slot::RxRadio => (Some(Slot::RxAnt), [Slot::RxLna, Slot::RxFilter]),
                    Slot::RxAnt => (Some(Slot::RxRadio), [Slot::RxLna, Slot::RxFilter]),
                    _ => (None, [slot, slot]),
                };
                if let (Some(o), Pick::Part(i)) = (other, p.0) {
                    let pair = part(i).pair;
                    if !pair.is_empty() {
                        if let Some(j) = parts::find(pair) {
                            self.picks.insert(o, Pick::Part(j));
                        }
                        for e in extra {
                            self.picks.insert(e, Pick::None);
                        }
                    } else if let Some(Pick::Part(j)) = self.picks.get(&o).copied() {
                        if part(j).integrated() {
                            self.picks.remove(&o);
                            for e in extra {
                                self.picks.remove(&e);
                            }
                        }
                    }
                }
            }
            Msg::AllAuto => self.picks.clear(),
            Msg::View(v) => {
                self.view = v;
                return Task::none();
            }
        }
        self.recompute();
        Task::none()
    }

    fn statuses(&self) -> Vec<Status> {
        match &self.design {
            Some(d) => step_status(STEPS.len(), &d.checks),
            None => vec![Status::Fail; STEPS.len()],
        }
    }

    // ================================================================================
    // Pannello di sinistra
    // ================================================================================

    pub fn view_left(&self) -> Element<'_, Message> {
        let stepper = wizard::stepper(&STEPS, self.step, &self.statuses(), |i| m(Msg::Step(i)));
        let body = match self.step {
            0 => self.left_requirements(),
            1 => self.left_channel(),
            2 => self.left_modulation(),
            3 => self.left_parts(),
            4 => self.left_budget(),
            _ => self.left_system(),
        };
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

    fn field<'a>(&self, label: &'static str, f: Field, unit: &'static str) -> Element<'a, Message> {
        let s = self.buf.get(&f).cloned().unwrap_or_default();
        let (lo, hi, int) = f.range();
        let ok = number(&s).is_some_and(|v| v >= lo && v <= hi && (!int || v.fract() == 0.0));
        crate::power::field_row(label, &s, ok, unit, move |v| m(Msg::Num(f, v)))
    }

    fn hint<'a>(s: impl Into<String>) -> Element<'a, Message> {
        text(s.into())
            .size(theme::TEXT_XS)
            .style(theme::text_muted)
            .into()
    }

    fn picker<'a, T>(
        options: Vec<T>,
        selected: Option<T>,
        on: impl Fn(T) -> Message + 'a,
    ) -> Element<'a, Message>
    where
        T: std::fmt::Display + Clone + PartialEq + 'a,
    {
        pick_list(options, selected, on)
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM)
            .into()
    }

    fn mode_picker(&self) -> Element<'_, Message> {
        let s = &self.specs;
        let st = s.standard();
        let md = s.mode();
        // Wi-Fi: larghezza di canale e MCS si scelgono separatamente.
        if let (true, Some((w, mcs))) = (s.wifi(), standards::wifi_parts(md.id)) {
            let mut widths: Vec<WidthC> = Vec::new();
            let mut list: Vec<McsC> = Vec::new();
            for m in st.modes {
                if let Some((mw, mm)) = standards::wifi_parts(m.id) {
                    if !widths.contains(&WidthC(mw)) {
                        widths.push(WidthC(mw));
                    }
                    if mw == w {
                        let name = m.name.split_once(" · ").map(|x| x.1).unwrap_or(m.name);
                        list.push(McsC((mm, name)));
                    }
                }
            }
            let sel = list.iter().copied().find(|c| c.0 .0 == mcs);
            return column![
                Self::picker(widths, Some(WidthC(w)), |c| m(Msg::Width(c))),
                Self::picker(list, sel, |c| m(Msg::Mcs(c))),
            ]
            .spacing(theme::SPACE_SM)
            .into();
        }
        let modes: Vec<ModeC> = st
            .modes
            .iter()
            .enumerate()
            .map(|(i, md)| ModeC(i, md.name))
            .collect();
        let sel = modes.get(s.mode).copied();
        let pick = Self::picker(modes, sel, |c| m(Msg::Mode(c)));
        // Personalizzato digitale: velocità di simbolo e codice a scelta.
        if st.id == "custom" && !md.modulation.is_analog() {
            let codes: Vec<CodeC> = standards::CODE_RATES.iter().map(|c| CodeC(c.0)).collect();
            let csel = codes
                .iter()
                .copied()
                .find(|c| (c.0 - s.code_rate).abs() < 1e-9);
            let coded = md.coding_gain_db > 0.0 || s.code_rate >= 0.999;
            let mut col = column![
                pick,
                self.field("Velocità di simbolo", Field::SymRate, "Bd"),
            ]
            .spacing(theme::SPACE_SM);
            if coded {
                col = col.push(Self::picker(codes, csel, |c| m(Msg::Code(c))));
            }
            col = col.push(Self::hint(format!(
                "{} · {} · banda di rumore {}",
                md.modulation.label(),
                rate(md.rate),
                freq(md.bandwidth)
            )));
            return col.into();
        }
        pick
    }

    fn quality_picker(&self) -> Element<'_, Message> {
        if self.specs.mode().modulation.is_analog() {
            self.field("SNR voluto in uscita", Field::SnrOut, "dB")
        } else {
            let opts: Vec<BerC> = [1e-3, 1e-4, 1e-5, 1e-6].into_iter().map(BerC).collect();
            let sel = opts
                .iter()
                .copied()
                .find(|b| (b.0 - self.specs.ber).abs() < b.0 * 1e-6);
            row![
                text("Qualità")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                container(Self::picker(opts, sel, |b| m(Msg::Ber(b)))).width(150),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        }
    }

    fn left_requirements(&self) -> Element<'_, Message> {
        let s = &self.specs;
        let st = s.standard();
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Parti da un esempio"));
        col = col.push(Self::picker(
            (0..scenarios().len()).map(ScenarioC).collect(),
            Some(ScenarioC(self.scenario)),
            |c| m(Msg::Scenario(c)),
        ));
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Standard e modo"));
        col = col.push(Self::picker(
            (0..STANDARDS.len()).map(StdC).collect(),
            Some(StdC(s.standard)),
            |c| m(Msg::Standard(c)),
        ));
        col = col.push(self.mode_picker());
        col = col.push(Self::hint(st.uses));
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Dove"));
        let wtab = |label: &'static str, v: bool| -> Element<'static, Message> {
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .width(Length::Fill)
                .padding([5, 8])
                .style(theme::tab(self.where_map == v))
                .on_press(m(Msg::WhereMap(v)))
                .into()
        };
        col = col.push(crate::rf::segmented(vec![
            wtab("Mappa", true),
            wtab(
                if self.terrain() && self.specs.env.outdoor() {
                    "Profilo"
                } else {
                    "Schizzo"
                },
                false,
            ),
        ]));
        if self.where_map {
            let mp = &self.map;
            col = col.push(
                row![
                    text_input("Cerca un luogo (Invio)", &mp.query)
                        .on_input(|q| m(Msg::Map(MapMsg::Query(q))))
                        .on_submit(m(Msg::Map(MapMsg::Search)))
                        .padding([5, 8])
                        .size(theme::TEXT_SM),
                    button(text("−").size(theme::TEXT_SM))
                        .padding([5, 10])
                        .style(theme::ghost)
                        .on_press(m(Msg::Map(MapMsg::Step(-1)))),
                    button(text("+").size(theme::TEXT_SM))
                        .padding([5, 10])
                        .style(theme::ghost)
                        .on_press(m(Msg::Map(MapMsg::Step(1)))),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
            if mp.places.len() > 1 {
                for (i, pl) in mp.places.iter().enumerate().take(6) {
                    col = col.push(
                        button(text(super::drawings::short(&pl.name, 48)).size(theme::TEXT_XS))
                            .width(Length::Fill)
                            .padding([3, 8])
                            .style(theme::ghost)
                            .on_press(m(Msg::Map(MapMsg::Goto(i)))),
                    );
                }
            }
            let mp = &self.map;
            let pick = |label: &'static str, b: bool| -> Element<'static, Message> {
                button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(theme::tab(mp.placing_b == b))
                    .on_press(m(Msg::Map(MapMsg::Placing(b))))
                    .into()
            };
            col = col.push(crate::rf::segmented(vec![
                pick("Il clic posa A", false),
                pick("Il clic posa B", true),
            ]));
            let ll = |p: Option<(f64, f64)>| match p {
                Some((la, lo)) => format!("{:.5}° N, {:.5}° E", la, lo),
                None => "—".into(),
            };
            col = col.push(kv("A", ll(mp.a)));
            col = col.push(kv("B", ll(mp.b)));
            col = col.push(Self::hint(
                "Posa A e B con un clic: la distanza in pianta si calcola subito dai due \
                 punti (puoi sempre correggerla a mano), le quote del terreno lungo la retta \
                 si scaricano da sole (modello Copernicus a 90 m) e la mappa mostra azimut \
                 e tilt di ogni antenna. Servono la connessione a Internet e un po' di pazienza al \
                 primo caricamento.",
            ));
        }
        col = col.push(self.field(
            if self.map.a.is_some() && self.map.b.is_some() && self.where_map {
                "Distanza in pianta (dalla mappa)"
            } else {
                "Distanza in pianta"
            },
            Field::Distance,
            "m",
        ));
        col = col.push(self.field("Altezza antenna A sul suolo", Field::Ht, "m"));
        col = col.push(self.field("Altezza antenna B sul suolo", Field::Hr, "m"));
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Specifiche"));
        col = col.push(self.field("Frequenza", Field::Freq, "Hz"));
        col = col.push(Self::hint(format!(
            "Banda: {} – {}",
            freq(st.f_lo),
            freq(st.f_hi)
        )));
        if !s.mode().modulation.is_analog() {
            col = col.push(self.field("Bit rate che serve", Field::Rate, "b/s"));
        }
        col = col.push(self.quality_picker());
        col = col.push(self.field("Alimentazione", Field::Vdd, "V"));
        if st.duty_cycle.is_some() {
            col = col.push(self.field("Byte per messaggio", Field::Payload, "B"));
        }
        col = col.push(Self::hint(
            "Scrivi i numeri con i prefissi: 868M, 2.44G, 3k (metri), 250k (bit/s).",
        ));
        col.into()
    }

    fn left_channel(&self) -> Element<'_, Message> {
        let s = &self.specs;
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Ambiente"));
        col = col.push(Self::picker(
            Environment::ALL.iter().copied().map(EnvC).collect(),
            Some(EnvC(s.env)),
            |c| m(Msg::Env(c)),
        ));
        col = col.push(Self::hint(format!(
            "Modello: {} · ombra σ = {} dB · echi {}",
            s.model().label(),
            num(s.env.shadow_db(), 0),
            s.env.fading().label()
        )));
        col = col.push(self.field("Distanza in pianta", Field::Distance, "m"));
        col = col.push(self.field("Altezza antenna A sul suolo", Field::Ht, "m"));
        col = col.push(self.field("Altezza antenna B sul suolo", Field::Hr, "m"));
        if s.env.outdoor() {
            col = col.push(space::vertical().height(4));
            col = col.push(widgets::section("Terreno"));
            col = col.push(self.field("Quota del suolo in A", Field::AltA, "m s.l.m."));
            col = col.push(self.field("Quota del suolo in B", Field::AltB, "m s.l.m."));
            let mut buttons = row![
                button(text("Importa profilo GPX/KML…").size(theme::TEXT_SM))
                    .padding([5, 10])
                    .style(theme::ghost)
                    .on_press(m(Msg::ImportProfile))
            ]
            .spacing(6);
            if s.profile.is_some() {
                buttons = buttons.push(
                    button(text("Togli").size(theme::TEXT_SM))
                        .padding([5, 10])
                        .style(theme::ghost)
                        .on_press(m(Msg::ClearProfile)),
                );
            }
            col = col.push(buttons);
            col =
                col.push(Self::hint(match (&s.profile, &self.profile_error) {
                    (_, Some(e)) => e.clone(),
                    (Some(p), None) => {
                        format!(
                    "{}: {} punti, {} in pianta, da {} m a {} m. Disegna la traccia in linea \
                     retta da A a B.",
                    if p.name.is_empty() { "Profilo" } else { &p.name },
                    p.points.len(),
                    distance(p.length()),
                    num(p.start_alt(), 0),
                    num(p.end_alt(), 0)
                )
                    }
                    (None, None) => "Senza profilo il suolo va in linea retta tra le due quote. \
                     Disegna una traccia da A a B in un programma di cartografia (o esporta \
                     un percorso) e importala in GPX o KML con le quote."
                        .into(),
                }));
            let tab = |label: &'static str, v: ChanView| -> Element<'static, Message> {
                button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(theme::tab(self.chan_view == v))
                    .on_press(m(Msg::ChanView(v)))
                    .into()
            };
            if self.terrain() {
                col = col.push(space::vertical().height(4));
                col = col.push(widgets::section("Al centro"));
                col = col.push(crate::rf::segmented(vec![
                    tab("Profilo", ChanView::Profile),
                    tab("Attenuazione", ChanView::Loss),
                ]));
            }
        }
        if s.env.indoor() {
            col = col.push(self.field("Pareti attraversate", Field::Walls, ""));
            col = col.push(Self::hint(format!(
                "Una parete in laterizio a {} toglie circa {} dB.",
                freq(s.f),
                num(wireless::wall_loss_db(s.f), 1)
            )));
        }
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Affidabilità"));
        let opts: Vec<AvailC> = [0.9, 0.95, 0.99, 0.999].into_iter().map(AvailC).collect();
        let sel = opts
            .iter()
            .copied()
            .find(|a| (a.0 - s.availability).abs() < 1e-9);
        col = col.push(Self::picker(opts, sel, |a| m(Msg::Avail(a))));
        col = col.push(Self::hint(
            "La percentuale di posti (o di tempo) in cui il collegamento deve funzionare.",
        ));
        col = col.push(self.field("Distanza minima", Field::MinDistance, "m"));
        col = col.push(Self::hint(
            "Quanto possono avvicinarsi i nodi: dà il segnale più forte che B deve reggere.",
        ));
        col.into()
    }

    fn left_modulation(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Modo dello standard"));
        col = col.push(self.mode_picker());
        let md = self.specs.mode();
        if !md.note.is_empty() {
            col = col.push(Self::hint(md.note));
        }
        col = col.push(self.quality_picker());
        if !md.modulation.is_analog() {
            col = col.push(space::vertical().height(4));
            col = col.push(widgets::section("Grafico"));
            let tab = |label: &'static str, v: ModView| -> Element<'static, Message> {
                button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                    .width(Length::Fill)
                    .padding([5, 8])
                    .style(theme::tab(self.view == v))
                    .on_press(m(Msg::View(v)))
                    .into()
            };
            col = col.push(crate::rf::segmented(vec![
                tab("BER", ModView::Ber),
                tab("Shannon", ModView::Shannon),
                tab("Costellazione", ModView::Constellation),
            ]));
            if self.view == ModView::Constellation {
                let tab = |label: &'static str, v: bool| -> Element<'static, Message> {
                    button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(theme::tab(self.cloud_at_limit == v))
                        .on_press(m(Msg::CloudAtLimit(v)))
                        .into()
                };
                col = col.push(crate::rf::segmented(vec![
                    tab("Il collegamento", false),
                    tab("Al limite", true),
                ]));
                col = col.push(Self::hint(
                    "I punti bianchi sono i simboli ideali, le linee tratteggiate le soglie di \
                     decisione. La nuvola blu sono i simboli ricevuti con il rumore nel caso \
                     peggiore; in rosso quelli che passano la soglia e diventano errori (prima \
                     della correzione). Prova una modulazione più densa: i punti si \
                     avvicinano e la nuvola li confonde.",
                ));
            }
        }
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("La modulazione"));
        col = col.push(kv("Tipo", md.modulation.label()));
        if let Modulation::Digital(d) = md.modulation {
            col = col.push(kv("Bit per simbolo", num(d.bits(), 0)));
            col = col.push(kv(
                "Rivelazione",
                if d.coherent() {
                    "coerente".into()
                } else {
                    "non coerente".into()
                },
            ));
            col = col.push(kv(
                "PA",
                if d.needs_linear_pa() {
                    "lineare".into()
                } else {
                    "anche saturato".into()
                },
            ));
            col = col.push(kv("Bit rate", rate(md.rate)));
        }
        if let Modulation::Analog(a, w) = md.modulation {
            col = col.push(kv("Banda del messaggio", freq(w)));
            col = col.push(kv("Banda occupata", freq(a.bandwidth(w))));
        }
        col = col.push(kv("Banda di rumore", freq(md.bandwidth)));
        if md.coding_gain_db > 0.0 {
            col = col.push(kv(
                "Guadagno di codifica",
                format!("{} dB", num(md.coding_gain_db, 1)),
            ));
        }
        col.into()
    }

    fn slot_picker(&self, slot: Slot) -> Element<'_, Message> {
        let auto_now = self
            .design
            .as_ref()
            .and_then(|d| slot.get(&d.chain))
            .map(|i| short_name(part(i)))
            .unwrap_or_else(|| "nessuno".into());
        let mut opts = vec![PickC(Pick::Auto, format!("Automatico · {auto_now}"))];
        if slot.optional() {
            opts.push(PickC(Pick::None, "Nessuno".into()));
        }
        for i in slot.candidates(&self.specs) {
            opts.push(PickC(Pick::Part(i), short_name(part(i))));
        }
        let current = self.pick(slot);
        let sel = opts.iter().find(|o| o.0 == current).cloned();
        column![
            text(slot.label())
                .size(theme::TEXT_XS)
                .style(theme::text_secondary),
            pick_list(opts, sel, move |p| m(Msg::Pick(slot, p)))
                .width(Length::Fill)
                .padding([4, 8])
                .text_size(theme::TEXT_SM),
        ]
        .spacing(3)
        .into()
    }

    fn left_parts(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Antenne"));
        col = col.push(Self::picker(
            [
                AntennaPref::Omni,
                AntennaPref::Directional,
                AntennaPref::Any,
            ]
            .into_iter()
            .map(PrefC)
            .collect(),
            Some(PrefC(self.specs.antennas)),
            |c| m(Msg::Pref(c)),
        ));
        col = col.push(space::vertical().height(4));
        col = col.push(
            row![
                widgets::section("Nodo A · trasmette"),
                space::horizontal(),
                button(text("Tutto automatico").size(theme::TEXT_XS))
                    .padding([2, 8])
                    .style(theme::ghost)
                    .on_press_maybe((!self.picks.is_empty()).then(|| m(Msg::AllAuto))),
            ]
            .align_y(Alignment::Center),
        );
        for s in [Slot::TxRadio, Slot::TxFem, Slot::TxFilter, Slot::TxAnt] {
            col = col.push(self.slot_picker(s));
        }
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Nodo B · riceve"));
        for s in [Slot::RxAnt, Slot::RxFilter, Slot::RxLna, Slot::RxRadio] {
            col = col.push(self.slot_picker(s));
        }
        col = col.push(self.field("Cavi e connettori, per lato", Field::Cable, "dB"));
        col = col.push(Self::hint(
            "\"Automatico\" sceglie la catena più semplice che chiude il collegamento con almeno \
             3 dB di margine. Fissa una parte e il resto si riadatta.",
        ));
        col.into()
    }

    fn left_budget(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Prova a cambiare"));
        col = col.push(self.field("Distanza", Field::Distance, "m"));
        col = col.push(self.field("Cavi e connettori, per lato", Field::Cable, "dB"));
        let opts: Vec<AvailC> = [0.9, 0.95, 0.99, 0.999].into_iter().map(AvailC).collect();
        let sel = opts
            .iter()
            .copied()
            .find(|a| (a.0 - self.specs.availability).abs() < 1e-9);
        col = col.push(Self::picker(opts, sel, |a| m(Msg::Avail(a))));
        col = col.push(self.mode_picker());
        col = col.push(self.slot_picker(Slot::RxLna));
        col = col.push(self.slot_picker(Slot::RxAnt));
        col = col.push(Self::hint(
            "Ogni cambio rifà il bilancio: guarda come si sposta il margine sul diagramma.",
        ));
        col.into()
    }

    fn left_system(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Alimentazione"));
        col = col.push(self.field("Tensione dei nodi", Field::Vdd, "V"));
        col = col.push(Self::hint(
            "Le parti che non reggono questa tensione vogliono un regolatore: le trovi tra le \
             verifiche.",
        ));
        col = col.push(space::vertical().height(4));
        col = col.push(widgets::section("Energia del nodo A"));
        col = col.push(self.field("Tempo in trasmissione", Field::Duty, "%"));
        col = col.push(self.field("Altri carichi (telecamera…)", Field::Extra, "W"));
        col = col.push(self.field("Batteria (0 = rete)", Field::Battery, "Wh"));
        if self.specs.battery_wh > 0.0 {
            col = col.push(self.field("Temperatura minima", Field::Temp, "°C"));
            col = col.push(self.field("Autonomia voluta", Field::Hours, "h"));
        }
        col = col.push(Self::hint(if self.specs.wifi() {
            "Il Wi-Fi resta in ascolto tra un pacchetto e l'altro: fuori dalla trasmissione \
                 conta la corrente di ricezione. Al freddo la batteria dà meno capacità."
        } else {
            "Tra un messaggio e l'altro la radio dorme (corrente trascurabile): conta solo \
                 il tempo in trasmissione. Al freddo la batteria dà meno capacità."
        }));
        if let Some(d) = &self.design {
            col = col.push(space::vertical().height(4));
            col = col.push(widgets::section("Riepilogo"));
            col = col.push(kv("Standard", self.specs.standard().name.into()));
            col = col.push(kv("Frequenza", freq(self.specs.f)));
            col = col.push(kv("Distanza", distance(self.specs.distance)));
            col = col.push(kv("Margine", format!("{} dB", signed(d.link_margin, 1))));
            col = col.push(kv("Portata", distance(d.max_range)));
        }
        col.into()
    }

    // ================================================================================
    // Centro
    // ================================================================================

    fn header(&self) -> Element<'_, Message> {
        let s = STEPS[self.step];
        container(
            row![
                column![
                    text(format!("{} · {}", self.step + 1, s.title))
                        .size(theme::TEXT_LG)
                        .font(theme::SANS_SEMIBOLD),
                    text(s.subtitle)
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary),
                ]
                .spacing(2),
                space::horizontal(),
                widgets::labeled_button(
                    icons::Glyph::Book,
                    if s.sheet == "modulazioni" {
                        "Modulazioni e capacità"
                    } else {
                        "Collegamento radio"
                    },
                    icons::Tone::Normal,
                    Some(Message::ShowSheet(s.sheet)),
                    theme::ghost,
                ),
            ]
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let Some(d) = &self.design else {
            return container(
                text(
                    "Nessuna radio del catalogo lavora con queste specifiche: cambia standard, \
                      modo o frequenza.",
                )
                .size(theme::TEXT_MD)
                .style(theme::text_secondary),
            )
            .padding(24)
            .into();
        };
        let body: Element<'_, Message> = match self.step {
            0 => self.center_requirements(d),
            1 => self.center_channel(d),
            2 => self.center_modulation(d),
            3 => self.center_parts(d),
            4 => self.center_budget(d),
            _ => self.center_system(d),
        };
        column![self.header(), body].height(Length::Fill).into()
    }

    fn center_requirements(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let st = s.standard();
        let md = s.mode();
        let fres = (s.env.outdoor() && s.distance >= 20.0)
            .then(|| propagation::fresnel_radius(s.f, s.distance / 2.0, s.distance / 2.0));
        let sketch = Sketch {
            ht: s.ht,
            hr: s.hr,
            distance: distance(s.distance),
            walls: if s.env.indoor() { s.walls } else { 0 },
            indoor: s.env.indoor(),
            fresnel: fres,
            d_m: s.distance,
            env: s.env.label().to_string(),
            a_label: "A · trasmette".into(),
            b_label: "B · riceve".into(),
        };
        let std_card = card(
            column![
                title(st.name.to_string()),
                kv("Banda", format!("{} – {}", freq(st.f_lo), freq(st.f_hi))),
                kv("Potenza massima", format!("{} EIRP", dbm(st.eirp_max_dbm))),
                kv(
                    "Ciclo di lavoro",
                    st.duty_cycle
                        .map(|c| format!("≤ {} %", num(c * 100.0, 0)))
                        .unwrap_or_else(|| "libero".into())
                ),
                text(st.regulation)
                    .size(theme::TEXT_XS)
                    .style(theme::text_accent),
                text(st.uses)
                    .size(theme::TEXT_XS)
                    .style(theme::text_secondary),
            ]
            .spacing(6),
        );
        let mode_card = card(
            column![
                title(md.name.to_string()),
                kv("Modulazione", md.modulation.label()),
                kv(
                    "Bit rate",
                    if md.modulation.is_analog() {
                        "analogica".into()
                    } else {
                        rate(md.rate)
                    }
                ),
                kv("Banda di rumore", freq(md.bandwidth)),
                kv(
                    "λ",
                    format!("{} cm", num(electron_rf::antenna::C0 / s.f * 100.0, 1))
                ),
                text(md.note)
                    .size(theme::TEXT_XS)
                    .style(theme::text_secondary),
            ]
            .spacing(6),
        );
        if self.where_map {
            // Azimut e tilt solo se il profilo è quello dei due punti sulla mappa.
            let same =
                |x: (f64, f64), y: (f64, f64)| (x.0 - y.0).abs() < 1e-6 && (x.1 - y.1).abs() < 1e-6;
            let ok = match (
                s.profile.as_ref().and_then(|p| p.ends),
                self.map.a,
                self.map.b,
            ) {
                (Some([pa, pb]), Some(a), Some(b)) => same(pa, a) && same(pb, b),
                _ => false,
            };
            let view = MapView {
                st: &self.map,
                azimuth: d.path.azimuth.filter(|_| ok),
                tilt: ok.then_some((d.path.tilt_a, d.path.tilt_b)),
            };
            return column![
                container(
                    iced::widget::canvas(view)
                        .width(Length::Fill)
                        .height(Length::Fill)
                )
                .padding([0, 12])
                .height(Length::Fill),
                row![std_card, mode_card]
                    .spacing(12)
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 12.0,
                        left: 12.0
                    }),
            ]
            .spacing(12)
            .into();
        }
        if self.terrain() && s.env.outdoor() {
            // Con le quote (dalla mappa o da un file) A e B stanno sul profilo vero.
            return column![
                container(crate::export::chart(
                    self.profile_plot(d),
                    "profilo-percorso",
                    Length::Fill,
                    Length::Fill,
                ))
                .padding([0, 12])
                .height(Length::Fill),
                row![std_card, mode_card]
                    .spacing(12)
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 12.0,
                        bottom: 12.0,
                        left: 12.0
                    }),
            ]
            .spacing(12)
            .into();
        }
        column![
            container(crate::export::chart(
                sketch,
                "percorso-radio",
                Length::Fill,
                300
            ))
            .padding([0, 12]),
            row![std_card, mode_card].spacing(12).padding([0, 12]),
        ]
        .spacing(12)
        .into()
    }

    /// Il profilo del terreno con la linea di vista e la prima zona di Fresnel.
    fn profile_plot(&self, d: &Design) -> Plot {
        let s = &self.specs;
        let prof = s.path_profile();
        let pc = &d.path;
        let len = prof.length().max(1.0);
        let n = 240;
        let k_r = 2.0 * terrain::K_FACTOR * 6_371_000.0;
        let mut ground = Vec::new();
        let mut los = Vec::new();
        let mut f60 = Vec::new();
        let mut f_lo = Vec::new();
        let mut f_hi = Vec::new();
        for i in 0..=n {
            let x = len * i as f64 / n as f64;
            let line = pc.z_a + (pc.z_b - pc.z_a) * x / len;
            let r1 = propagation::fresnel_radius(s.f, x.max(1e-3), (len - x).max(1e-3));
            ground.push((x / 1000.0, prof.ground(x) + x * (len - x) / k_r));
            los.push((x / 1000.0, line));
            f60.push((x / 1000.0, line - 0.6 * r1));
            f_lo.push((x / 1000.0, line - r1));
            f_hi.push((x / 1000.0, line + r1));
        }
        let all = ground.iter().chain(f_hi.iter()).chain(f_lo.iter());
        let (lo, hi) = all.fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let step = crate::dsp::chart::nice_step((hi - lo).max(10.0), 8.0);
        let mut p = Plot::new(
            (0.0, len / 1000.0),
            ((lo / step).floor() * step, (hi / step).ceil() * step + step),
        );
        p.x_fmt = |v| format!("{} km", tick(v));
        p.y_fmt = |v| format!("{} m", num(v, 0));
        p.x_label = "distanza da A".into();
        p.y_label = "quota sul livello del mare".into();
        p.legend = true;
        p.header = format!(
            "Profilo {} · terreno con la curvatura (k = 4/3) e prima zona di Fresnel a {}",
            if s.profile.is_some() {
                "importato"
            } else {
                "in linea retta tra le quote"
            },
            freq(s.f)
        );
        let warn = Color::from_rgb(0.98, 0.75, 0.2);
        p.curves.push(Curve {
            label: "zona di Fresnel".into(),
            color: Color::from_rgba(0.56, 0.78, 1.0, 0.6),
            points: f_hi,
            strong: false,
        });
        p.curves.push(Curve {
            label: String::new(),
            color: Color::from_rgba(0.56, 0.78, 1.0, 0.6),
            points: f_lo,
            strong: false,
        });
        p.curves.push(Curve {
            label: "60 %".into(),
            color: warn,
            points: f60,
            strong: false,
        });
        p.curves.push(Curve {
            label: "linea di vista".into(),
            color: theme::CHANNELS[0],
            points: los,
            strong: true,
        });
        p.curves.push(Curve {
            label: "terreno".into(),
            color: Color::from_rgb(0.75, 0.6, 0.42),
            points: ground,
            strong: true,
        });
        // I due pali: dal terreno all'antenna.
        let mast = Color::from_rgb(0.85, 0.87, 0.9);
        for (x, z) in [(0.0, pc.z_a), (len, pc.z_b)] {
            p.curves.push(Curve {
                label: String::new(),
                color: mast,
                points: vec![(x / 1000.0, prof.ground(x)), (x / 1000.0, z)],
                strong: true,
            });
        }
        p.dots.push(Dot {
            label: format!("A {} m, inclina {}°", num(pc.z_a, 0), signed(pc.tilt_a, 1)),
            x: 0.0,
            y: pc.z_a,
            color: theme::CHANNELS[0],
        });
        p.dots.push(Dot {
            label: format!("B {} m, inclina {}°", num(pc.z_b, 0), signed(pc.tilt_b, 1)),
            x: len / 1000.0,
            y: pc.z_b,
            color: theme::CHANNELS[0],
        });
        // Il punto critico, se non è attaccato a un'antenna (lì l'etichetta si
        // sovrapporrebbe).
        let near_end = pc.worst_x < 0.08 * len || pc.worst_x > 0.92 * len;
        if !near_end {
            p.dots.push(Dot {
                label: format!(
                    "punto critico: {} m liberi, r₁ {} m",
                    num(pc.worst_clearance, 1),
                    num(pc.worst_r1, 1)
                ),
                x: pc.worst_x / 1000.0,
                y: pc.z_a + (pc.z_b - pc.z_a) * pc.worst_x / len - pc.worst_clearance,
                color: if pc.ratio >= 0.6 {
                    Color::from_rgb(0.29, 0.87, 0.5)
                } else if pc.ratio >= 0.0 {
                    warn
                } else {
                    Color::from_rgb(0.97, 0.45, 0.45)
                },
            });
        }
        p
    }

    fn center_channel(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let max_loss = d.eirp + d.g_rx - d.sensitivity - d.fade_margin;
        let lo = (s.distance / 30.0).max(0.5).log10();
        let hi = (s.distance * 10.0).min(2e6).log10();
        let mut p = Plot::new((lo.floor(), hi.ceil()), (0.0, 1.0));
        p.x_fmt = |v| distance(10f64.powf(v));
        p.y_fmt = |v| format!("{} dB", num(v, 0));
        p.x_step = Some(1.0);
        p.x_label = "distanza (scala logaritmica)".into();
        p.y_label = "attenuazione del percorso".into();
        p.header = format!(
            "Attenuazione a {} · modello scelto: {}",
            freq(s.f),
            d.model.label()
        );
        let chosen = d.model;
        let mut models: Vec<(Model, &str, Color)> = vec![
            (
                Model::FreeSpace,
                "spazio libero",
                Color::from_rgb(0.56, 0.78, 1.0),
            ),
            (
                Model::TwoRay { ht: s.ht, hr: s.hr },
                "due raggi",
                Color::from_rgb(0.29, 0.87, 0.5),
            ),
            (
                Model::LogDistance { n: 3.5 },
                "n = 3,5",
                Color::from_rgb(0.75, 0.52, 0.99),
            ),
        ];
        if s.f >= 150e6 && s.f <= 2e9 {
            models.push((
                Model::Hata {
                    hb: s.ht.max(s.hr).max(10.0),
                    hm: s.ht.min(s.hr).clamp(1.0, 10.0),
                    suburban: false,
                },
                "Hata urbano",
                Color::from_rgb(0.97, 0.45, 0.45),
            ));
        }
        if !models.iter().any(|(mm, _, _)| *mm == chosen) {
            models.push((chosen, "", theme::CHANNELS[0]));
        }
        let (x0, x1) = p.x_range;
        let (mut ylo, mut yhi) = (f64::MAX, f64::MIN);
        for (model, label, color) in &models {
            let strong = *model == chosen;
            let pts: Vec<(f64, f64)> = (0..=160)
                .map(|i| {
                    let x = x0 + (x1 - x0) * i as f64 / 160.0;
                    (x, model.loss_db(s.f, 10f64.powf(x)))
                })
                .collect();
            for (_, y) in &pts {
                ylo = ylo.min(*y);
                yhi = yhi.max(*y);
            }
            p.curves.push(Curve {
                label: if strong {
                    format!("{} (scelto)", model.label())
                } else {
                    label.to_string()
                },
                color: if strong { theme::CHANNELS[0] } else { *color },
                points: pts,
                strong,
            });
        }
        ylo = ylo.min(max_loss);
        yhi = yhi.max(max_loss);
        let step = crate::dsp::chart::nice_step(yhi - ylo, 8.0);
        p.y_range = (
            (ylo / step).floor() * step,
            (yhi / step).ceil() * step + step,
        );
        p.bands.push(Band {
            x: (x0, x1),
            y: (max_loss, f64::MAX),
            color: Color::from_rgba(0.97, 0.3, 0.3, 0.08),
        });
        p.rules.push(Rule {
            vertical: false,
            at: max_loss,
            label: format!(
                "attenuazione ammessa {} dB (con evanescenza)",
                num(max_loss, 1)
            ),
            color: Color::from_rgb(0.97, 0.45, 0.45),
        });
        p.rules.push(Rule {
            vertical: true,
            at: s.distance.log10(),
            label: format!("distanza {}", distance(s.distance)),
            color: theme::SCREEN_TEXT,
        });
        p.rules.push(Rule {
            vertical: true,
            at: d.max_range.log10(),
            label: format!("portata {}", distance(d.max_range)),
            color: Color::from_rgb(0.29, 0.87, 0.5),
        });
        p.dots.push(Dot {
            label: format!("{} dB", num(d.path_loss, 1)),
            x: s.distance.log10(),
            y: d.path_loss,
            color: theme::CHANNELS[0],
        });

        let fs = Model::FreeSpace.loss_db(s.f, s.distance);
        let mut cards = Row::new().spacing(12);
        cards = cards.push(card(
            column![
                title("Spazio libero".into()),
                kv("Friis a questa distanza", format!("{} dB", num(fs, 1))),
                kv(
                    "A 1 m",
                    format!("{} dB", num(Model::FreeSpace.loss_db(s.f, 1.0), 1))
                ),
                kv(
                    "Oltre lo spazio libero",
                    format!("{} dB", signed(d.path_loss - fs, 1))
                ),
            ]
            .spacing(6),
        ));
        if s.env.outdoor() {
            let dc = propagation::crossover(s.f, s.ht, s.hr);
            let r1 = propagation::fresnel_radius(s.f, s.distance / 2.0, s.distance / 2.0);
            cards = cards.push(card(
                column![
                    title("Terreno".into()),
                    kv("Distanza d'incrocio d_c", distance(dc)),
                    kv("Fresnel r₁ a metà", format!("{} m", num(r1, 1))),
                    kv(
                        "Curvatura terrestre",
                        format!("{} m", num(propagation::earth_bulge(s.distance), 2))
                    ),
                ]
                .spacing(6),
            ));
        }
        cards = cards.push(card(
            column![
                title("Evanescenza".into()),
                kv("Ombra lenta σ", format!("{} dB", num(s.env.shadow_db(), 0))),
                kv("Echi", s.env.fading().label().into()),
                kv("Margine", format!("{} dB", num(d.fade_margin, 1))),
                kv(
                    "Solo Rayleigh, stessa disponibilità",
                    format!(
                        "{} dB",
                        num(propagation::rayleigh_margin(s.availability), 1)
                    )
                ),
            ]
            .spacing(6),
        ));
        if self.terrain() && s.env.outdoor() {
            let pc = &d.path;
            cards = cards.push(card(
                column![
                    title("Percorso".into()),
                    kv("Distanza vera", distance(pc.slant)),
                    kv("Dislivello", format!("{} m", signed(pc.z_b - pc.z_a, 0))),
                    kv("Inclinazione A", format!("{}°", signed(pc.tilt_a, 1))),
                    kv("Inclinazione B", format!("{}°", signed(pc.tilt_b, 1))),
                    kv(
                        "Diffrazione",
                        if s.profile.is_some() {
                            format!("{} dB", num(pc.diffraction_db, 1))
                        } else {
                            "—".into()
                        }
                    ),
                ]
                .spacing(6),
            ));
        }
        let chart = if self.chan_view == ChanView::Profile && self.terrain() && s.env.outdoor() {
            crate::export::chart(
                self.profile_plot(d),
                "profilo-percorso",
                Length::Fill,
                Length::Fill,
            )
        } else {
            crate::export::chart(p, "attenuazione-percorso", Length::Fill, Length::Fill)
        };
        column![
            container(chart).padding([0, 12]).height(Length::Fill),
            cards.padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0
            }),
        ]
        .spacing(12)
        .into()
    }

    fn center_modulation(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let md = s.mode();
        let link_e = d.ebn0 - d.fade_margin - d.impl_loss;
        let plot = match md.modulation {
            Modulation::Analog(chosen, w) => {
                let mut p = Plot::new((0.0, 60.0), (0.0, 70.0));
                p.x_label = "γ = S / (N0·W), dB".into();
                p.y_label = "SNR in uscita, dB".into();
                p.x_fmt = |v| format!("{} dB", tick(v));
                p.y_fmt = |v| format!("{} dB", num(v, 0));
                p.header = format!(
                    "SNR in uscita dal demodulatore · messaggio di {} · {}",
                    freq(w),
                    chosen.label()
                );
                let list = [
                    (Analog::Am { m: 1.0 }, Color::from_rgb(0.97, 0.45, 0.45)),
                    (Analog::Ssb, Color::from_rgb(0.56, 0.78, 1.0)),
                    (Analog::Fm { beta: 1.0 }, Color::from_rgb(0.75, 0.52, 0.99)),
                    (Analog::Fm { beta: 2.0 }, Color::from_rgb(0.29, 0.87, 0.5)),
                    (Analog::Fm { beta: 5.0 }, Color::from_rgb(0.98, 0.75, 0.2)),
                ];
                let curve = |a: Analog| -> Vec<(f64, f64)> {
                    (0..=240)
                        .map(|i| {
                            let g = i as f64 * 0.25;
                            (
                                g,
                                modulation::lin_to_db(a.output_snr(modulation::db_to_lin(g))),
                            )
                        })
                        .collect()
                };
                for (a, c) in list {
                    if a != chosen {
                        p.curves.push(Curve {
                            label: if matches!(a, Analog::Ssb) {
                                "SSB = DSB".into()
                            } else {
                                a.label()
                            },
                            color: c,
                            points: curve(a),
                            strong: false,
                        });
                    }
                }
                p.curves.push(Curve {
                    label: format!("{} (scelta)", chosen.label()),
                    color: theme::CHANNELS[0],
                    points: curve(chosen),
                    strong: true,
                });
                if let Some(th) = chosen.threshold_gamma_db() {
                    p.rules.push(Rule {
                        vertical: true,
                        at: th,
                        label: format!("soglia FM {} dB", num(th, 1)),
                        color: Color::from_rgb(0.97, 0.45, 0.45),
                    });
                }
                p.rules.push(Rule {
                    vertical: false,
                    at: s.snr_out_db,
                    label: format!("voluto {} dB", num(s.snr_out_db, 0)),
                    color: theme::SCREEN_TEXT,
                });
                p.dots.push(Dot {
                    label: format!("il collegamento (γ = {} dB)", num(link_e, 1)),
                    x: link_e,
                    y: modulation::lin_to_db(chosen.output_snr(modulation::db_to_lin(link_e))),
                    color: Color::from_rgb(0.29, 0.87, 0.5),
                });
                p
            }
            Modulation::Digital(chosen) if self.view == ModView::Ber => {
                let mut p = Plot::new((-2.0, 30.0), (-8.0, 0.0));
                p.x_label = "Eb/N0, dB".into();
                p.y_label = "probabilità d'errore sul bit (BER)".into();
                p.x_fmt = |v| format!("{} dB", tick(v));
                p.y_fmt = |v| wireless::sci(10f64.powf(v));
                p.y_step = Some(1.0);
                p.header = "BER in funzione di Eb/N0 su un canale con rumore bianco".into();
                p.legend = true;
                let palette = [
                    Color::from_rgb(0.97, 0.45, 0.45),
                    Color::from_rgb(0.98, 0.6, 0.3),
                    Color::from_rgb(0.98, 0.75, 0.2),
                    Color::from_rgb(0.56, 0.78, 1.0),
                    Color::from_rgb(0.4, 0.85, 0.85),
                    Color::from_rgb(0.29, 0.87, 0.5),
                    Color::from_rgb(0.6, 0.9, 0.4),
                    Color::from_rgb(0.75, 0.52, 0.99),
                    Color::from_rgb(0.9, 0.55, 0.85),
                    Color::from_rgb(0.7, 0.7, 0.75),
                ];
                let curve = |dm: Digital| -> Vec<(f64, f64)> {
                    (0..=320)
                        .map(|i| {
                            let e = -2.0 + i as f64 * 0.1;
                            (e, dm.ber(modulation::db_to_lin(e)).max(1e-12).log10())
                        })
                        .collect()
                };
                for (k, dm) in Digital::CURVES.iter().enumerate() {
                    if *dm != chosen {
                        p.curves.push(Curve {
                            label: dm.label(),
                            color: palette[k % palette.len()],
                            points: curve(*dm),
                            strong: false,
                        });
                    }
                }
                p.curves.push(Curve {
                    label: format!("{} (scelta)", chosen.label()),
                    color: theme::CHANNELS[0],
                    points: curve(chosen),
                    strong: true,
                });
                p.rules.push(Rule {
                    vertical: true,
                    at: -1.59,
                    label: "limite di Shannon −1,6 dB".into(),
                    color: Color::from_rgb(0.97, 0.45, 0.45),
                });
                p.rules.push(Rule {
                    vertical: false,
                    at: s.ber.log10(),
                    label: format!("voluta {}", wireless::sci(s.ber)),
                    color: theme::SCREEN_TEXT,
                });
                p.dots.push(Dot {
                    label: if md.coding_gain_db > 0.0 {
                        format!("richiesto, con codifica: {} dB", num(d.ebn0_req, 1))
                    } else {
                        format!("richiesto: {} dB", num(d.ebn0_req, 1))
                    },
                    x: d.ebn0_req,
                    y: s.ber.log10(),
                    color: theme::CHANNELS[1],
                });
                let link_ber = chosen
                    .ber(modulation::db_to_lin(link_e + md.coding_gain_db))
                    .max(1e-12)
                    .log10();
                p.dots.push(Dot {
                    label: format!("il collegamento: {} dB", num(link_e, 1)),
                    x: link_e.clamp(-2.0, 30.0),
                    y: link_ber.max(-8.0),
                    color: if d.link_margin >= 0.0 {
                        Color::from_rgb(0.29, 0.87, 0.5)
                    } else {
                        Color::from_rgb(0.97, 0.45, 0.45)
                    },
                });
                p
            }
            Modulation::Digital(chosen) => {
                let mut p = Plot::new((-2.0, 30.0), (0.0, 10.0));
                p.x_label = "Eb/N0, dB".into();
                p.y_label = "efficienza spettrale, bit/s/Hz".into();
                p.x_fmt = |v| format!("{} dB", tick(v));
                p.y_fmt = tick;
                p.header = format!(
                    "Piano di Shannon · i punti sono le modulazioni a BER {} · a sinistra della curva non si può",
                    wireless::sci(s.ber)
                );
                let bound: Vec<(f64, f64)> = (1..=400)
                    .map(|i| {
                        let eta = i as f64 * 0.025;
                        (modulation::shannon_ebn0_db(eta), eta)
                    })
                    .collect();
                p.curves.push(Curve {
                    label: "limite di Shannon".into(),
                    color: Color::from_rgb(0.97, 0.45, 0.45),
                    points: bound,
                    strong: true,
                });
                let mut list: Vec<Digital> = vec![
                    Digital::Fsk,
                    Digital::Bpsk,
                    Digital::Qpsk,
                    Digital::Psk(8),
                    Digital::Qam(16),
                    Digital::Qam(64),
                    Digital::Qam(256),
                    Digital::Orthogonal(16),
                    Digital::Orthogonal(128),
                ];
                if !list.contains(&chosen) {
                    list.push(chosen);
                }
                for dm in list {
                    let strong = dm == chosen;
                    p.dots.push(Dot {
                        label: if strong {
                            format!("{} (scelta)", dm.label())
                        } else {
                            dm.label()
                        },
                        x: dm.ebn0_for(s.ber),
                        y: dm.efficiency(),
                        color: if strong {
                            theme::CHANNELS[0]
                        } else {
                            Color::from_rgb(0.56, 0.78, 1.0)
                        },
                    });
                }
                p.rules.push(Rule {
                    vertical: true,
                    at: -1.59,
                    label: "−1,6 dB".into(),
                    color: Color::from_rgb(0.97, 0.45, 0.45),
                });
                p
            }
        };
        let shannon = card(
            column![
                title("Capacità del canale".into()),
                kv("Banda", freq(d.bandwidth)),
                kv(
                    "SNR al limite dell'evanescenza",
                    format!("{} dB", num(d.snr - d.fade_margin - d.impl_loss, 1))
                ),
                kv("C = B·log₂(1 + SNR)", rate(d.capacity)),
                kv(
                    "Bit rate del modo",
                    if md.modulation.is_analog() {
                        "—".into()
                    } else {
                        rate(md.rate)
                    }
                ),
            ]
            .spacing(6),
        );
        let need = card(
            column![
                title("Quanto segnale serve".into()),
                kv(
                    if md.modulation.is_analog() {
                        "γ richiesto"
                    } else {
                        "Eb/N0 richiesto"
                    },
                    format!("{} dB", num(d.ebn0_req, 1))
                ),
                kv(
                    "SNR richiesto nella banda",
                    format!("{} dB", num(d.snr_req, 1))
                ),
                kv(
                    "Perdita di realizzazione della radio",
                    format!("{} dB", signed(d.impl_loss, 1))
                ),
                kv("Sensibilità della radio", dbm(d.sens_radio)),
            ]
            .spacing(6),
        );
        let mut extra = row![need, shannon].spacing(12);
        if let Some(t) = d.time_on_air {
            extra = extra.push(card(
                column![
                    title("Tempo in aria".into()),
                    kv(
                        &format!("Pacchetto di {} byte", s.payload),
                        format!("{} ms", num(t * 1000.0, 0))
                    ),
                    kv(
                        "Ciclo di lavoro",
                        format!(
                            "{} %",
                            num(s.standard().duty_cycle.unwrap_or(1.0) * 100.0, 0)
                        )
                    ),
                    kv(
                        "Messaggi all'ora",
                        num(
                            (3600.0 * s.standard().duty_cycle.unwrap_or(1.0) / t).floor(),
                            0
                        )
                    ),
                ]
                .spacing(6),
            ));
        }
        let chart: Element<'_, Message> = match (self.view, md.modulation) {
            (ModView::Constellation, Modulation::Digital(dm)) => {
                let r = code_rate(s, &md);
                let eb = if self.cloud_at_limit {
                    d.ebn0_req
                } else {
                    link_e
                };
                let es = eb + modulation::lin_to_db(dm.bits() * r);
                let header = format!(
                    "Costellazione {}{} · {}",
                    dm.label(),
                    if matches!(dm, Digital::Ofdm(_)) {
                        " (ogni sottoportante)"
                    } else {
                        ""
                    },
                    if self.cloud_at_limit {
                        "con il segnale minimo che dà la BER voluta"
                    } else {
                        "il collegamento nel caso peggiore (dopo l'evanescenza)"
                    }
                );
                match Constellation::new(dm, es, header) {
                    Some(c) => crate::export::chart(c, "costellazione", Length::Fill, Length::Fill),
                    None => container(
                        text(format!(
                            "{}: {} segnali ortogonali, uno per dimensione. Non si disegnano su \
                             un piano: il ricevitore confronta l'energia di {} correlatori e \
                             sceglie il più forte.",
                            dm.label(),
                            num(2f64.powf(dm.bits()), 0),
                            num(2f64.powf(dm.bits()), 0)
                        ))
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary),
                    )
                    .center(Length::Fill)
                    .into(),
                }
            }
            _ => crate::export::chart(plot, "modulazione", Length::Fill, Length::Fill),
        };
        column![
            container(chart).padding([0, 12]).height(Length::Fill),
            extra.padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0
            }),
        ]
        .spacing(12)
        .into()
    }

    fn diagram(&self, d: &Design) -> BlockDiagram {
        let c = &d.chain;
        let s = &self.specs;
        let mut tx = Vec::new();
        let r = part(c.tx_radio);
        let mut p = d.p_radio;
        tx.push(Block {
            symbol: Symbol::Radio,
            role: "Radio".into(),
            part: short_name(r),
            detail: format!(
                "uscita {} dBm\n{}–{} V",
                signed(d.p_radio, 1),
                num(r.vdd.0, 1),
                num(r.vdd.1, 1)
            ),
            level: Some(p),
            color: C_RADIO,
        });
        if let Some(f) = c.tx_fem.map(part) {
            p += f.pa_gain_db;
            tx.push(Block {
                symbol: Symbol::Amplifier,
                role: "PA".into(),
                part: short_name(f),
                detail: format!(
                    "G {} dB\nPsat {} dBm",
                    num(f.pa_gain_db, 0),
                    signed(f.psat_dbm, 0)
                ),
                level: Some(p),
                color: C_AMP,
            });
        }
        if let Some(f) = c.tx_filter.map(part) {
            p -= f.il_db;
            tx.push(Block {
                symbol: Symbol::Filter,
                role: "Filtro".into(),
                part: short_name(f),
                detail: format!("IL {} dB", num(f.il_db, 1)),
                level: Some(p),
                color: C_FILTER,
            });
        }
        let a = part(c.tx_ant);
        tx.push(Block {
            symbol: Symbol::Antenna,
            role: "Antenna".into(),
            part: short_name(a),
            detail: antenna_detail(a),
            level: Some(d.eirp),
            color: C_ANT,
        });

        let mut rx = Vec::new();
        let b = part(c.rx_ant);
        let mut q = d.p_rx - wireless::cable_b(s, c) - d.mismatch_rx;
        rx.push(Block {
            symbol: Symbol::Antenna,
            role: "Antenna".into(),
            part: short_name(b),
            detail: antenna_detail(b),
            level: Some(q),
            color: C_ANT,
        });
        if let Some(f) = c.rx_filter.map(part) {
            q -= f.il_db;
            rx.push(Block {
                symbol: Symbol::Filter,
                role: "Filtro".into(),
                part: short_name(f),
                detail: format!("IL {} dB", num(f.il_db, 1)),
                level: Some(q),
                color: C_FILTER,
            });
        }
        if let Some(l) = c.rx_lna.map(part) {
            q += l.gain_db;
            rx.push(Block {
                symbol: Symbol::Amplifier,
                role: if l.kind == Kind::Fem {
                    "FEM (LNA)"
                } else {
                    "LNA"
                }
                .into(),
                part: short_name(l),
                detail: format!("G {} dB\nNF {} dB", num(l.gain_db, 1), num(l.nf_db, 2)),
                level: Some(q),
                color: C_AMP,
            });
        }
        let rr = part(c.rx_radio);
        rx.push(Block {
            symbol: Symbol::Radio,
            role: "Radio".into(),
            part: short_name(rr),
            detail: format!(
                "S {} dBm\nNF ≈ {} dB",
                signed(d.sens_radio, 1),
                num(rr.nf_db, 0)
            ),
            level: None,
            color: C_RADIO,
        });
        BlockDiagram {
            tx,
            rx,
            channel: vec![
                format!("−{} dB", num(d.path_loss, 1)),
                distance(s.distance),
                d.model.label().to_string(),
                format!("evanescenza {} dB", num(d.fade_margin, 1)),
            ],
            title_tx: format!("Nodo A · trasmette a {}", freq(s.f)),
            title_rx: format!(
                "Nodo B · riceve · sensibilità del ricevitore completo {}",
                dbm(d.sensitivity)
            ),
        }
    }

    fn center_parts(&self, d: &Design) -> Element<'_, Message> {
        let c = &d.chain;
        let mut grid = Column::new().spacing(12);
        let mut row_items: Vec<Element<'_, Message>> = Vec::new();
        for slot in Slot::ALL {
            if let Some(i) = slot.get(c) {
                // La stessa radio ai due capi si mostra una volta.
                if slot == Slot::RxRadio && c.rx_radio == c.tx_radio {
                    continue;
                }
                row_items.push(part_card(slot, part(i), &self.specs));
            }
        }
        let mut it = row_items.into_iter();
        loop {
            let a = it.next();
            let b = it.next();
            match (a, b) {
                (Some(a), Some(b)) => grid = grid.push(row![a, b].spacing(12)),
                (Some(a), None) => grid = grid.push(row![a, space::horizontal()].spacing(12)),
                _ => break,
            }
        }
        column![
            container(crate::export::chart(
                self.diagram(d),
                "schema-a-blocchi",
                Length::Fill,
                380
            ))
            .padding([0, 12]),
            thin(scrollable(container(grid).padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0
            }))),
        ]
        .spacing(12)
        .into()
    }

    fn levels(&self, d: &Design) -> Levels {
        let mut steps: Vec<Step> = d
            .levels_tx
            .iter()
            .map(|l| Step {
                label: l.label.clone(),
                signal: l.signal,
                noise: None,
                rx_start: false,
            })
            .collect();
        for (i, l) in d.levels_rx.iter().enumerate() {
            steps.push(Step {
                label: l.label.clone(),
                signal: l.signal,
                noise: l.noise,
                rx_start: i == 0,
            });
        }
        Levels {
            steps,
            sensitivity: d.sensitivity,
            fade: d.fade_margin,
            path_loss: d.path_loss,
            rx_gain: d.g_rx,
            header: "Livelli lungo la catena, in dBm".into(),
        }
    }

    fn center_budget(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let line = |k: &str, v: f64, note: String| -> Element<'static, Message> {
            row![
                text(k.to_string())
                    .size(theme::TEXT_SM)
                    .width(Length::FillPortion(5)),
                text(format!("{} dB", signed(v, 1)))
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(2)),
                text(note)
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted)
                    .width(Length::FillPortion(5)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };
        let total = |k: &str, v: String| -> Element<'static, Message> {
            row![
                text(k.to_string())
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_SEMIBOLD)
                    .width(Length::FillPortion(5)),
                text(v)
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(Length::FillPortion(7)),
            ]
            .spacing(8)
            .into()
        };
        let c = &d.chain;
        let tx_filter = c.tx_filter.map(|i| part(i).il_db).unwrap_or(0.0);
        let mut col = column![title("Bilancio di collegamento".into())].spacing(6);
        col = col.push(total(
            "Potenza in uscita (radio o PA)",
            dbm(d.p_tx_port + tx_filter + wireless::cable_a(s, c) + d.mismatch_tx),
        ));
        if tx_filter > 0.0 {
            col = col.push(line("Filtro in trasmissione", -tx_filter, String::new()));
        }
        col = col.push(line(
            "Cavi e connettori di A",
            -wireless::cable_a(s, c),
            if part(c.tx_radio).integrated() {
                "antenna integrata".into()
            } else {
                String::new()
            },
        ));
        col = col.push(line(
            "Disadattamento antenna A",
            -d.mismatch_tx,
            format!("ROS {}:1", num(part(c.tx_ant).vswr, 1)),
        ));
        col = col.push(line("Guadagno antenna A", d.g_tx, String::new()));
        col = col.push(total("EIRP", dbm(d.eirp)));
        col = col.push(line(
            "Percorso",
            -d.path_loss,
            if (d.path.slant - s.distance).abs() > 1.0 {
                format!("{} su {}", d.model.label(), distance(d.path.slant))
            } else {
                d.model.label().into()
            },
        ));
        col = col.push(line("Guadagno antenna B", d.g_rx, String::new()));
        col = col.push(total("Ai morsetti dell'antenna B (mediana)", dbm(d.p_rx)));
        col = col.push(total(
            "Sensibilità del ricevitore completo",
            format!(
                "{}  =  kTB {} + NF {} + SNR {} + perdita {}",
                dbm(d.sensitivity),
                num(electron_rf::cascade::thermal_noise_dbm(d.bandwidth), 1),
                num(d.cascade.nf_db, 1),
                num(d.snr_req, 1),
                num(d.impl_loss, 1)
            ),
        ));
        col = col.push(total(
            "Margine sulla mediana",
            format!("{} dB", signed(d.margin, 1)),
        ));
        col = col.push(line(
            "Margine di evanescenza",
            -d.fade_margin,
            format!("{} %", num(s.availability * 100.0, 1)),
        ));
        col = col.push(total(
            "Margine del collegamento",
            format!("{} dB", signed(d.link_margin, 1)),
        ));
        column![
            container(crate::export::chart(
                self.levels(d),
                "diagramma-livelli",
                Length::Fill,
                Length::Fill
            ))
            .padding([0, 12])
            .height(Length::FillPortion(3)),
            container(thin(scrollable(card(col))))
                .padding(iced::Padding {
                    top: 0.0,
                    right: 12.0,
                    bottom: 12.0,
                    left: 12.0
                })
                .height(Length::FillPortion(2)),
        ]
        .spacing(12)
        .into()
    }

    fn center_system(&self, d: &Design) -> Element<'_, Message> {
        let c = &d.chain;
        let head = |s: &str, w: u16| -> Element<'static, Message> {
            text(s.to_string())
                .size(theme::TEXT_XS)
                .font(theme::SANS_SEMIBOLD)
                .style(theme::text_secondary)
                .width(Length::FillPortion(w))
                .into()
        };
        let cell = |s: String, w: u16, mono: bool| -> Element<'static, Message> {
            text(s)
                .size(theme::TEXT_SM)
                .font(if mono { theme::MONO } else { theme::SANS })
                .width(Length::FillPortion(w))
                .into()
        };
        let mut bom = column![
            title("Elenco delle parti".into()),
            row![
                head("Nodo", 1),
                head("Funzione", 3),
                head("Parte", 5),
                head("Alimentazione", 2),
                head("Corrente", 2),
            ]
            .spacing(8),
        ]
        .spacing(6);
        for slot in Slot::ALL {
            let Some(i) = slot.get(c) else { continue };
            let p = part(i);
            let node = match slot {
                Slot::TxRadio | Slot::TxFem | Slot::TxFilter | Slot::TxAnt => "A",
                _ => "B",
            };
            let supply = if matches!(p.kind, Kind::Antenna | Kind::Filter) {
                "—".to_string()
            } else {
                format!("{}–{} V", num(p.vdd.0, 1), num(p.vdd.1, 1))
            };
            let current = match slot {
                Slot::TxRadio | Slot::TxFem => format!("{} mA tx", num(p.i_tx_ma, 0)),
                Slot::RxRadio | Slot::RxLna => format!("{} mA rx", num(p.i_rx_ma, 1)),
                _ => "—".into(),
            };
            let name = if p.generic {
                format!("{} (tipica)", p.pn)
            } else {
                format!("{} {}", p.maker, p.pn)
            };
            bom = bom.push(
                row![
                    cell(node.into(), 1, false),
                    cell(slot_role(slot, p).into(), 3, false),
                    cell(name, 5, false),
                    cell(supply, 2, true),
                    cell(current, 2, true),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        bom = bom.push(
            text(
                "Valori tipici: prima dell'acquisto controlla il datasheet aggiornato e il \
                 progetto di riferimento del costruttore (rete d'adattamento, piano di massa).",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        column![
            container(crate::export::chart(
                self.diagram(d),
                "sistema-wireless",
                Length::Fill,
                380
            ))
            .padding([0, 12]),
            thin(scrollable(container(card(bom)).padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0
            }))),
        ]
        .spacing(12)
        .into()
    }

    // ================================================================================
    // Risultati
    // ================================================================================

    pub fn view_results(&self) -> Element<'_, Message> {
        let Some(d) = &self.design else {
            return column![wizard::verdict(
                Status::Fail,
                "Nessuna catena possibile".into(),
                "Il catalogo non ha radio per queste specifiche.".into()
            )]
            .padding(14)
            .into();
        };
        let worst = Status::worst(d.checks.iter().map(|c| c.status));
        let (line, sub) = if d.link_margin >= 0.0 {
            (
                format!(
                    "Il collegamento chiude: {} dB di margine",
                    signed(d.link_margin, 1)
                ),
                format!(
                    "portata {} · {}",
                    distance(d.max_range),
                    match d.checks.iter().filter(|c| c.status != Status::Ok).count() {
                        0 => "tutte le verifiche superate".to_string(),
                        1 => "una verifica da guardare".to_string(),
                        n => format!("{n} verifiche da guardare"),
                    }
                ),
            )
        } else {
            (
                format!(
                    "Il collegamento non chiude: mancano {} dB",
                    num(-d.link_margin, 1)
                ),
                format!(
                    "portata {} su {}",
                    distance(d.max_range),
                    distance(self.specs.distance)
                ),
            )
        };
        let mut col = Column::new().spacing(theme::SPACE_MD);
        col = col.push(wizard::verdict(
            worst.max(if d.link_margin >= 0.0 {
                Status::Ok
            } else {
                Status::Fail
            }),
            line,
            sub,
        ));
        col = col.push(self.key_numbers(d));
        let checks: Vec<&electron_guide::Check> =
            d.checks.iter().filter(|c| c.step == self.step).collect();
        col = col.push(wizard::checks_card("Verifiche di questo passo", &checks));
        col = col.push(wizard::explain("Perché", self.explanation(d)));
        thin(scrollable(col.padding(iced::Padding {
            top: 8.0,
            right: 16.0,
            bottom: 16.0,
            left: 14.0,
        })))
        .into()
    }

    fn key_numbers(&self, d: &Design) -> Element<'_, Message> {
        let s = &self.specs;
        let mut col = column![title("Numeri chiave".into())].spacing(6);
        match self.step {
            0 => {
                col = col
                    .push(kv("Frequenza", freq(s.f)))
                    .push(kv(
                        "Lunghezza d'onda",
                        format!("{} cm", num(electron_rf::antenna::C0 / s.f * 100.0, 1)),
                    ))
                    .push(kv("Distanza", distance(s.distance)))
                    .push(kv("Limite EIRP", dbm(s.standard().eirp_max_dbm)));
            }
            1 => {
                col = col
                    .push(kv("Attenuazione", format!("{} dB", num(d.path_loss, 1))))
                    .push(kv(
                        "Margine di evanescenza",
                        format!("{} dB", num(d.fade_margin, 1)),
                    ))
                    .push(kv("Portata", distance(d.max_range)));
            }
            2 => {
                col = col
                    .push(kv(
                        if s.mode().modulation.is_analog() {
                            "γ richiesto"
                        } else {
                            "Eb/N0 richiesto"
                        },
                        format!("{} dB", num(d.ebn0_req, 1)),
                    ))
                    .push(kv(
                        "Al limite dell'evanescenza",
                        format!("{} dB", num(d.ebn0 - d.fade_margin - d.impl_loss, 1)),
                    ))
                    .push(kv("Capacità di Shannon", rate(d.capacity)));
            }
            3 => {
                col = col
                    .push(kv(
                        "Cifra di rumore della catena",
                        format!("{} dB", num(d.cascade.nf_db, 2)),
                    ))
                    .push(kv(
                        "Guadagno della catena",
                        format!("{} dB", signed(d.cascade.gain_db, 1)),
                    ))
                    .push(kv("Sensibilità", dbm(d.sensitivity)));
                if let Some(ip3) = d.cascade.iip3_dbm {
                    col = col.push(kv("IIP3 della catena", format!("{} dBm", signed(ip3, 1))));
                }
                // Il peso di ogni blocco sul rumore.
                for (st, share) in d.stages.iter().zip(&d.cascade.share) {
                    col = col.push(kv(
                        &format!("Rumore da {}", super::drawings::short(&st.name, 22)),
                        format!("{} %", num(*share, 0)),
                    ));
                }
            }
            4 => {
                col = col
                    .push(kv("EIRP", dbm(d.eirp)))
                    .push(kv("Ricevuto (mediana)", dbm(d.p_rx)))
                    .push(kv("Rumore in ingresso", dbm(d.noise_floor)))
                    .push(kv("SNR mediano", format!("{} dB", num(d.snr, 1))))
                    .push(kv("Sensibilità", dbm(d.sensitivity)));
                match &d.reverse {
                    Some(r) => {
                        col = col
                            .push(kv("Ritorno B → A: EIRP", dbm(r.eirp)))
                            .push(kv("Ritorno: ricevuto in A", dbm(r.p_rx)))
                            .push(kv(
                                "Ritorno: margine",
                                format!("{} dB", signed(r.link_margin, 1)),
                            ));
                    }
                    None => col = col.push(kv("Ritorno B → A", "solo andata".into())),
                }
            }
            _ => {
                col = col
                    .push(kv(
                        "Corrente in trasmissione (A)",
                        format!("{} mA", num(d.i_tx_ma, 0)),
                    ))
                    .push(kv(
                        "Corrente in ricezione (B)",
                        format!("{} mA", num(d.i_rx_ma, 1)),
                    ))
                    .push(kv(
                        "Potenza in trasmissione",
                        format!("{} mW", num(d.i_tx_ma * s.vdd, 0)),
                    ))
                    .push(kv("Media nodo A", watts(d.energy.p_a)))
                    .push(kv("Media nodo B", watts(d.energy.p_b)))
                    .push(kv(
                        "Energia al giorno (A)",
                        format!("{} Wh", num(d.energy.wh_day_a, 1)),
                    ));
                if let Some(h) = d.energy.autonomy_h {
                    col = col.push(kv("Autonomia di A", hours(h)));
                }
            }
        }
        card(col)
    }

    /// La spiegazione del passo, con i numeri del progetto.
    fn explanation(&self, d: &Design) -> Vec<String> {
        let s = &self.specs;
        let st = s.standard();
        let md = s.mode();
        match self.step {
            0 => vec![
                format!(
                    "Hai scelto {} a {}: la lunghezza d'onda è {} cm, quindi un'antenna a \
                     mezz'onda è lunga circa {} cm.",
                    st.name,
                    freq(s.f),
                    num(electron_rf::antenna::C0 / s.f * 100.0, 1),
                    num(electron_rf::antenna::C0 / s.f * 50.0, 1)
                ),
                "Frequenza, distanza e bit rate si contendono la portata: a parità di antenne \
                 raddoppiare la frequenza costa 6 dB, raddoppiare il bit rate 3 dB di \
                 sensibilità."
                    .into(),
                format!(
                    "La norma permette al massimo {} EIRP: è la potenza del trasmettitore più il \
                     guadagno dell'antenna, non la potenza del chip.",
                    dbm(st.eirp_max_dbm)
                ),
            ],
            1 => {
                let fs = Model::FreeSpace.loss_db(s.f, s.distance);
                vec![
                    format!(
                        "Nello spazio libero a {} il segnale perde {} dB; il modello {} ne \
                         conta {} ({} dB in più per terreno, ostacoli e pareti).",
                        distance(s.distance),
                        num(fs, 1),
                        d.model.label(),
                        num(d.path_loss, 1),
                        signed(d.path_loss - fs, 1)
                    ),
                    format!(
                        "Il modello dà la mediana. Per avere il segnale nel {} % dei casi \
                         serve un margine di {} dB contro ombre ed echi.",
                        num(s.availability * 100.0, 1),
                        num(d.fade_margin, 1)
                    ),
                    "Nello spazio libero l'attenuazione cresce di 20 dB per decade di distanza, \
                     con due raggi di 40, nelle città con esponenti tra 2,7 e 3,5."
                        .into(),
                ]
            }
            2 => {
                let mut v = vec![match md.modulation {
                    Modulation::Digital(dm) => format!(
                        "La {} ha bisogno di Eb/N0 = {} dB per una BER di {}: è l'energia di un \
                         bit rispetto al rumore. Con {} in {} di banda l'SNR richiesto è {} dB.",
                        dm.label(),
                        num(d.ebn0_req, 1),
                        wireless::sci(s.ber),
                        rate(md.rate),
                        freq(md.bandwidth),
                        num(d.snr_req, 1)
                    ),
                    Modulation::Analog(a, _) => format!(
                        "Con la {} servono γ = {} dB per {} dB di SNR in uscita. La FM scambia \
                         banda con qualità, ma sotto la soglia crolla.",
                        a.label(),
                        num(d.ebn0_req, 1),
                        num(s.snr_out_db, 0)
                    ),
                }];
                v.push(format!(
                    "Il datasheet di {} dice {}: rispetto alla teoria la radio perde {} dB \
                     (filtri, sincronizzazione, demodulatore reale).",
                    part(d.chain.rx_radio).pn,
                    dbm(d.sens_radio),
                    signed(d.impl_loss, 1)
                ));
                v.push(format!(
                    "Shannon: con questa banda e l'SNR del caso peggiore nessun sistema può \
                     superare {}.",
                    rate(d.capacity)
                ));
                v
            }
            3 => {
                let mut v = vec![
                    "La procedura prova tutte le catene del catalogo e tiene la più semplice \
                     (meno parti, antenne più piccole) che chiude con almeno 3 dB."
                        .to_string(),
                ];
                let first = d.cascade.share.first().copied().unwrap_or(0.0);
                v.push(format!(
                    "Formula di Friis: il primo blocco pesa più di tutti ({} % del rumore). \
                     Ogni dB di cavo o filtro davanti all'LNA si somma alla cifra di rumore.",
                    num(first, 0)
                ));
                if d.chain.rx_lna.is_some() {
                    v.push(format!(
                        "Con l'LNA la cifra di rumore scende a {} dB: la sensibilità migliora \
                         ma il ricevitore regge meno i segnali forti.",
                        num(d.cascade.nf_db, 1)
                    ));
                }
                if d.eirp_unlimited.is_some() {
                    v.push(
                        "In trasmissione l'EIRP è già al limite: più guadagno d'antenna in A \
                         vuol dire abbassare la potenza. In ricezione invece il guadagno è \
                         gratis."
                            .into(),
                    );
                }
                v
            }
            4 => vec![
                format!(
                    "{} EIRP − {} dB di percorso + {} dBi dell'antenna B = {} ai morsetti.",
                    dbm(d.eirp),
                    num(d.path_loss, 1),
                    signed(d.g_rx, 1),
                    dbm(d.p_rx)
                ),
                format!(
                    "Il ricevitore completo sente fino a {}: il margine sulla mediana è {} dB, \
                     tolti i {} dB di evanescenza ne restano {}.",
                    dbm(d.sensitivity),
                    signed(d.margin, 1),
                    num(d.fade_margin, 1),
                    signed(d.link_margin, 1)
                ),
                "Ogni 6 dB di margine in più raddoppiano la portata nello spazio libero; con \
                 esponente 3,5 la allungano solo del 48 %."
                    .into(),
            ],
            _ => vec![
                "Lo schema mostra la catena completa con i livelli sulle frecce: è il punto di \
                 partenza per lo schema elettrico e il circuito stampato."
                    .into(),
                "Tra un blocco e l'altro va tutto a 50 Ω: le reti d'adattamento si progettano \
                 nell'area RF con la carta di Smith."
                    .into(),
                format!(
                    "In trasmissione il nodo A assorbe circa {} mA: spesso è il picco di \
                     corrente, non la media, a decidere batteria e regolatore.",
                    num(d.i_tx_ma, 0)
                ),
            ],
        }
    }
}

/// Il rapporto di codice del modo: quello scelto nel modo personalizzato, quello della
/// MCS per il Wi-Fi, altrimenti 1.
fn code_rate(s: &Specs, md: &standards::Mode) -> f64 {
    if s.standard().id == "custom" && md.coding_gain_db > 0.0 {
        return s.code_rate;
    }
    match standards::wifi_parts(md.id) {
        Some((_, mcs)) => [
            0.5,
            0.5,
            0.75,
            0.5,
            0.75,
            2.0 / 3.0,
            0.75,
            5.0 / 6.0,
            0.75,
            5.0 / 6.0,
        ][mcs.min(9) as usize],
        None => 1.0,
    }
}

/// Una potenza in W o mW.
fn watts(w: f64) -> String {
    if w >= 1.0 {
        format!("{} W", num(w, 1))
    } else {
        format!("{} mW", num(w * 1000.0, if w < 0.01 { 2 } else { 0 }))
    }
}

/// Una durata in ore o giorni.
fn hours(h: f64) -> String {
    if h >= 72.0 {
        format!("{} giorni", num(h / 24.0, 1))
    } else {
        format!("{} h", num(h, 1))
    }
}

fn short_name(p: &Part) -> String {
    if p.generic {
        p.pn.to_string()
    } else {
        format!("{} {}", p.maker, p.pn)
    }
}

fn antenna_detail(a: &Part) -> String {
    if a.directional {
        format!(
            "{} dBi · {}°",
            signed(a.gain_dbi, 1),
            num(a.beamwidth_deg, 0)
        )
    } else {
        format!("{} dBi · omni", signed(a.gain_dbi, 1))
    }
}

fn slot_role(slot: Slot, p: &Part) -> &'static str {
    match slot {
        Slot::TxRadio => "Radio (trasmette)",
        Slot::RxRadio => "Radio (riceve)",
        Slot::TxFem => "Front-end (PA)",
        Slot::RxLna if p.kind == Kind::Fem => "Front-end (LNA)",
        Slot::RxLna => "LNA",
        Slot::TxFilter | Slot::RxFilter => "Filtro",
        Slot::TxAnt | Slot::RxAnt => "Antenna",
    }
}

/// La scheda di una parte con i dati che contano per il suo ruolo.
fn part_card<'a>(slot: Slot, p: &Part, s: &Specs) -> Element<'a, Message> {
    let mut col = column![
        row![
            text(slot_role(slot, p))
                .size(theme::TEXT_XS)
                .style(theme::text_accent),
            space::horizontal(),
            text(if p.generic {
                "categoria tipica"
            } else {
                "parte reale"
            })
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        ],
        text(short_name(p))
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD),
        text(p.summary)
            .size(theme::TEXT_XS)
            .style(theme::text_secondary),
    ]
    .spacing(4);
    col = col.push(kv("Banda", format!("{} – {}", freq(p.f_lo), freq(p.f_hi))));
    match p.kind {
        Kind::Radio => {
            if p.can_tx() {
                col = col.push(kv("Potenza massima", dbm(p.tx_max_dbm)));
            }
            if let Some(sens) = p.sensitivity(s.mode().id) {
                col = col.push(kv(&format!("Sensibilità {}", s.mode().name), dbm(sens)));
            }
            if p.balanced {
                col = col.push(kv("Uscita RF", "differenziale (balun)".into()));
            }
        }
        Kind::Fem => {
            col = col
                .push(kv(
                    "PA: guadagno / Psat",
                    format!(
                        "{} dB / {} dBm",
                        num(p.pa_gain_db, 0),
                        signed(p.psat_dbm, 0)
                    ),
                ))
                .push(kv(
                    "LNA: guadagno / NF",
                    format!("{} dB / {} dB", num(p.gain_db, 0), num(p.nf_db, 1)),
                ));
        }
        Kind::Lna => {
            col = col
                .push(kv("Guadagno", format!("{} dB", num(p.gain_db, 1))))
                .push(kv("Cifra di rumore", format!("{} dB", num(p.nf_db, 2))));
            if let Some(ip3) = p.iip3_dbm {
                col = col.push(kv("IIP3", format!("{} dBm", signed(ip3, 1))));
            }
        }
        Kind::Filter => {
            col = col.push(kv(
                "Perdita d'inserzione",
                format!("{} dB", num(p.il_db, 1)),
            ));
        }
        Kind::Antenna => {
            col = col
                .push(kv("Guadagno", format!("{} dBi", signed(p.gain_dbi, 1))))
                .push(kv(
                    "Diagramma",
                    if p.directional {
                        format!("direttiva, {}°", num(p.beamwidth_deg, 0))
                    } else {
                        "omnidirezionale".into()
                    },
                ))
                .push(kv("ROS", format!("{}:1", num(p.vswr, 1))));
        }
    }
    if !matches!(p.kind, Kind::Antenna | Kind::Filter) {
        let ok = p.supply_ok(s.vdd);
        col = col.push(kv(
            "Alimentazione",
            format!(
                "{}–{} V {}",
                num(p.vdd.0, 1),
                num(p.vdd.1, 1),
                if ok { "✓" } else { "✗" }
            ),
        ));
    }
    col = col.push(text(p.source).size(theme::TEXT_XS).style(theme::text_muted));
    let _ = parts::is_didactic;
    container(card(col)).width(Length::Fill).into()
}

/// Etichetta di una tacca: intera se lo è, altrimenti con un decimale, mai "−0".
fn tick(v: f64) -> String {
    let v = if v.abs() < 1e-9 { 0.0 } else { v };
    if (v - v.round()).abs() < 1e-6 {
        num(v, 0)
    } else {
        num(v, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_passi_si_scorrono() {
        let mut s = WirelessState::default();
        assert!(s.design.is_some());
        let _ = s.update(Msg::Step(4));
        assert_eq!(s.step(), 4);
        let _ = s.update(Msg::Step(99));
        assert_eq!(s.step(), STEPS.len() - 1);
    }

    #[test]
    fn ogni_esempio_si_carica() {
        let mut s = WirelessState::default();
        for i in 0..scenarios().len() {
            let _ = s.update(Msg::Scenario(ScenarioC(i)));
            assert!(s.design.is_some(), "esempio {i}");
        }
    }

    #[test]
    fn fissare_una_parte_la_tiene() {
        let mut s = WirelessState::default();
        let lna = parts::find("SKY65405-21").unwrap();
        let _ = s.update(Msg::Pick(
            Slot::RxLna,
            PickC(Pick::Part(lna), String::new()),
        ));
        assert_eq!(s.design.as_ref().unwrap().chain.rx_lna, Some(lna));
        // Cambiando banda la scelta non vale più e torna automatica.
        let _ = s.update(Msg::Standard(StdC(4)));
        assert_ne!(s.design.as_ref().unwrap().chain.rx_lna, Some(lna));
    }

    #[test]
    fn i_campi_accettano_i_prefissi() {
        let mut s = WirelessState::default();
        let _ = s.update(Msg::Num(Field::Distance, "1.5k".into()));
        assert_eq!(s.specs.distance, 1500.0);
        let _ = s.update(Msg::Num(Field::Distance, "abc".into()));
        assert_eq!(s.specs.distance, 1500.0);
    }

    #[test]
    fn la_mappa_imposta_la_distanza() {
        let mut s = WirelessState::default();
        // Marzola (cima) e Pergine: la distanza arriva al secondo clic,
        // anche se le quote non si scaricano.
        let _ = s.update(Msg::Map(MapMsg::Click(46.0408, 11.1689)));
        let _ = s.update(Msg::Map(MapMsg::Click(46.0617, 11.2328)));
        let d = s.specs.distance;
        assert!((5000.0..5600.0).contains(&d), "distanza {d}");
        assert_eq!(s.buf[&Field::Distance], Field::Distance.show(d));
        assert!(s.design.is_some());
    }
}
