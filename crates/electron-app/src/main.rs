//! ElectrON: simulatore di circuiti per imparare e progettare.

mod editor;
mod examples;
mod flow;
mod history;
mod parts;
mod scope;
mod symbols;
mod templates;

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::keyboard::{self, key::Named, Key};
use iced::widget::{
    button, canvas, column, container, markdown, pick_list, row, scrollable, space, text,
    text_input, Column,
};
use iced::{event, Alignment, Color, Element, Length, Subscription, Task, Theme};

use electron_core::units::{format_si, parse_si};
use electron_core::{
    catalog, file, ComponentId, ComponentKind, Netlist, NodeId, Point as GridPoint, Rotation,
    Schematic, Waveform,
};
use electron_sim::{OperatingPoint, Transient, TransientParams};

use parts::PartKind;

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(Theme::TokyoNight)
        .subscription(App::subscription)
        .window_size((1360.0, 860.0))
        .antialiasing(true)
        .run()
}

/// Lo strumento attivo nell'editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Wire,
    Probe,
    Place(PartKind),
}

/// Il contenuto del pannello di destra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Properties,
    Theory,
}

/// Le forme d'onda selezionabili per un generatore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveKind {
    Dc,
    Sine,
    Square,
}

impl WaveKind {
    const ALL: [WaveKind; 3] = [WaveKind::Dc, WaveKind::Sine, WaveKind::Square];

    fn of(w: &Waveform) -> WaveKind {
        match w {
            Waveform::Dc(_) => WaveKind::Dc,
            Waveform::Sine { .. } => WaveKind::Sine,
            Waveform::Square { .. } => WaveKind::Square,
        }
    }

    /// Nuova forma d'onda che conserva, dove ha senso, il valore attuale.
    fn convert(self, w: &Waveform) -> Waveform {
        let level = match *w {
            Waveform::Dc(v) => v,
            Waveform::Sine { amplitude, .. } => amplitude,
            Waveform::Square { high, .. } => high,
        };
        match self {
            WaveKind::Dc => Waveform::Dc(level),
            WaveKind::Sine => Waveform::Sine {
                offset: 0.0,
                amplitude: level,
                frequency: 50.0,
                phase_deg: 0.0,
            },
            WaveKind::Square => Waveform::Square {
                low: 0.0,
                high: level,
                frequency: 1e3,
                duty: 0.5,
            },
        }
    }
}

impl std::fmt::Display for WaveKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            WaveKind::Dc => "Continua (DC)",
            WaveKind::Sine => "Sinusoidale",
            WaveKind::Square => "Onda quadra",
        })
    }
}

/// Un componente del catalogo, per il menu a tendina.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartChoice {
    index: usize,
    code: &'static str,
}

impl std::fmt::Display for PartChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectTool(Tool),
    Pressed {
        snapped: GridPoint,
        exact: (f32, f32),
    },
    Dragged(GridPoint),
    Released,
    Cancel,
    Rotate,
    Delete,
    FieldChanged(usize, String),
    PartChosen(PartChoice),
    WaveChosen(WaveKind),
    TStop(String),
    TStep(String),
    RunTransient,
    New,
    Open,
    Opened(Option<(PathBuf, String)>),
    Save,
    SavedTo(Option<PathBuf>),
    LoadExample(usize),
    InsertTemplate(usize),
    Undo,
    Redo,
    ToggleCurrents,
    Tick(std::time::Instant),
    ShowPanel(Panel),
    ShowSheet(&'static str),
    Link(markdown::Uri),
}

pub struct App {
    schematic: Schematic,
    tool: Tool,
    place_rotation: Rotation,
    selected: Option<ComponentId>,
    selected_wire: Option<usize>,
    wire_start: Option<GridPoint>,
    /// Componente trascinato e distanza tra il punto afferrato e il suo centro.
    dragging: Option<(ComponentId, GridPoint)>,
    moved: bool,
    dc: Option<Result<(Netlist, OperatingPoint), String>>,
    transient: Option<Result<(Netlist, Transient), String>>,
    probes: Vec<GridPoint>,
    t_stop: String,
    t_step: String,
    field_inputs: Vec<String>,
    panel: Panel,
    sheet_id: &'static str,
    sheet_items: Vec<markdown::Item>,
    file: Option<PathBuf>,
    status: Option<String>,
    history: history::History,
    /// Fili collegati al componente che si sta trascinando.
    drag_wires: Option<DragWires>,
    /// Corrente in ogni tratto di filo, nel punto di lavoro.
    flows: Vec<flow::Flow>,
    show_currents: bool,
    /// Tempo dell'animazione delle correnti, in secondi.
    anim_time: f32,
}

/// I fili com'erano all'inizio di un trascinamento e, per quelli collegati al componente,
/// a quale suo terminale è attaccato ciascun estremo.
struct DragWires {
    original: Vec<electron_core::Wire>,
    attached: Vec<(usize, Option<usize>, Option<usize>)>,
}

