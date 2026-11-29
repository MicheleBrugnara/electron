//! ElectrON: simulatore di circuiti per imparare e progettare.

mod analysis;
mod editor;
mod examples;
mod flow;
mod history;
mod parts;
mod plot;
mod scope;
mod symbols;
mod templates;

use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::keyboard::{self, key::Named, Key};
use iced::widget::{
    button, canvas, checkbox, column, container, markdown, pick_list, row, scrollable, space, text,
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

/// Il primo campo della finestrella dei parametri, che riceve il fuoco all'apertura.
const DIALOG_FIELD: &str = "dialog-field";

/// Il valore della serie E12 subito sopra (`up`) o sotto quello dato.
fn e12_step(value: f64, up: bool) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return if up { 1.0 } else { value };
    }
    let decade = value.log10().floor() as i32;
    let candidates =
        (decade - 1..=decade + 1).flat_map(|d| catalog::E12.iter().map(move |m| m * 10f64.powi(d)));
    let tol = value * 1e-6;
    if up {
        candidates
            .filter(|&v| v > value + tol)
            .fold(f64::INFINITY, f64::min)
    } else {
        candidates.filter(|&v| v < value - tol).fold(0.0, f64::max)
    }
}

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

/// Che cosa esportare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    /// Distinta materiali in CSV.
    Bom,
    /// Netlist per l'editor PCB di KiCad.
    Kicad,
}

/// Lo strumento mostrato nel pannello in basso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    Scope,
    Fft,
    Bode,
    Sweep,
}

impl Instrument {
    const ALL: [Instrument; 4] = [
        Instrument::Scope,
        Instrument::Fft,
        Instrument::Bode,
        Instrument::Sweep,
    ];

    fn label(self) -> &'static str {
        match self {
            Instrument::Scope => "Oscilloscopio",
            Instrument::Fft => "FFT",
            Instrument::Bode => "Bode",
            Instrument::Sweep => "Sweep DC",
        }
    }
}

/// Un generatore dello schema, per scegliere l'ingresso del diagramma di Bode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceChoice {
    id: ComponentId,
    name: String,
}

impl std::fmt::Display for SourceChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

/// Un parametro del componente selezionato, per lo sweep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChoice {
    index: usize,
    label: String,
}

impl std::fmt::Display for FieldChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Risultato di uno sweep, con il nome del parametro e l'unità.
pub struct SweepResult {
    title: String,
    unit: &'static str,
    log: bool,
    sweep: analysis::Sweep,
}

/// Le forme d'onda selezionabili per un generatore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveKind {
    Dc,
    Sine,
    Square,
    Triangle,
    Sawtooth,
}

impl WaveKind {
    const ALL: [WaveKind; 5] = [
        WaveKind::Dc,
        WaveKind::Sine,
        WaveKind::Square,
        WaveKind::Triangle,
        WaveKind::Sawtooth,
    ];

    fn of(w: &Waveform) -> WaveKind {
        match w {
            Waveform::Dc(_) => WaveKind::Dc,
            Waveform::Sine { .. } => WaveKind::Sine,
            Waveform::Square { .. } => WaveKind::Square,
            Waveform::Triangle { .. } => WaveKind::Triangle,
            Waveform::Sawtooth { .. } => WaveKind::Sawtooth,
        }
    }