impl DragWires {
    fn new(wires: &[electron_core::Wire], pins: &[GridPoint]) -> Self {
        let pin_of = |p: GridPoint| pins.iter().position(|&q| q == p);
        DragWires {
            original: wires.to_vec(),
            attached: wires
                .iter()
                .enumerate()
                .filter_map(|(i, w)| {
                    let (a, b) = (pin_of(w.a), pin_of(w.b));
                    (a.is_some() || b.is_some()).then_some((i, a, b))
                })
                .collect(),
        }
    }

    /// I fili con gli estremi attaccati ai terminali spostati in `pins`. Un filo che non
    /// sarebbe più orizzontale o verticale diventa una "L".
    fn rerouted(&self, pins: &[GridPoint]) -> Vec<electron_core::Wire> {
        let mut out = Vec::new();
        for (i, w) in self.original.iter().enumerate() {
            let Some(&(_, a, b)) = self.attached.iter().find(|(k, ..)| *k == i) else {
                out.push(*w);
                continue;
            };
            let (fixed_a, fixed_b) = (a.is_none(), b.is_none());
            let na = a.map_or(w.a, |k| pins[k]);
            let nb = b.map_or(w.b, |k| pins[k]);
            let segments = if na.x == nb.x || na.y == nb.y {
                vec![(na, nb)]
            } else if fixed_a || !fixed_b {
                editor::orthogonal(na, nb)
            } else {
                // L'estremo fermo è `b`: la "L" parte da lì.
                editor::orthogonal(nb, na)
            };
            out.extend(
                segments
                    .into_iter()
                    .filter(|(p, q)| p != q)
                    .map(|(p, q)| electron_core::Wire::new(p, q)),
            );
        }
        out
    }
}

impl App {
    fn new() -> Self {
        let mut app = App {
            schematic: Schematic::new(),
            tool: Tool::Select,
            place_rotation: Rotation::R0,
            selected: None,
            selected_wire: None,
            wire_start: None,
            dragging: None,
            moved: false,
            dc: None,
            transient: None,
            probes: Vec::new(),
            t_stop: "10m".into(),
            t_step: "10u".into(),
            field_inputs: Vec::new(),
            panel: Panel::Properties,
            sheet_id: "resistore",
            sheet_items: Vec::new(),
            file: None,
            status: None,
            history: history::History::new(&Schematic::new()),
            drag_wires: None,
            flows: Vec::new(),
            show_currents: true,
            anim_time: 0.0,
        };
        // ELECTRON_ESEMPIO=n apre l'esempio n all'avvio (utile per prove e schermate).
        let example = std::env::var("ELECTRON_ESEMPIO")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&i| i < examples::EXAMPLES.len())
            .unwrap_or(1);
        app.load_example(example);
        // ELECTRON_MODELLO=n parte invece da uno schema vuoto con il modello di progetto n.
        if let Some(t) = std::env::var("ELECTRON_MODELLO")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&i| i < templates::TEMPLATES.len())
        {
            app.schematic = electron_core::Schematic::new();
            app.insert_template(t);
        }
        // L'esempio aperto all'avvio è il punto di partenza: non si annulla.
        app.history = history::History::new(&app.schematic);
        app
    }

    fn title(&self) -> String {
        match &self.file {
            Some(p) => format!(
                "ElectrON · {}",
                p.file_name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_default()
            ),
            None => "ElectrON".into(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let animate = self.show_currents && self.flows.iter().any(|f| f.current.abs() > 1e-9);
        let tick = if animate {
            iced::time::every(std::time::Duration::from_millis(33)).map(Message::Tick)
        } else {
            Subscription::none()
        };
        let keys = event::listen_with(|event, status, _window| {
            if status == event::Status::Captured {
                return None;
            }
            let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event
            else {
                return None;
            };
            match key.as_ref() {
                Key::Character("z" | "Z") if modifiers.command() && modifiers.shift() => {
                    Some(Message::Redo)
                }
                Key::Character("z") if modifiers.command() => Some(Message::Undo),
                Key::Character("y") if modifiers.command() => Some(Message::Redo),
                Key::Character("s") if modifiers.command() => Some(Message::Save),
                Key::Character("o") if modifiers.command() => Some(Message::Open),
                Key::Character("r") => Some(Message::Rotate),
                Key::Character("w") => Some(Message::SelectTool(Tool::Wire)),
                Key::Character("p") => Some(Message::SelectTool(Tool::Probe)),
                Key::Character("v") => Some(Message::SelectTool(Tool::Select)),
                Key::Named(Named::Delete | Named::Backspace) => Some(Message::Delete),
                Key::Named(Named::Escape) => Some(Message::Cancel),
                _ => None,
            }
        });
        Subscription::batch([keys, tick])
    }

    // ---- Interrogazioni usate dall'editor ----

    pub fn dc_ok(&self) -> Option<(&Netlist, &OperatingPoint)> {
        match &self.dc {
            Some(Ok((n, op))) => Some((n, op)),
            _ => None,
        }
    }

    fn node_in(netlist: &Netlist, schematic: &Schematic, p: GridPoint) -> Option<NodeId> {
        if let Some(&n) = netlist.point_nodes.get(&p) {
            return Some(n);
        }
        schematic
            .wires
            .iter()
            .find(|w| w.contains(p))
            .and_then(|w| netlist.point_nodes.get(&w.a).copied())
    }

    pub fn node_voltage_at(&self, p: GridPoint) -> Option<f64> {
        let (n, op) = self.dc_ok()?;
        Self::node_in(n, &self.schematic, p).map(|node| op.voltage(node))
    }

    /// Quanti collegamenti arrivano in ogni punto (terminali, estremi e tratti dei fili).
    pub fn connection_counts(&self) -> BTreeMap<GridPoint, usize> {
        let mut counts: BTreeMap<GridPoint, usize> = BTreeMap::new();
        for c in &self.schematic.components {
            for p in c.pins() {
                *counts.entry(p).or_default() += 1;
            }
        }
        for w in &self.schematic.wires {
            *counts.entry(w.a).or_default() += 1;
            *counts.entry(w.b).or_default() += 1;
        }
        let points: Vec<GridPoint> = counts.keys().copied().collect();
        for w in &self.schematic.wires {
            for &p in &points {
                if p != w.a && p != w.b && w.contains(p) {
                    *counts.entry(p).or_default() += 2;
                }
            }
        }
        counts
    }

    /// Tensione, corrente e potenza di un componente, come le misurerebbe un multimetro.
    pub fn component_reading(&self, id: ComponentId) -> Option<String> {
        let (n, op) = self.dc_ok()?;
        let (idx, e) = n
            .elements
            .iter()
            .enumerate()
            .find(|(_, e)| e.component == id)?;
        let v = |pin: usize| op.voltage(e.nodes[pin]);
        let i = &op.terminal_currents[idx];
        let fv = |x: f64| format_si(x, "V");
        let fa = |x: f64| format_si(x, "A");
        let fw = |x: f64| format_si(x, "W");
        let text = match &e.kind {
            ComponentKind::Bjt { model } => {
                let s = match model.polarity {
                    electron_core::BjtPolarity::Npn => 1.0,
                    electron_core::BjtPolarity::Pnp => -1.0,
                };
                let (vbe, vce) = (v(1) - v(2), v(0) - v(2));
                let (ic, ib) = (i[0], i[1]);
                // Zona di funzionamento, ragionando come in un NPN. Nel Darlington le
                // giunzioni base-emettitore sono due in serie.
                let (von, vsat) = if model.darlington.is_some() {
                    (1.0, 1.0)
                } else {
                    (0.5, 0.25)
                };
                let zone = if s * vbe < von {
                    "interdizione"
                } else if s * vce < vsat {
                    "saturazione"
                } else {
                    "zona attiva"
                };
                let beta = if ib.abs() > 1e-15 {
                    format!("{:.0}", ic / ib)
                } else {
                    "–".into()
                };
                format!(
                    "{} · {zone}\nVbe = {}\nVce = {}\nIc = {}\nIb = {}\nIc/Ib = {beta}\nP = {}",
                    e.name,
                    fv(vbe),
                    fv(vce),
                    fa(ic),
                    fa(ib),
                    fw(vce * ic + vbe * ib)
                )
            }
            ComponentKind::Mosfet { model } => {
                let s = match model.channel {
                    electron_core::MosChannel::N => 1.0,
                    electron_core::MosChannel::P => -1.0,
                };
                let (vgs, vds) = (v(1) - v(2), v(0) - v(2));
                let vov = s * vgs - model.threshold;
                let zone = if vov <= 0.0 {
                    "interdizione"
                } else if s * vds < vov {
                    "zona lineare (ohmica)"
                } else {
                    "saturazione"
                };
                format!(
                    "{} · {zone}\nVgs = {}\nVds = {}\nId = {}\nP = {}",
                    e.name,
                    fv(vgs),
                    fv(vds),
                    fa(i[0]),
                    fw(vds * i[0])
                )
            }
            ComponentKind::OpAmp { .. } => format!(
                "{}\nV+ − V− = {}\nVout = {}\nIout = {}",
                e.name,
                fv(v(0) - v(1)),
                fv(v(2)),
                // Corrente erogata dall'uscita verso il circuito.
                fa(-i[2])
            ),
            ComponentKind::Regulator { model } => {
                let (vin, vout, iout) = (v(0), v(2), -i[2]);
                let state = if vin - vout < model.dropout + 0.05 {
                    "in dropout: l'ingresso è troppo basso"
                } else {
                    "regola"
                };
                format!(
                    "{} · {state}\nVin = {}\nVout = {}\nIout = {}\nP dissipata = {}",
                    e.name,
                    fv(vin),
                    fv(vout),
                    fa(iout),
                    fw((vin - vout) * iout + (vin - v(1)) * model.quiescent_current)
                )
            }
            ComponentKind::LogicOutput { model, .. } => {
                let (volt, iout) = (v(0) - v(1), -i[0]);
                let warning = if model.max_current > 0.0 && iout.abs() > model.max_current {
                    format!(
                        "\n⚠ oltre i {} per cui il datasheet garantisce i livelli",
                        fa(model.max_current)
                    )
                } else {
                    String::new()
                };
                format!(
                    "{}\nVpin = {}\nI erogata = {}{warning}",
                    e.name,
                    fv(volt),
                    fa(iout)
                )
            }
            ComponentKind::GateDriver { .. } => format!(
                "{}\nVin = {}\nVout = {}\nIout = {}",
                e.name,
                fv(v(0) - v(2)),
                fv(v(1) - v(2)),
                fa(-i[1])
            ),
            _ => {
                let volt = v(0) - v(1);
                let p = volt * i[0];
                let power = if p < 0.0 {
                    format!("P = {} erogata", fw(-p))
                } else {
                    format!("P = {}", fw(p))
                };
                format!("{}\nV = {}\nI = {}\n{}", e.name, fv(volt), fa(i[0]), power)
            }
        };
        Some(text)
    }

    // ---- Aggiornamento ----

    /// Da chiamare dopo ogni modifica dello schema: la registra per annulla/ripeti e
    /// ricalcola il punto di lavoro.
    fn changed(&mut self) {
        self.changed_merging(None);
    }

    /// Come [`App::changed`], ma le modifiche consecutive con la stessa chiave diventano un
    /// solo passo da annullare.
    fn changed_merging(&mut self, key: Option<history::MergeKey>) {
        self.history.commit(&self.schematic, key);
        self.recompute();
    }

    /// Torna allo schema `s` (annulla o ripeti) senza registrare una modifica.
    fn restore(&mut self, s: Schematic) {
        self.schematic = s;
        if self
            .selected
            .is_some_and(|id| self.schematic.component(id).is_none())
        {
            self.selected = None;
        }
        self.selected_wire = None;
        self.dragging = None;
        self.drag_wires = None;
        self.wire_start = None;
        self.recompute();
    }

    /// Ricalcola il punto di lavoro e le correnti nei fili.
    fn recompute(&mut self) {
        self.transient = None;
        self.dc = match Netlist::from_schematic(&self.schematic) {
            Ok(n) => Some(
                electron_sim::operating_point(&n)
                    .map(|op| (n, op))
                    .map_err(|e| e.to_string()),
            ),
            Err(electron_core::NetlistError::Empty) => None,
            Err(e) => Some(Err(e.to_string())),
        };
        self.flows = match &self.dc {
            Some(Ok((n, op))) => flow::wire_flows(&self.schematic, n, &op.terminal_currents),
            _ => Vec::new(),
        };
        self.refresh_fields();
    }

    fn refresh_fields(&mut self) {
        self.field_inputs = self
            .selected
            .and_then(|id| self.schematic.component(id))
            .map(|c| {
                parts::fields(&c.kind)
                    .iter()
                    .map(|f| format_si(f.value, f.unit).replace(' ', ""))
                    .collect()
            })
            .unwrap_or_default();
    }

    fn select(&mut self, id: Option<ComponentId>) {
        self.selected = id;
        self.selected_wire = None;
        if let Some(c) = id.and_then(|id| self.schematic.component(id)) {
            self.set_sheet(parts::sheet_for(&c.kind));
        }
        self.refresh_fields();
    }

    fn set_sheet(&mut self, id: &'static str) {
        if let Some(s) = electron_learn::sheet(id) {
            self.sheet_id = id;
            self.sheet_items = markdown::parse(s.body).collect();
        }
    }

    fn load_example(&mut self, i: usize) {
        let ex = &examples::EXAMPLES[i];
        self.schematic = (ex.build)();
        self.t_stop = ex.t_stop.into();
        self.t_step = ex.t_step.into();
        self.probes = ex
            .probes
            .iter()
            .map(|&(x, y)| GridPoint::new(x, y))
            .collect();
        self.file = None;
        self.tool = Tool::Select;
        self.wire_start = None;
        self.select(None);
        self.changed();
        self.run_transient();
        self.status = Some(format!("Esempio aperto: {}", ex.title));
    }

    /// Inserisce un modello di progetto a destra di quello che c'è già nello schema e ne
    /// apre la scheda.
    fn insert_template(&mut self, i: usize) {
        let t = &templates::TEMPLATES[i];
        let block = (t.build)();
        let points = |s: &electron_core::Schematic| -> Vec<GridPoint> {
            s.components
                .iter()
                .flat_map(|c| c.pins().into_iter().chain([c.position]))
                .chain(s.wires.iter().flat_map(|w| [w.a, w.b]))
                .collect()
        };
        let here = points(&self.schematic);
        let theirs = points(&block);
        let min_x = theirs.iter().map(|p| p.x).min().unwrap_or(0);
        let min_y = theirs.iter().map(|p| p.y).min().unwrap_or(0);
        // Se lo schema è vuoto il modello va in alto a sinistra; altrimenti 6 quadretti a
        // destra di quello che c'è, allineato in alto.
        let offset = match (
            here.iter().map(|p| p.x).max(),
            here.iter().map(|p| p.y).min(),
        ) {
            (Some(max_x), Some(top)) => GridPoint::new(max_x + 6 - min_x, top - min_y),
            _ => GridPoint::new(3 - min_x, 3 - min_y),
        };
        for c in &block.components {
            self.schematic
                .add(c.kind.clone(), c.position + offset, c.rotation);
        }
        for w in &block.wires {
            self.schematic.add_wire(w.a + offset, w.b + offset);
        }
        self.t_stop = t.t_stop.into();
        self.t_step = t.t_step.into();
        self.probes = t
            .probes
            .iter()
            .map(|&(x, y)| GridPoint::new(x, y) + offset)
            .collect();
        self.tool = Tool::Select;
        self.wire_start = None;
        self.select(None);
        self.changed();
        self.run_transient();
        self.set_sheet(t.sheet);
        self.panel = Panel::Theory;
        self.status = Some(format!("Modello inserito: {}", t.title));
    }

    fn run_transient(&mut self) {
        let (Some(t_stop), Some(t_step)) = (parse_si(&self.t_stop), parse_si(&self.t_step)) else {
            self.transient = Some(Err(
                "Scrivi durata e passo come numeri, ad esempio 10m e 10u.".into(),
            ));
            return;
        };
        self.transient = Some(
            Netlist::from_schematic(&self.schematic)
                .map_err(|e| e.to_string())
                .and_then(|n| {
                    electron_sim::transient(&n, &TransientParams { t_stop, t_step })
                        .map(|t| (n, t))
                        .map_err(|e| e.to_string())
                }),
        );
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectTool(tool) => {
                self.tool = tool;
                self.wire_start = None;
                if matches!(tool, Tool::Place(_)) {
                    self.place_rotation = Rotation::R0;
                }
            }
            Message::Pressed { snapped, exact } => match self.tool {
                Tool::Select => {
                    let hit = editor::component_at(&self.schematic.components, exact.0, exact.1)
                        .map(|c| (c.id, c.position));
                    match hit {
                        Some((id, pos)) => {
                            self.select(Some(id));
                            let pins = self
                                .schematic
                                .component(id)
                                .map(|c| c.pins())
                                .unwrap_or_default();
                            self.drag_wires = Some(DragWires::new(&self.schematic.wires, &pins));
                            self.dragging =
                                Some((id, GridPoint::new(snapped.x - pos.x, snapped.y - pos.y)));
                            self.moved = false;
                        }
                        None => {
                            self.select(None);
                            self.selected_wire =
                                editor::wire_at(&self.schematic.wires, exact.0, exact.1);
                        }
                    }
                }
                Tool::Place(kind) => {
                    let id = self
                        .schematic
                        .add(kind.create(), snapped, self.place_rotation);
                    self.select(Some(id));
                    self.changed();
                }
                Tool::Wire => match self.wire_start {
                    None => self.wire_start = Some(snapped),
                    Some(start) if start == snapped => self.wire_start = None,
                    Some(start) => {
                        for (a, b) in editor::orthogonal(start, snapped) {
                            self.schematic.add_wire(a, b);
                        }
                        // Se il filo termina su un terminale o su un altro filo, si chiude lì.
                        let joins = self
                            .connection_counts()
                            .get(&snapped)
                            .is_some_and(|&n| n >= 2);
                        self.wire_start = if joins { None } else { Some(snapped) };
                        self.changed();
                    }
                },
                Tool::Probe => {
                    if let Some(i) = self.probes.iter().position(|&p| p == snapped) {
                        self.probes.remove(i);
                    } else if self.connection_counts().contains_key(&snapped)
                        || self.schematic.wires.iter().any(|w| w.contains(snapped))
                    {
                        if self.probes.len() == 2 {
                            self.probes.remove(0);
                        }
                        self.probes.push(snapped);
                    }
                }
            },
            Message::Dragged(p) => {
                if let Some((id, grab)) = self.dragging {
                    if let Some(c) = self.schematic.component_mut(id) {
                        let new = GridPoint::new(p.x - grab.x, p.y - grab.y);
                        if c.position != new {
                            c.position = new;
                            self.moved = true;
                            let pins = c.pins();
                            if let Some(d) = &self.drag_wires {
                                self.schematic.wires = d.rerouted(&pins);
                            }
                        }
                    }
                }
            }
            Message::Released => {
                self.drag_wires = None;
                if self.dragging.take().is_some() && self.moved {
                    self.changed();
                }
            }
            Message::Cancel => {
                if self.wire_start.is_some() {
                    self.wire_start = None;
                } else if self.tool != Tool::Select {
                    self.tool = Tool::Select;
                } else {
                    self.select(None);
                }
            }
            Message::Rotate => {
                if matches!(self.tool, Tool::Place(_)) {
                    self.place_rotation = self.place_rotation.next();
                } else if let Some(c) = self
                    .selected
                    .and_then(|id| self.schematic.component_mut(id))
                {
                    // I fili collegati seguono i terminali nella nuova posizione.
                    let before = c.pins();
                    c.rotation = c.rotation.next();
                    let after = c.pins();
                    let wires = DragWires::new(&self.schematic.wires, &before);
                    self.schematic.wires = wires.rerouted(&after);
                    self.changed();
                }
            }
            Message::Delete => {
                if let Some(id) = self.selected.take() {
                    self.schematic.remove(id);
                    self.changed();
                } else if let Some(i) = self.selected_wire.take() {
                    self.schematic.wires.remove(i);
                    self.changed();
                }
            }
            Message::FieldChanged(i, value) => {
                if let Some(slot) = self.field_inputs.get_mut(i) {
                    *slot = value.clone();
                }
                if let (Some(v), Some(c)) = (
                    parse_si(&value),
                    self.selected
                        .and_then(|id| self.schematic.component_mut(id)),
                ) {
                    parts::set_field(&mut c.kind, i, v);
                    let key = (c.id, i);
                    let inputs = std::mem::take(&mut self.field_inputs);
                    self.changed_merging(Some(key));
                    // Conserva il testo che si sta scrivendo.
                    self.field_inputs = inputs;
                }
            }
            Message::PartChosen(choice) => {
                if let Some(c) = self
                    .selected
                    .and_then(|id| self.schematic.component_mut(id))
                {
                    c.kind = parts::family(&c.kind)[choice.index].kind.clone();
                    self.changed();
                }
            }
            Message::WaveChosen(kind) => {
                if let Some(c) = self
                    .selected
                    .and_then(|id| self.schematic.component_mut(id))
                {
                    if let ComponentKind::VoltageSource { waveform }
                    | ComponentKind::CurrentSource { waveform } = &mut c.kind
                    {
                        *waveform = kind.convert(waveform);
                    }
                    self.changed();
                }
            }
            Message::TStop(s) => self.t_stop = s,
            Message::TStep(s) => self.t_step = s,
            Message::RunTransient => self.run_transient(),
            Message::New => {
                self.schematic = Schematic::new();
                self.probes.clear();
                self.file = None;
                self.select(None);
                self.changed();
                self.status = Some("Nuovo schema".into());
            }
            Message::Open => {
                return Task::perform(
                    async {
                        let handle = rfd::AsyncFileDialog::new()
                            .add_filter("Schema ElectrON", &["electron"])
                            .pick_file()
                            .await?;
                        let path = handle.path().to_path_buf();
                        let text = std::fs::read_to_string(&path).ok()?;
                        Some((path, text))
                    },
                    Message::Opened,
                );
            }
            Message::Opened(Some((path, text))) => match file::from_str(&text) {
                Ok(s) => {
                    self.schematic = s;
                    self.probes.clear();
                    self.status = Some(format!("Aperto {}", path.display()));
                    self.file = Some(path);
                    self.select(None);
                    self.changed();
                }
                Err(e) => self.status = Some(e.to_string()),
            },
            Message::Opened(None) => {}
            Message::Save => {
                if let Some(path) = self.file.clone() {
                    self.save_to(path);
                } else {
                    return Task::perform(
                        async {
                            rfd::AsyncFileDialog::new()
                                .add_filter("Schema ElectrON", &["electron"])
                                .set_file_name("schema.electron")
                                .save_file()
                                .await
                                .map(|h| h.path().to_path_buf())
                        },
                        Message::SavedTo,
                    );
                }
            }
            Message::SavedTo(Some(path)) => self.save_to(path),
            Message::SavedTo(None) => {}
            Message::LoadExample(i) => self.load_example(i),
            Message::InsertTemplate(i) => self.insert_template(i),
            Message::Undo => {
                if let Some(s) = self.history.undo() {
                    self.restore(s);
                    self.status = Some("Annullato".into());
                }
            }
            Message::Redo => {
                if let Some(s) = self.history.redo() {
                    self.restore(s);
                    self.status = Some("Ripetuto".into());
                }
            }
            Message::ToggleCurrents => self.show_currents = !self.show_currents,
            Message::Tick(_) => {
                // Circa 30 fotogrammi al secondo; il tempo esatto non conta.
                self.anim_time = (self.anim_time + 1.0 / 30.0) % 3600.0;
            }
            Message::ShowPanel(p) => self.panel = p,
            Message::ShowSheet(id) => {
                self.set_sheet(id);
                self.panel = Panel::Theory;
            }
            Message::Link(_) => {}
        }
        Task::none()
    }

    fn save_to(&mut self, path: PathBuf) {
        match file::save(&path, &self.schematic) {
            Ok(()) => {
                self.status = Some(format!("Salvato {}", path.display()));
                self.file = Some(path);
            }
            Err(e) => self.status = Some(e.to_string()),
        }
    }

    // ---- Interfaccia ----

    fn view(&self) -> Element<'_, Message> {
        let top = self.view_top_bar();
        let left = self.view_palette();
        let right = match self.panel {
            Panel::Properties => self.view_properties(),
            Panel::Theory => self.view_theory(),
        };
        let editor = canvas(editor::Editor { app: self })
            .width(Length::Fill)
            .height(Length::Fill);
        let center = column![
            self.view_banner(),
            container(editor).width(Length::Fill).height(Length::Fill),
            self.view_scope(),
        ];
        column![
            top,
            row![left, center.width(Length::Fill), right].height(Length::Fill)
        ]
        .into()
    }

    fn view_top_bar(&self) -> Element<'_, Message> {
        let tool = |label: &'static str, t: Tool| {
            let b = button(text(label).size(14))
                .padding([6, 12])
                .on_press(Message::SelectTool(t));
            if self.tool == t {
                b.style(button::primary)
            } else {
                b.style(button::secondary)
            }
        };
        let bar = row![
            text("ElectrON").size(20),
            space::horizontal().width(16),
            button(text("Nuovo").size(14))
                .style(button::text)
                .on_press(Message::New),
            button(text("Apri…").size(14))
                .style(button::text)
                .on_press(Message::Open),
            button(text("Salva").size(14))
                .style(button::text)
                .on_press(Message::Save),
            space::horizontal().width(12),
            button(text("↶ Annulla").size(14))
                .style(button::text)
                .on_press_maybe(self.history.can_undo().then_some(Message::Undo)),
            button(text("↷ Ripeti").size(14))
                .style(button::text)
                .on_press_maybe(self.history.can_redo().then_some(Message::Redo)),
            space::horizontal().width(24),
            tool("Seleziona (V)", Tool::Select),
            tool("Filo (W)", Tool::Wire),
            tool("Sonda (P)", Tool::Probe),
            space::horizontal().width(12),
            button(text("Correnti").size(14))
                .padding([6, 12])
                .style(if self.show_currents {
                    button::primary
                } else {
                    button::secondary
                })
                .on_press(Message::ToggleCurrents),
            space::horizontal(),
            text(self.status.clone().unwrap_or_default())
                .size(13)
                .style(text::secondary),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        container(bar)
            .padding([8, 14])
            .width(Length::Fill)
            .style(container::dark)
            .into()
    }

    fn view_palette(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(6).padding(12).width(210);
        for (group, items) in PartKind::groups() {
            col = col.push(text(group).size(12).style(text::secondary));
            for kind in items {
                let active = self.tool == Tool::Place(kind);
                let b = button(text(kind.label()).size(14))
                    .width(Length::Fill)
                    .padding([5, 10])
                    .on_press(Message::SelectTool(Tool::Place(kind)));
                col = col.push(if active {
                    b.style(button::primary)
                } else {
                    b.style(button::subtle)
                });
            }
            col = col.push(space::vertical().height(6));
        }
        col = col.push(text("Modelli di progetto").size(12).style(text::secondary));
        for (i, t) in templates::TEMPLATES.iter().enumerate() {
            col = col.push(
                button(text(t.title).size(13))
                    .width(Length::Fill)
                    .padding([5, 10])
                    .style(button::text)
                    .on_press(Message::InsertTemplate(i)),
            );
        }
        col = col.push(space::vertical().height(6));
        col = col.push(text("Esempi").size(12).style(text::secondary));
        for (i, ex) in examples::EXAMPLES.iter().enumerate() {
            col = col.push(
                button(text(ex.title).size(13))
                    .width(Length::Fill)
                    .padding([5, 10])
                    .style(button::text)
                    .on_press(Message::LoadExample(i)),
            );
        }
        col = col.push(space::vertical().height(10));
        col = col.push(
            text("R ruota · Canc elimina · Esc annulla\nTasto destro trascina la vista\nRotella per lo zoom")
                .size(11)
                .style(text::secondary),
        );
        container(scrollable(col))
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn view_banner(&self) -> Element<'_, Message> {
        let message = match &self.dc {
            Some(Err(e)) => Some(e.clone()),
            _ => None,
        };
        match message {
            Some(m) => container(text(m).size(13))
                .padding([6, 12])
                .width(Length::Fill)
                .style(container::danger)
                .into(),
            None => space().into(),
        }
    }

    fn view_properties(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(10).padding(14).width(300);
        let selected = self.selected.and_then(|id| self.schematic.component(id));
        match selected {
            None => {
                col = col.push(text("Proprietà").size(18));
                col = col.push(
                    text(
                        "Seleziona un componente per modificarne i valori. Passa con il mouse \
                         su un filo o su un componente per leggere tensioni e correnti.",
                    )
                    .size(13)
                    .style(text::secondary),
                );
                if let Some((_, op)) = self.dc_ok() {
                    col = col.push(
                        text(format!(
                            "Punto di lavoro calcolato in {} iterazioni.",
                            op.iterations
                        ))
                        .size(12)
                        .style(text::secondary),
                    );
                }
            }
            Some(c) => {
                col = col.push(text(format!("{} · {}", c.name, c.kind.display_name())).size(18));
                match &c.kind {
                    ComponentKind::Diode { .. }
                    | ComponentKind::Bjt { .. }
                    | ComponentKind::Mosfet { .. }
                    | ComponentKind::OpAmp { .. } => {
                        let family = parts::family(&c.kind);
                        let options: Vec<PartChoice> = family
                            .iter()
                            .enumerate()
                            .map(|(index, p)| PartChoice {
                                index,
                                code: p.code,
                            })
                            .collect();
                        let current = catalog::code_of(&c.kind)
                            .and_then(|code| options.iter().find(|o| o.code == code).cloned());
                        let description = match &current {
                            Some(o) => family[o.index].description,
                            None => {
                                "Parametri modificati a mano: non corrisponde più a un \
                                     componente del catalogo."
                            }
                        };
                        col = col.push(text("Componente").size(12).style(text::secondary));
                        col = col.push(
                            pick_list(options, current, Message::PartChosen).width(Length::Fill),
                        );
                        col = col.push(text(description).size(12).style(text::secondary));
                    }
                    ComponentKind::VoltageSource { waveform }
                    | ComponentKind::CurrentSource { waveform } => {
                        col = col.push(text("Forma d'onda").size(12).style(text::secondary));
                        col = col.push(
                            pick_list(
                                WaveKind::ALL,
                                Some(WaveKind::of(waveform)),
                                Message::WaveChosen,
                            )
                            .width(Length::Fill),
                        );
                    }
                    _ => {}
                }
                for (i, f) in parts::fields(&c.kind).iter().enumerate() {
                    let value = self.field_inputs.get(i).cloned().unwrap_or_default();
                    let valid = parse_si(&value).is_some();
                    col = col.push(
                        text(format!("{} ({})", f.label, f.unit))
                            .size(12)
                            .style(text::secondary),
                    );
                    col = col.push(
                        text_input("valore, es. 4k7", &value)
                            .on_input(move |s| Message::FieldChanged(i, s))
                            .padding(6)
                            .style(move |theme: &Theme, status| {
                                let mut s = text_input::default(theme, status);
                                if !valid {
                                    s.border.color = Color::from_rgb(0.9, 0.35, 0.35);
                                }
                                s
                            }),
                    );
                }
                if let Some(reading) = self.component_reading(c.id) {
                    col = col.push(space::vertical().height(6));
                    col = col.push(
                        text("Multimetro (punto di lavoro DC)")
                            .size(12)
                            .style(text::secondary),
                    );
                    col = col.push(
                        container(text(reading).size(14).font(iced::Font::MONOSPACE))
                            .padding(10)
                            .width(Length::Fill)
                            .style(container::bordered_box),
                    );
                }
                col = col.push(space::vertical().height(6));
                col = col.push(
                    row![
                        button(text("Ruota (R)").size(13))
                            .style(button::secondary)
                            .on_press(Message::Rotate),
                        button(text("Elimina").size(13))
                            .style(button::danger)
                            .on_press(Message::Delete),
                    ]
                    .spacing(8),
                );
                col = col.push(
                    button(
                        text(format!("Teoria: {}", c.kind.display_name().to_lowercase())).size(13),
                    )
                    .style(button::primary)
                    .on_press(Message::ShowSheet(parts::sheet_for(&c.kind))),
                );
            }
        }
        col = col.push(space::vertical().height(10));
        col = col.push(text("Schede di teoria").size(12).style(text::secondary));
        for s in electron_learn::SHEETS {
            col = col.push(
                button(text(s.title).size(13))
                    .style(button::text)
                    .on_press(Message::ShowSheet(s.id)),
            );
        }
        container(scrollable(col))
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn view_theory(&self) -> Element<'_, Message> {
        let header = row![button(text("← Proprietà").size(13))
            .style(button::text)
            .on_press(Message::ShowPanel(Panel::Properties)),];
        let body = markdown::view(&self.sheet_items, Theme::TokyoNight).map(Message::Link);
        container(
            column![header, scrollable(container(body).padding(14))]
                .spacing(4)
                .padding(8),
        )
        .width(340)
        .height(Length::Fill)
        .style(container::rounded_box)
        .into()
    }

    fn view_scope(&self) -> Element<'_, Message> {
        let controls = row![
            text("Transitorio").size(14),
            text("durata").size(12).style(text::secondary),
            text_input("10m", &self.t_stop)
                .on_input(Message::TStop)
                .on_submit(Message::RunTransient)
                .width(80)
                .padding(4),
            text("passo").size(12).style(text::secondary),
            text_input("10u", &self.t_step)
                .on_input(Message::TStep)
                .on_submit(Message::RunTransient)
                .width(80)
                .padding(4),
            button(text("Avvia").size(13))
                .style(button::primary)
                .on_press(Message::RunTransient),
            space::horizontal(),
            text(match &self.transient {
                Some(Ok((_, t))) => format!("{} campioni", t.time.len()),
                Some(Err(e)) => e.clone(),
                None => "Premi Avvia per simulare nel tempo".into(),
            })
            .size(12)
            .style(text::secondary),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let (time, traces): (&[f64], Vec<scope::Trace>) = match &self.transient {
            Some(Ok((n, t))) => (
                &t.time,
                self.probes
                    .iter()
                    .enumerate()
                    .filter_map(|(ch, &p)| {
                        let node = Self::node_in(n, &self.schematic, p)?;
                        Some(scope::Trace {
                            label: format!("CH{} ({}, {})", ch + 1, p.x, p.y),
                            values: t.voltage_trace(node),
                            color: editor::CHANNEL_COLORS[ch],
                        })
                    })
                    .collect(),
            ),
            _ => (&[], Vec::new()),
        };
        let plot = canvas(scope::Scope { time, traces })
            .width(Length::Fill)
            .height(230);
        container(column![controls, plot].spacing(6))
            .padding(10)
            .width(Length::Fill)
            .style(container::rounded_box)
            .into()
    }
}