    /// Nuova forma d'onda che conserva, dove ha senso, il valore attuale.
    fn convert(self, w: &Waveform) -> Waveform {
        let level = match *w {
            Waveform::Dc(v) => v,
            Waveform::Sine { amplitude, .. } => amplitude,
            Waveform::Square { high, .. }
            | Waveform::Triangle { high, .. }
            | Waveform::Sawtooth { high, .. } => high,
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
            WaveKind::Triangle => Waveform::Triangle {
                low: -level,
                high: level,
                frequency: 1e3,
            },
            WaveKind::Sawtooth => Waveform::Sawtooth {
                low: 0.0,
                high: level,
                frequency: 1e3,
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
            WaveKind::Triangle => "Onda triangolare",
            WaveKind::Sawtooth => "Dente di sega",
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
    /// ▲▼ accanto a un valore: il valore E12 successivo (true) o precedente.
    StepField(usize, bool),
    CloseDialog,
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
    Export(ExportKind),
    ExportedTo(ExportKind, Option<PathBuf>),
    LoadExample(usize),
    InsertTemplate(usize),
    Undo,
    Redo,
    ToggleCurrents,
    Tick(std::time::Instant),
    ShowInstrument(Instrument),
    BodeSource(SourceChoice),
    FStart(String),
    FStop(String),
    RunBode,
    FftSteady(bool),
    BodeImpedance(bool),
    SweepField(FieldChoice),
    SweepStart(String),
    SweepStop(String),
    SweepPoints(String),
    SweepLog(bool),
    RunSweep,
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
    /// Riquadro di selezione in corso (angolo di partenza e angolo attuale).
    pub marquee: Option<(GridPoint, GridPoint)>,
    /// Componenti e fili scelti con il riquadro.
    pub multi: Vec<ComponentId>,
    pub multi_wires: Vec<usize>,
    /// La finestrella dei parametri aperta con il doppio clic.
    pub dialog: Option<ComponentId>,
    /// L'ultimo clic su un componente, per riconoscere il doppio clic.
    last_click: Option<(ComponentId, std::time::Instant)>,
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
    instrument: Instrument,
    bode_source: Option<ComponentId>,
    f_start: String,
    f_stop: String,
    bode: Option<Result<(Netlist, electron_sim::AcSweep), String>>,
    fft_steady: bool,
    /// Vero se il pannello Bode mostra l'impedenza vista dal generatore.
    bode_impedance: bool,
    sweep_field: usize,
    sweep_start: String,
    sweep_stop: String,
    sweep_points: String,
    sweep_log: bool,
    sweep: Option<Result<SweepResult, String>>,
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
            marquee: None,
            multi: Vec::new(),
            multi_wires: Vec::new(),
            dialog: None,
            last_click: None,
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
            instrument: Instrument::Scope,
            bode_source: None,
            f_start: "10".into(),
            f_stop: "1M".into(),
            bode: None,
            fft_steady: true,
            bode_impedance: false,
            sweep_field: 0,
            sweep_start: "0".into(),
            sweep_stop: "10".into(),
            sweep_points: "50".into(),
            sweep_log: false,
            sweep: None,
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
        // ELECTRON_SCHEDA=id apre una scheda di teoria (per le schermate).
        if let Some(sheet) = std::env::var("ELECTRON_SCHEDA")
            .ok()
            .and_then(|id| electron_learn::sheet(&id))
        {
            let _ = app.update(Message::ShowSheet(sheet.id));
        }
        // ELECTRON_STRUMENTO=n apre lo strumento n del pannello in basso (per le schermate).
        if let Some(i) = std::env::var("ELECTRON_STRUMENTO")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|i| Instrument::ALL.get(i).copied())
        {
            let _ = app.update(Message::ShowInstrument(i));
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

    pub(crate) fn node_in(
        netlist: &Netlist,
        schematic: &Schematic,
        p: GridPoint,
    ) -> Option<NodeId> {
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
            ComponentKind::LogicGate { model, function } => {
                let bit = |volt: f64| if volt > model.threshold { 1 } else { 0 };
                let names = ["A", "B"];
                let mut text = format!("{} · {}", e.name, function.name());
                for (k, name) in names.iter().enumerate().take(function.inputs()) {
                    text += &format!("\n{name} = {} ({})", bit(v(k)), fv(v(k)));
                }
                let out = function.inputs();
                text += &format!(
                    "\nuscita = {} ({}), I = {}",
                    bit(v(out)),
                    fv(v(out)),
                    fa(-i[out])
                );
                text
            }
            ComponentKind::FlipFlop { .. } => format!(
                "{}\nD = {}\nCLK = {}\nQ = {}, Q̄ = {}\nLo stato cambia sui fronti di salita del \
                 clock: guardalo con l'oscilloscopio.",
                e.name,
                fv(v(0)),
                fv(v(1)),
                fv(v(2)),
                fv(v(3))
            ),
            ComponentKind::Timer { .. } => {
                let vcc = v(0) - v(1);
                format!(
                    "{}\nVCC = {}\nsoglie: {} e {}\nTRIG = {}, THR = {}\nOUT = {}\n\
                     consumo = {}",
                    e.name,
                    fv(vcc),
                    fv(vcc / 3.0),
                    fv(2.0 * vcc / 3.0),
                    fv(v(2) - v(1)),
                    fv(v(3) - v(1)),
                    fv(v(5) - v(1)),
                    fa(i[0])
                )
            }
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
        self.multi.clear();
        self.multi_wires.clear();
        self.marquee = None;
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
        self.sweep = None;
        if self.instrument == Instrument::Bode {
            self.run_bode();
        } else {
            self.bode = None;
        }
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

    /// Seleziona i componenti e i fili che stanno per intero nel rettangolo `a`–`b`.
    fn select_area(&mut self, a: GridPoint, b: GridPoint) {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        let inside = |p: GridPoint| (x0..=x1).contains(&p.x) && (y0..=y1).contains(&p.y);
        self.multi = self
            .schematic
            .components
            .iter()
            .filter(|c| inside(c.position) && c.pins().into_iter().all(inside))
            .map(|c| c.id)
            .collect();
        self.multi_wires = self
            .schematic
            .wires
            .iter()
            .enumerate()
            .filter(|(_, w)| inside(w.a) && inside(w.b))
            .map(|(i, _)| i)
            .collect();
        // Un solo componente: si seleziona come con un clic, per vederne le proprietà.
        if self.multi.len() == 1 && self.multi_wires.is_empty() {
            let id = self.multi.pop();
            self.select(id);
        }
    }

    fn select(&mut self, id: Option<ComponentId>) {
        self.multi.clear();
        self.multi_wires.clear();
        if id != self.selected {
            self.selected = id;
            self.sweep_field = 0;
            self.suggest_sweep_range();
        }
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

    /// I generatori dello schema che possono fare da ingresso per il diagramma di Bode.
    fn sources(&self) -> Vec<SourceChoice> {
        self.schematic
            .components
            .iter()
            .filter(|c| {
                matches!(
                    c.kind,
                    ComponentKind::VoltageSource { .. }
                        | ComponentKind::CurrentSource { .. }
                        | ComponentKind::LogicOutput { .. }
                )
            })
            .map(|c| SourceChoice {
                id: c.id,
                name: c.name.clone(),
            })
            .collect()
    }

    /// Il generatore d'ingresso del Bode: quello scelto, oppure il primo sinusoidale, oppure
    /// il primo generatore.
    fn bode_input(&self) -> Option<ComponentId> {
        let sources = self.sources();
        if let Some(id) = self
            .bode_source
            .filter(|id| sources.iter().any(|s| s.id == *id))
        {
            return Some(id);
        }
        let sine = sources.iter().find(|s| {
            matches!(
                self.schematic.component(s.id).map(|c| &c.kind),
                Some(ComponentKind::VoltageSource {
                    waveform: Waveform::Sine { .. }
                })
            )
        });
        sine.or(sources.first()).map(|s| s.id)
    }

    fn run_bode(&mut self) {
        let (Some(f_start), Some(f_stop)) = (parse_si(&self.f_start), parse_si(&self.f_stop))
        else {
            self.bode = Some(Err(
                "Scrivi le frequenze come numeri, ad esempio 10 e 1M.".into()
            ));
            return;
        };
        let Some(input) = self.bode_input() else {
            self.bode = Some(Err("Serve un generatore come ingresso.".into()));
            return;
        };
        self.bode = Some(
            Netlist::from_schematic(&self.schematic)
                .map_err(|e| e.to_string())
                .and_then(|n| {
                    let idx = n
                        .elements
                        .iter()
                        .position(|e| e.component == input)
                        .ok_or("generatore non trovato")?;
                    let params = electron_sim::AcParams {
                        f_start,
                        f_stop,
                        points_per_decade: 50,
                    };
                    electron_sim::ac_sweep(&n, idx, &params)
                        .map(|s| (n, s))
                        .map_err(|e| e.to_string())
                }),
        );
    }

    fn run_sweep(&mut self) {
        let Some(c) = self.selected.and_then(|id| self.schematic.component(id)) else {
            self.sweep = Some(Err(
                "Seleziona il componente di cui far variare un parametro.".into(),
            ));
            return;
        };
        let fields = parts::fields(&c.kind);
        let Some(field) = fields.get(self.sweep_field) else {
            self.sweep = Some(Err(
                "Questo componente non ha parametri da far variare.".into()
            ));
            return;
        };
        let (Some(start), Some(stop), Some(points)) = (
            parse_si(&self.sweep_start),
            parse_si(&self.sweep_stop),
            self.sweep_points.trim().parse::<usize>().ok(),
        ) else {
            self.sweep = Some(Err(
                "Scrivi inizio, fine e numero di punti come numeri.".into()
            ));
            return;
        };
        if self.probes.is_empty() {
            self.sweep = Some(Err(
                "Metti almeno una sonda (P) sul nodo da misurare.".into()
            ));
            return;
        }
        let title = format!("{} di {}", field.label, c.name);
        let unit = field.unit;
        // Il duty cycle si scrive in percento come nel pannello delle proprietà.
        self.sweep = Some(
            analysis::dc_sweep(
                &self.schematic,
                c.id,
                self.sweep_field,
                (start, stop, points.min(2000)),
                self.sweep_log,
                &self.probes,
            )
            .map(|sweep| SweepResult {
                title,
                unit,
                log: self.sweep_log,
                sweep,
            }),
        );
    }

    /// Propone un intervallo di sweep attorno al valore attuale del parametro.
    fn suggest_sweep_range(&mut self) {
        let Some(c) = self.selected.and_then(|id| self.schematic.component(id)) else {
            return;
        };
        if let Some(f) = parts::fields(&c.kind).get(self.sweep_field) {
            let v = f.value;
            let (lo, hi, log) = if f.unit == "Ω" || f.unit == "F" || f.unit == "H" || f.unit == "Hz"
            {
                (v / 10.0, v * 10.0, true)
            } else if v == 0.0 {
                (-5.0, 5.0, false)
            } else if v > 0.0 {
                (0.0, 2.0 * v, false)
            } else {
                (2.0 * v, 0.0, false)
            };
            self.sweep_start = format_si(lo, "").replace(' ', "");
            self.sweep_stop = format_si(hi, "").replace(' ', "");
            self.sweep_log = log && lo > 0.0;
        }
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
                            let now = std::time::Instant::now();
                            let double = self.last_click.is_some_and(|(last, t)| {
                                last == id && now.duration_since(t).as_millis() < 450
                            });
                            self.select(Some(id));
                            if double {
                                self.last_click = None;
                                self.dialog = Some(id);
                                self.dragging = None;
                                self.drag_wires = None;
                                return iced::widget::operation::focus(DIALOG_FIELD)
                                    .chain(iced::widget::operation::select_all(DIALOG_FIELD));
                            }
                            self.last_click = Some((id, now));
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
                            // Sul vuoto parte il riquadro di selezione.
                            if self.selected_wire.is_none() {
                                self.marquee = Some((snapped, snapped));
                            }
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
                if let Some((_, corner)) = &mut self.marquee {
                    *corner = p;
                }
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
                if let Some((a, b)) = self.marquee.take() {
                    self.select_area(a, b);
                }
                self.drag_wires = None;
                if self.dragging.take().is_some() && self.moved {
                    self.changed();
                }
            }
            Message::CloseDialog => self.dialog = None,
            Message::StepField(i, up) => {
                let next = self
                    .selected
                    .and_then(|id| self.schematic.component(id))
                    .and_then(|c| {
                        parts::fields(&c.kind)
                            .get(i)
                            .map(|f| format_si(e12_step(f.value, up), f.unit).replace(' ', ""))
                    });
                if let Some(v) = next {
                    return self.update(Message::FieldChanged(i, v));
                }
            }
            Message::Cancel => {
                if self.dialog.is_some() {
                    self.dialog = None;
                } else if self.wire_start.is_some() {
                    self.wire_start = None;
                } else if self.tool != Tool::Select {
                    self.tool = Tool::Select;
                } else {
                    self.select(None);
                    self.multi.clear();
                    self.multi_wires.clear();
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
                if !self.multi.is_empty() || !self.multi_wires.is_empty() {
                    for id in std::mem::take(&mut self.multi) {
                        self.schematic.remove(id);
                    }
                    let mut wires = std::mem::take(&mut self.multi_wires);
                    wires.sort_unstable();
                    for i in wires.into_iter().rev() {
                        if i < self.schematic.wires.len() {
                            self.schematic.wires.remove(i);
                        }
                    }
                    self.changed();
                } else if let Some(id) = self.selected.take() {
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
            Message::Export(kind) => {
                let stem = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "schema".into());
                let (filter, ext, name) = match kind {
                    ExportKind::Bom => {
                        ("Distinta materiali (CSV)", "csv", format!("{stem}-bom.csv"))
                    }
                    ExportKind::Kicad => ("Netlist KiCad", "net", format!("{stem}.net")),
                };
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter(filter, &[ext])
                            .set_file_name(name)
                            .save_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    move |p| Message::ExportedTo(kind, p),
                );
            }
            Message::ExportedTo(kind, Some(path)) => self.export_to(kind, &path),
            Message::ExportedTo(_, None) => {}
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
            Message::ShowInstrument(i) => {
                self.instrument = i;
                if i == Instrument::Bode && self.bode.is_none() {
                    self.run_bode();
                }
            }
            Message::BodeSource(choice) => {
                self.bode_source = Some(choice.id);
                self.run_bode();
            }
            Message::FStart(v) => self.f_start = v,
            Message::FStop(v) => self.f_stop = v,
            Message::RunBode => self.run_bode(),
            Message::FftSteady(v) => self.fft_steady = v,
            Message::BodeImpedance(v) => self.bode_impedance = v,
            Message::SweepField(choice) => {
                self.sweep_field = choice.index;
                self.suggest_sweep_range();
            }
            Message::SweepStart(v) => self.sweep_start = v,
            Message::SweepStop(v) => self.sweep_stop = v,
            Message::SweepPoints(v) => self.sweep_points = v,
            Message::SweepLog(v) => self.sweep_log = v,
            Message::RunSweep => self.run_sweep(),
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

    fn export_to(&mut self, kind: ExportKind, path: &std::path::Path) {
        let content = match kind {
            ExportKind::Bom => Ok(electron_core::export::bom_csv(&self.schematic)),
            ExportKind::Kicad => {
                let source = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "schema.electron".into());
                electron_core::export::kicad_netlist(&self.schematic, &source)
                    .map_err(|e| e.to_string())
            }
        };
        self.status = Some(match content {
            Ok(text) => match std::fs::write(path, text) {
                Ok(()) => match kind {
                    ExportKind::Bom => format!("Distinta materiali salvata in {}", path.display()),
                    ExportKind::Kicad => format!(
                        "Netlist salvata in {}. In KiCad: editor PCB → File → Importa → Netlist.",
                        path.display()
                    ),
                },
                Err(e) => format!("Impossibile scrivere {}: {e}", path.display()),
            },
            Err(e) => e,
        });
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
            self.view_instruments(),
        ];
        let main: Element<'_, Message> = column![
            top,
            row![left, center.width(Length::Fill), right].height(Length::Fill)
        ]
        .into();
        match self.view_dialog() {
            Some(dialog) => iced::widget::stack![main, dialog].into(),
            None => main,
        }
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
            button(text("Distinta").size(14))
                .style(button::text)
                .on_press(Message::Export(ExportKind::Bom)),
            button(text("KiCad").size(14))
                .style(button::text)
                .on_press(Message::Export(ExportKind::Kicad)),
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
        if !self.multi.is_empty() || !self.multi_wires.is_empty() {
            let (nc, nw) = (self.multi.len(), self.multi_wires.len());
            let count = |n: usize, one: &str, many: &str| {
                format!("{n} {}", if n == 1 { one } else { many })
            };
            col = col.push(text("Selezione").size(18));
            col = col.push(
                text(format!(
                    "{} e {} selezionati.",
                    count(nc, "componente", "componenti"),
                    count(nw, "filo", "fili")
                ))
                .size(13),
            );
            col = col.push(
                button(text("Elimina la selezione").size(13))
                    .style(button::danger)
                    .on_press(Message::Delete),
            );
            col = col.push(
                text("Oppure premi Canc. Esc annulla la selezione.")
                    .size(12)
                    .style(text::secondary),
            );
            return container(scrollable(col))
                .height(Length::Fill)
                .style(container::rounded_box)
                .into();
        }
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
                col = col.push(self.view_parameters(c, false));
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

    /// Il modello di catalogo (o la forma d'onda) e i campi numerici di un componente,
    /// usati sia nel pannello Proprietà sia nella finestrella del doppio clic.
    fn view_parameters<'a>(
        &'a self,
        c: &'a electron_core::Component,
        in_dialog: bool,
    ) -> Element<'a, Message> {
        let mut col = Column::new().spacing(8);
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
                col =
                    col.push(pick_list(options, current, Message::PartChosen).width(Length::Fill));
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
            let mut input = text_input("valore, es. 4k7", &value)
                .on_input(move |s| Message::FieldChanged(i, s))
                .padding(6)
                .style(move |theme: &Theme, status| {
                    let mut s = text_input::default(theme, status);
                    if !valid {
                        s.border.color = Color::from_rgb(0.9, 0.35, 0.35);
                    }
                    s
                });
            if in_dialog && i == 0 {
                input = input.id(DIALOG_FIELD).on_submit(Message::CloseDialog);
            }
            if matches!(f.unit, "Ω" | "F" | "H") {
                let step = |label: &'static str, up: bool| {
                    button(text(label).size(12))
                        .style(button::secondary)
                        .padding([6, 9])
                        .on_press(Message::StepField(i, up))
                };
                col = col.push(
                    row![input, step("▼", false), step("▲", true)]
                        .spacing(4)
                        .align_y(Alignment::Center),
                );
            } else {
                col = col.push(input);
            }
        }
        col.into()
    }

    /// La finestrella aperta dal doppio clic su un componente.
    fn view_dialog(&self) -> Option<Element<'_, Message>> {
        let c = self
            .dialog
            .filter(|&id| self.selected == Some(id))
            .and_then(|id| self.schematic.component(id))?;
        let has_fields = !parts::fields(&c.kind).is_empty();
        let mut col = Column::new().spacing(10).padding(18).width(340);
        col = col.push(
            row![
                text(format!("{} · {}", c.name, c.kind.display_name())).size(18),
                space::horizontal(),
                button(text("✕").size(14))
                    .style(button::text)
                    .on_press(Message::CloseDialog),
            ]
            .align_y(Alignment::Center),
        );
        col = col.push(self.view_parameters(c, true));
        if !has_fields {
            col = col.push(
                text("Questo componente non ha valori da impostare.")
                    .size(12)
                    .style(text::secondary),
            );
        }
        col = col.push(
            text(if has_fields {
                "Le modifiche si applicano mentre scrivi. ▲▼ passano al valore E12 vicino. \
                 Invio o Esc chiudono."
            } else {
                "Esc chiude."
            })
            .size(12)
            .style(text::secondary),
        );
        col = col.push(
            row![
                button(text("Ruota (R)").size(13))
                    .style(button::secondary)
                    .on_press(Message::Rotate),
                button(text("Elimina").size(13))
                    .style(button::danger)
                    .on_press(Message::Delete),
                space::horizontal(),
                button(text("Fatto").size(13))
                    .style(button::primary)
                    .on_press(Message::CloseDialog),
            ]
            .spacing(8),
        );
        let card = container(col).style(|theme: &Theme| {
            let mut s = container::rounded_box(theme);
            s.background = Some(theme.extended_palette().background.base.color.into());
            s.border = s
                .border
                .rounded(10)
                .width(1)
                .color(theme.extended_palette().background.strong.color);
            s
        });
        let backdrop =
            iced::widget::mouse_area(iced::widget::center(iced::widget::opaque(card)).style(
                |_| container::Style::default().background(Color::from_rgba(0.0, 0.0, 0.0, 0.35)),
            ))
            .on_press(Message::CloseDialog);
        Some(iced::widget::opaque(backdrop))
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

    fn view_instruments(&self) -> Element<'_, Message> {
        let mut tabs = row![].spacing(4);
        for i in Instrument::ALL {
            let b = button(text(i.label()).size(13))
                .padding([4, 12])
                .on_press(Message::ShowInstrument(i));
            tabs = tabs.push(if self.instrument == i {
                b.style(button::primary)
            } else {
                b.style(button::secondary)
            });
        }
        let sheet = match self.instrument {
            Instrument::Scope => "generatori",
            Instrument::Fft => "fft",
            Instrument::Bode => "bode",
            Instrument::Sweep => "sweep",
        };
        tabs = tabs.push(space::horizontal()).push(
            button(text("Teoria dello strumento").size(12))
                .padding([4, 10])
                .style(button::text)
                .on_press(Message::ShowSheet(sheet)),
        );
        let body = match self.instrument {
            Instrument::Scope => self.view_scope(),
            Instrument::Fft => self.view_fft(),
            Instrument::Bode => self.view_bode(),
            Instrument::Sweep => self.view_sweep(),
        };
        container(column![tabs, body].spacing(6))
            .padding(10)
            .width(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    /// Nodi sotto le sonde, con la loro etichetta e il colore del canale.
    fn probe_nodes(&self, n: &Netlist) -> Vec<(String, NodeId, Color)> {
        self.probes
            .iter()
            .enumerate()
            .filter_map(|(ch, &p)| {
                Self::node_in(n, &self.schematic, p)
                    .map(|node| (format!("CH{}", ch + 1), node, editor::CHANNEL_COLORS[ch]))
            })
            .collect()
    }

    fn view_fft(&self) -> Element<'_, Message> {
        let controls = row![
            text("Spettro delle tracce dell'oscilloscopio").size(14),
            checkbox(self.fft_steady)
                .label("solo la seconda metà (regime)")
                .on_toggle(Message::FftSteady)
                .text_size(12),
            space::horizontal(),
            text("Durata").size(12).style(text::secondary),
            text_input("10m", &self.t_stop)
                .on_input(Message::TStop)
                .on_submit(Message::RunTransient)
                .width(70)
                .padding(4),
            text("s").size(12).style(text::secondary),
            button(text("Simula").size(13))
                .style(button::primary)
                .on_press(Message::RunTransient),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: true,
            x_unit: "Hz",
            y_unit: "dBV",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: "Metti le sonde (P) e avvia il transitorio dall'oscilloscopio: qui vedrai \
                   le frequenze che compongono il segnale."
                .into(),
        };
        if let Some(Ok((n, t))) = &self.transient {
            let from = if self.fft_steady { 0.5 } else { 0.0 };
            let mut notes = Vec::new();
            let mut few_periods = false;
            for (label, node, color) in self.probe_nodes(n) {
                let Some(sp) = analysis::spectrum(&t.time, &t.voltage_trace(node), from) else {
                    continue;
                };
                if let Some((f0, a0)) = sp.fundamental() {
                    let mut note =
                        format!("{label}: {} {} pk", format_si(f0, "Hz"), format_si(a0, "V"));
                    if sp.mean.abs() > 1e-3 * a0.max(1e-6) {
                        note += &format!(", media {}", format_si(sp.mean, "V"));
                    }
                    match sp.thd() {
                        Some(thd) => note += &format!(", THD {thd:.2}%"),
                        None => few_periods = true,
                    }
                    notes.push(note);
                }
                if chart.x.is_empty() {
                    chart.x = sp.frequencies.clone();
                }
                chart.series.push(plot::Series {
                    label,
                    values: sp.dbv(),
                    color,
                    right_axis: false,
                    dashed: false,
                });
            }
            chart.header = notes.join("   ");
            if few_periods {
                chart.header += "   (THD: servono più periodi, allunga la durata)";
            }
        }
        column![controls, canvas(chart).width(Length::Fill).height(230)]
            .spacing(6)
            .into()
    }

    fn view_bode(&self) -> Element<'_, Message> {
        let sources = self.sources();
        let current = self
            .bode_input()
            .and_then(|id| sources.iter().find(|s| s.id == id).cloned());
        let controls = row![
            text("Ingresso").size(12).style(text::secondary),
            pick_list(sources, current, Message::BodeSource)
                .text_size(13)
                .padding(4),
            text("da").size(12).style(text::secondary),
            text_input("10", &self.f_start)
                .on_input(Message::FStart)
                .on_submit(Message::RunBode)
                .width(70)
                .padding(4),
            text("a").size(12).style(text::secondary),
            text_input("1M", &self.f_stop)
                .on_input(Message::FStop)
                .on_submit(Message::RunBode)
                .width(70)
                .padding(4),
            text("Hz").size(12).style(text::secondary),
            button(text("Calcola").size(13))
                .style(button::primary)
                .on_press(Message::RunBode),
            space::horizontal(),
            checkbox(self.bode_impedance)
                .label("Impedenza vista dal generatore")
                .on_toggle(Message::BodeImpedance)
                .text_size(12),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: true,
            x_unit: "Hz",
            y_unit: "dB",
            y2_unit: "°",
            series: Vec::new(),
            header: String::new(),
            hint: match &self.bode {
                Some(Err(e)) => e.clone(),
                _ => "Metti una sonda (P) sul nodo d'uscita: il diagramma mostra il \
                      rapporto tra la sua tensione e quella del generatore d'ingresso."
                    .into(),
            },
        };
        if let (true, Some(Ok((_, sweep)))) = (self.bode_impedance, &self.bode) {
            chart.x = sweep.frequencies.clone();
            chart.y_unit = "Ω";
            let mag: Vec<f64> = sweep
                .input_impedance
                .iter()
                .map(|z| z.0.hypot(z.1))
                .collect();
            let phase: Vec<f64> = sweep
                .input_impedance
                .iter()
                .map(|z| z.1.atan2(z.0).to_degrees())
                .collect();
            let finite = |m: &&f64| m.is_finite();
            let extreme = |pick: fn(f64, f64) -> bool| {
                let mut best: Option<(usize, f64)> = None;
                for (i, &m) in mag.iter().enumerate().filter(|(_, m)| finite(m)) {
                    if best.is_none_or(|(_, b)| pick(m, b)) {
                        best = Some((i, m));
                    }
                }
                best
            };
            let mut notes = Vec::new();
            if let Some((i, m)) = extreme(|a, b| a < b) {
                notes.push(format!(
                    "|Z| minima {} a {}",
                    format_si(m, "Ω"),
                    format_si(sweep.frequencies[i], "Hz")
                ));
            }
            if let Some((i, m)) = extreme(|a, b| a > b) {
                notes.push(format!(
                    "massima {} a {}",
                    format_si(m, "Ω"),
                    format_si(sweep.frequencies[i], "Hz")
                ));
            }
            chart.header = notes.join(", ") + " · fase > 0: induttiva";
            chart.series.push(plot::Series {
                label: "|Z|".into(),
                values: mag,
                color: editor::CHANNEL_COLORS[0],
                right_axis: false,
                dashed: false,
            });
            chart.series.push(plot::Series {
                label: "fase".into(),
                values: phase,
                color: Color {
                    a: 0.75,
                    ..editor::CHANNEL_COLORS[0]
                },
                right_axis: true,
                dashed: true,
            });
        } else if let Some(Ok((n, sweep))) = &self.bode {
            chart.x = sweep.frequencies.clone();
            let mut notes = Vec::new();
            for (label, node, color) in self.probe_nodes(n) {
                let bode = sweep.bode(node);
                let db: Vec<f64> = bode.iter().map(|b| b.0).collect();
                let phase: Vec<f64> = bode.iter().map(|b| b.1).collect();
                // Guadagno massimo e banda a −3 dB rispetto al massimo.
                if let Some((imax, &gmax)) = db.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))
                {
                    let mut note = format!("{label}: max {gmax:.1} dB");
                    let low = (0..imax).rev().find(|&i| db[i] < gmax - 3.0);
                    let high = (imax..db.len()).find(|&i| db[i] < gmax - 3.0);
                    if let Some(i) = low {
                        note += &format!(", −3 dB a {}", format_si(sweep.frequencies[i], "Hz"));
                    }
                    if let Some(i) = high {
                        note += &format!(
                            "{} {}",
                            if low.is_some() { " e" } else { ", −3 dB a" },
                            format_si(sweep.frequencies[i], "Hz")
                        );
                    }
                    notes.push(note);
                }
                chart.series.push(plot::Series {
                    label: format!("{label} dB"),
                    values: db,
                    color,
                    right_axis: false,
                    dashed: false,
                });
                chart.series.push(plot::Series {
                    label: format!("{label} fase"),
                    values: phase,
                    color: Color { a: 0.75, ..color },
                    right_axis: true,
                    dashed: true,
                });
            }
            chart.header = notes.join("   ");
        }
        column![controls, canvas(chart).width(Length::Fill).height(230)]
            .spacing(6)
            .into()
    }

    fn view_sweep(&self) -> Element<'_, Message> {
        let selected = self.selected.and_then(|id| self.schematic.component(id));
        let choices: Vec<FieldChoice> = selected
            .map(|c| {
                parts::fields(&c.kind)
                    .into_iter()
                    .enumerate()
                    .map(|(index, f)| FieldChoice {
                        index,
                        label: format!("{} di {}", f.label, c.name),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let current = choices.get(self.sweep_field).cloned();
        let controls = row![
            pick_list(choices, current, Message::SweepField)
                .placeholder("Seleziona un componente nello schema")
                .text_size(13)
                .padding(4),
            text("da").size(12).style(text::secondary),
            text_input("0", &self.sweep_start)
                .on_input(Message::SweepStart)
                .on_submit(Message::RunSweep)
                .width(70)
                .padding(4),
            text("a").size(12).style(text::secondary),
            text_input("10", &self.sweep_stop)
                .on_input(Message::SweepStop)
                .on_submit(Message::RunSweep)
                .width(70)
                .padding(4),
            text("punti").size(12).style(text::secondary),
            text_input("50", &self.sweep_points)
                .on_input(Message::SweepPoints)
                .on_submit(Message::RunSweep)
                .width(50)
                .padding(4),
            checkbox(self.sweep_log)
                .label("log")
                .on_toggle(Message::SweepLog)
                .text_size(12),
            button(text("Avvia").size(13))
                .style(button::primary)
                .on_press(Message::RunSweep),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "",
            y_unit: "V",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: match &self.sweep {
                Some(Err(e)) => e.clone(),
                _ => "Seleziona un componente, scegli il parametro da far variare e premi \
                      Avvia: il grafico mostra la tensione delle sonde (P) in continua."
                    .into(),
            },
        };
        if let Some(Ok(r)) = &self.sweep {
            chart.x = r.sweep.values.clone();
            chart.x_log = r.log;
            chart.x_unit = r.unit;
            chart.header = format!("Tensione delle sonde al variare di: {}", r.title);
            for (ch, values) in r.sweep.voltages.iter().enumerate() {
                chart.series.push(plot::Series {
                    label: format!("CH{}", ch + 1),
                    values: values.clone(),
                    color: editor::CHANNEL_COLORS[ch],
                    right_axis: false,
                    dashed: false,
                });
            }
        }
        column![controls, canvas(chart).width(Length::Fill).height(230)]
            .spacing(6)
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
        // Misure automatiche sulla seconda metà (a regime), come negli oscilloscopi veri.
        let mut readings = row![].spacing(18);
        for tr in &traces {
            if let Some(m) = analysis::measure(time, &tr.values, 0.5) {
                let channel = tr.label.split(' ').next().unwrap_or("");
                readings = readings.push(
                    text(format!(
                        "{channel}: media {} · RMS {} · picco-picco {}",
                        format_si(m.mean, "V"),
                        format_si(m.rms, "V"),
                        format_si(m.max - m.min, "V")
                    ))
                    .size(12)
                    .font(iced::Font::MONOSPACE)
                    .color(tr.color),
                );
            }
        }
        let plot = canvas(scope::Scope { time, traces })
            .width(Length::Fill)
            .height(230);
        column![controls, plot, readings].spacing(6).into()
    }
}

#[cfg(test)]
mod tests {
    use super::e12_step;

    #[test]
    fn passo_e12() {
        let close = |a: f64, b: f64| (a - b).abs() < b * 1e-9;
        assert!(close(e12_step(1000.0, true), 1200.0));
        assert!(close(e12_step(1000.0, false), 820.0));
        assert!(close(e12_step(8200.0, true), 10_000.0));
        // Un valore fuori serie va al vicino nella direzione chiesta.
        assert!(close(e12_step(4600.0, true), 4700.0));
        assert!(close(e12_step(4600.0, false), 3900.0));
        assert!(close(e12_step(220e-9, true), 270e-9));
    }
}
