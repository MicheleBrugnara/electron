//! ElectrON: simulatore di circuiti per imparare e progettare.

mod analysis;
mod dsp;
mod editor;
mod examples;
mod export;
mod fiber;
mod flow;
mod guide;
mod help;
mod history;
mod icons;
mod industry;
mod install;
mod lines;
mod parts;
mod plant;
mod plc;
mod plot;
mod power;
mod prefs;
mod rf;
mod scope;
mod symbols;
mod templates;
mod theme;
mod widgets;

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

/// Il campo di ricerca della tavolozza (Ctrl+F lo attiva).
const SEARCH_FIELD: &str = "search-field";

fn main() -> iced::Result {
    let mut app = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .window_size((1440.0, 900.0))
        .default_font(theme::SANS)
        .antialiasing(true);
    for f in theme::FONT_FILES {
        app = app.font(f);
    }
    app.run()
}

/// La scheda del pannello di sinistra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Parts,
    Templates,
    Examples,
}

/// L'area di lavoro: lo schema del circuito, gli strumenti di progetto RF o quelli di
/// elettrotecnica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workspace {
    Schema,
    Rf,
    Power,
    Plant,
    Install,
    Dsp,
    Plc,
    /// Impianti industriali e fotovoltaici con i progetti tipo.
    Industry,
    /// Le procedure guidate: dalle specifiche al sistema.
    Guide,
    /// Le linee di trasmissione: cavi, riflessioni e procedura guidata.
    Lines,
    /// La fibra ottica: fibre, dispersione e procedura guidata.
    Fiber,
}

impl Workspace {
    /// Le aree raccolte sotto "Trasmissione": RF e antenne, progetto del collegamento
    /// radio.
    pub fn transmission(self) -> bool {
        matches!(
            self,
            Workspace::Rf | Workspace::Guide | Workspace::Lines | Workspace::Fiber
        )
    }
}

/// Le finestre sovrapposte dell'aiuto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Welcome,
    Shortcuts,
    /// Esportazione dello schema in PDF con il cartiglio.
    Sheet,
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
    /// "Esporta" su un grafico: chiede dove salvarlo.
    ExportChart(export::ChartJob),
    ChartExportedTo(export::ChartJob, Option<PathBuf>),
    /// I campi della finestra "Esporta in PDF".
    Sheet(export::dialog::SheetMsg),
    /// Apre la finestra "Esporta in PDF".
    OpenSheetDialog,
    ExportSheetPdf,
    SheetPdfTo(Option<PathBuf>),
    /// La documentazione di progetto in PDF.
    ExportDocsPdf,
    DocsPdfTo(Option<PathBuf>),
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
    ToggleTheme,
    ShowLeftTab(LeftTab),
    Search(String),
    FocusSearch,
    /// Invio nel campo di ricerca: sceglie il primo componente trovato.
    SearchSubmit,
    ToggleGroup(&'static str),
    ShowOverlay(Option<Overlay>),
    WelcomeOnStart(bool),
    ToggleInstruments,
    /// Apre o chiude l'interruttore selezionato.
    ToggleSwitch,
    ShowWorkspace(Workspace),
    Rf(rf::Msg),
    Power(power::Msg),
    Plant(plant::Msg),
    Industry(industry::Msg),
    Lines(lines::Msg),
    Fiber(fiber::Msg),
    Guide(guide::Msg),
    Install(install::Msg),
    Plc(plc::Msg),
    Dsp(dsp::Msg),
    /// Le tracce dell'oscilloscopio nello strumento "Il tuo segnale".
    DspFromScope,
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
    prefs: prefs::Prefs,
    left_tab: LeftTab,
    search: String,
    /// Gruppi della tavolozza chiusi.
    collapsed: std::collections::BTreeSet<&'static str>,
    overlay: Option<Overlay>,
    show_instruments: bool,
    /// Interruttore già selezionato su cui si è premuto: se non si trascina, il rilascio
    /// lo commuta.
    press_toggle: Option<ComponentId>,
    workspace: Workspace,
    /// L'ultima sezione aperta di "Trasmissione", per tornarci dalla barra in alto.
    tx_last: Workspace,
    rf: rf::RfState,
    power: power::PowerState,
    plant: plant::PlantState,
    industry: industry::IndustryState,
    guide: guide::GuideState,
    lines: lines::LinesState,
    fiber: fiber::FiberState,
    install: install::InstallState,
    plc: plc::PlcState,
    dsp: dsp::DspState,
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
            prefs: prefs::Prefs::load(),
            left_tab: LeftTab::Parts,
            search: String::new(),
            collapsed: std::collections::BTreeSet::new(),
            overlay: None,
            show_instruments: true,
            press_toggle: None,
            workspace: Workspace::Schema,
            tx_last: Workspace::Rf,
            rf: rf::RfState::default(),
            power: power::PowerState::default(),
            plant: plant::PlantState::default(),
            industry: industry::IndustryState::default(),
            guide: guide::GuideState::default(),
            lines: lines::LinesState::default(),
            fiber: fiber::FiberState::default(),
            install: install::InstallState::default(),
            plc: plc::PlcState::default(),
            dsp: dsp::DspState::default(),
        };
        // ELECTRON_TEMA=chiaro|scuro sceglie il tema senza toccare le preferenze.
        match std::env::var("ELECTRON_TEMA").as_deref() {
            Ok("chiaro") => app.prefs.dark = false,
            Ok("scuro") => app.prefs.dark = true,
            _ => {}
        }
        if app.prefs.welcome {
            app.overlay = Some(Overlay::Welcome);
        }
        // ELECTRON_AIUTO=benvenuto|scorciatoie|no apre (o chiude) una finestra d'aiuto.
        match std::env::var("ELECTRON_AIUTO").as_deref() {
            Ok("benvenuto") => app.overlay = Some(Overlay::Welcome),
            Ok("scorciatoie") => app.overlay = Some(Overlay::Shortcuts),
            Ok("no") => app.overlay = None,
            Ok("pdf") => app.overlay = Some(Overlay::Sheet),
            _ => {}
        }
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
        // ELECTRON_SELEZIONA=R1 seleziona un componente, ELECTRON_CERCA=testo riempie la
        // ricerca della tavolozza (per le schermate).
        if let Ok(name) = std::env::var("ELECTRON_SELEZIONA") {
            let id = app
                .schematic
                .components
                .iter()
                .find(|c| c.name == name)
                .map(|c| c.id);
            app.select(id);
        }
        if let Ok(q) = std::env::var("ELECTRON_CERCA") {
            app.search = q;
        }
        // ELECTRON_AREA=rf apre l'area RF (per le schermate); ELECTRON_RF_RETE=n usa la
        // rete a L numero n con i valori di commercio.
        if std::env::var("ELECTRON_AREA").as_deref() == Ok("lna") {
            app.workspace = Workspace::Rf;
            app.overlay = None;
            let _ = app.rf.update(rf::Msg::Tool(rf::RfTool::Lna));
            if std::env::var("ELECTRON_RF_PIANO").as_deref() == Ok("carico") {
                let _ = app
                    .rf
                    .update(rf::Msg::Lna(rf::LnaMsg::Plane(rf::Plane::Load)));
            }
        }
        if std::env::var("ELECTRON_AREA").as_deref() == Ok("spettro") {
            app.workspace = Workspace::Rf;
            app.overlay = None;
            let _ = app.rf.update(rf::Msg::Tool(rf::RfTool::Spectrum));
            if let Some(n) = std::env::var("ELECTRON_RF_SCENARIO")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
            {
                let _ = app.rf.update(rf::Msg::Spectrum(rf::SpectrumMsg::Scenario(
                    rf::SCENARIOS[n % rf::SCENARIOS.len()],
                )));
            }
        }
        if let Ok(kind) = std::env::var("ELECTRON_ANTENNA") {
            app.workspace = Workspace::Rf;
            app.overlay = None;
            let _ = app.rf.update(rf::Msg::Tool(rf::RfTool::Antenna));
            if kind == "patch" {
                let _ = app.rf.update(rf::Msg::Antenna(rf::AntennaMsg::Kind(
                    rf::AntennaKind::Patch,
                )));
            }
        }
        if std::env::var("ELECTRON_AREA").as_deref() == Ok("rf") {
            app.workspace = Workspace::Rf;
            app.overlay = None;
            if let Some(n) = std::env::var("ELECTRON_RF_RETE")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
            {
                let _ = app.rf.update(rf::Msg::Use(n, true));
            }
            // ELECTRON_RF_RETE=linee: una rete con linea e stub, per vederne lo schema.
            if std::env::var("ELECTRON_RF_RETE").as_deref() == Ok("linee") {
                for (i, (k, v)) in [
                    (rf::RfKind::Line, "40"),
                    (rf::RfKind::ShortStub, "35"),
                    (rf::RfKind::OpenStub, "20"),
                ]
                .into_iter()
                .enumerate()
                {
                    let _ = app.rf.update(rf::Msg::AddKind(rf::KindChoice(k)));
                    let _ = app.rf.update(rf::Msg::Add);
                    let _ = app.rf.update(rf::Msg::Value(i, v.into()));
                }
            }
        }
        // ELECTRON_AREA=monofase|trifase apre l'elettrotecnica; ELECTRON_RIFASA=1 collega i
        // condensatori, ELECTRON_TRIFASE_ESEMPIO=n sceglie un esempio trifase.
        let area = std::env::var("ELECTRON_AREA").unwrap_or_default();
        // ELECTRON_AREA=progetta apre le procedure guidate; ELECTRON_PROGETTA_ESEMPIO=n
        // l'esempio, ELECTRON_PASSO=n il passo (da 0).
        // ELECTRON_AREA=linee apre le linee di trasmissione; ELECTRON_LINEE=cavi|riflessioni|
        // progetta lo strumento, ELECTRON_LINEE_ESEMPIO=n l'esempio, ELECTRON_PASSO=n il
        // passo, ELECTRON_LINEE_GEOMETRIA=bifilare|microstriscia, ELECTRON_LINEE_CARICO=n.
        if area == "linee" {
            app.workspace = Workspace::Lines;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Ok(t) = std::env::var("ELECTRON_LINEE") {
                app.lines.update(lines::tool(&t));
            }
            if let Ok(g) = std::env::var("ELECTRON_LINEE_GEOMETRIA") {
                app.lines.update(lines::geom(&g));
            }
            if let Some(c) = n("ELECTRON_LINEE_CARICO") {
                app.lines.update(lines::preset(c));
            }
            if let Some(e) = n("ELECTRON_LINEE_ESEMPIO") {
                app.lines.update(lines::scenario(e));
            }
            if let Some(p) = n("ELECTRON_PASSO") {
                app.lines.update(lines::step(p));
            }
        }
        // ELECTRON_AREA=fibra apre la fibra ottica; ELECTRON_FIBRA=fibre|dispersione|progetta,
        // ELECTRON_FIBRA_TIPO=OS2|OM3..., ELECTRON_FIBRA_ESEMPIO=n, ELECTRON_PASSO=n,
        // ELECTRON_FIBRA_CAMPI=lambda:850,km:2 (campi degli strumenti).
        if area == "fibra" {
            app.workspace = Workspace::Fiber;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Ok(t) = std::env::var("ELECTRON_FIBRA") {
                app.fiber.update(fiber::tool(&t));
            }
            if let Ok(id) = std::env::var("ELECTRON_FIBRA_TIPO") {
                app.fiber.update(fiber::fiber(&id));
            }
            if let Ok(c) = std::env::var("ELECTRON_FIBRA_CAMPI") {
                for kv in c.split(',') {
                    if let Some((k, v)) = kv.split_once(':') {
                        if let Some(msg) = fiber::set(k, v) {
                            app.fiber.update(msg);
                        }
                    }
                }
            }
            if let Some(e) = n("ELECTRON_FIBRA_ESEMPIO") {
                app.fiber.update(fiber::scenario(e));
            }
            if let Some(p) = n("ELECTRON_PASSO") {
                app.fiber.update(fiber::step(p));
            }
        }
        if area == "progetta" {
            app.workspace = Workspace::Guide;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Some(e) = n("ELECTRON_PROGETTA_ESEMPIO") {
                let _ = app.guide.update(guide::scenario(e));
            }
            // ELECTRON_PROGETTA_PROFILO=file.gpx carica un profilo del terreno.
            if let Ok(f) = std::env::var("ELECTRON_PROGETTA_PROFILO") {
                let _ = app.guide.update(guide::profile_file(&f));
            }
            if let Some(p) = n("ELECTRON_PASSO") {
                let _ = app.guide.update(guide::step(p));
            }
            match std::env::var("ELECTRON_PROGETTA_VISTA").as_deref() {
                Ok("shannon") => {
                    let _ = app.guide.update(guide::shannon());
                }
                Ok("costellazione") => {
                    let _ = app.guide.update(guide::constellation());
                }
                Ok("costellazione-limite") => {
                    let _ = app.guide.update(guide::constellation());
                    let _ = app.guide.update(guide::cloud_at_limit());
                }
                Ok("attenuazione") => {
                    let _ = app
                        .guide
                        .update(guide::chan_view(guide::wireless::ChanView::Loss));
                }
                Ok("mappa") => {
                    let _ = app.guide.update(guide::where_map(true));
                }
                Ok("profilo") => {
                    let _ = app.guide.update(guide::where_map(false));
                }
                _ => {}
            }
        }
        if area == "trasformatore" || area == "motori" {
            app.workspace = Workspace::Power;
            app.overlay = None;
            if area == "trasformatore" {
                app.power
                    .update(power::Msg::Tool(power::PowerTool::Transformer));
            } else {
                app.power.update(power::Msg::Tool(power::PowerTool::Motor));
                // ELECTRON_MOTORE=n sceglie l'esempio, ELECTRON_AVVIAMENTO=n l'avviamento.
                if let Some(n) = std::env::var("ELECTRON_MOTORE")
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok())
                {
                    app.power.update(power::motor_example(n));
                }
                if let Some(n) = std::env::var("ELECTRON_AVVIAMENTO")
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok())
                {
                    app.power.update(power::motor_start(n));
                }
            }
        }
        // ELECTRON_AREA=impianti apre gli impianti; ELECTRON_IMPIANTI=n sceglie lo strumento
        // (0 protezioni, 1 linee, 2 differenziale), ELECTRON_IMPIANTI_ESEMPIO=n l'esempio.
        // ELECTRON_AREA=schemi apre lo schema del quadro; ELECTRON_SCHEMA_ESEMPIO=n sceglie
        // il quadro, ELECTRON_SCHEMA_CIRCUITO=n il circuito e ELECTRON_SCHEMA_VISTA=0|1|2
        // la vista (unifilare, multifilare, fronte quadro).
        if area == "schemi" {
            app.workspace = Workspace::Install;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Some(e) = n("ELECTRON_SCHEMA_ESEMPIO") {
                let _ = app.install.update(install::example(e));
            }
            if let Some(v) = n("ELECTRON_SCHEMA_VISTA") {
                let v = electron_install::pdf::View::ALL[v % 3];
                let _ = app.install.update(install::Msg::View(v));
            }
            if let Some(c) = n("ELECTRON_SCHEMA_CIRCUITO") {
                let _ = app.install.update(install::Msg::Select(c));
            }
        }
        // ELECTRON_AREA=plc apre il PLC; ELECTRON_PLC_ESEMPIO=n sceglie l'esercizio,
        // ELECTRON_PLC_INGRESSI=1,0 tiene premuti quei pulsanti e ELECTRON_PLC_MS=n fa
        // girare il programma per n ms.
        if area == "plc" {
            app.workspace = Workspace::Plc;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Some(e) = n("ELECTRON_PLC_ESEMPIO") {
                let _ = app.plc.update(plc::example(e));
            }
            let held: Vec<usize> = std::env::var("ELECTRON_PLC_INGRESSI")
                .ok()
                .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
                .unwrap_or_default();
            for i in &held {
                let _ = app.plc.update(plc::Msg::Press(*i, true));
            }
            if let Some(ms) = n("ELECTRON_PLC_MS") {
                for k in 0..ms / plc::TICK_MS as usize {
                    // I pulsanti si rilasciano dopo mezzo secondo, come una pressione vera.
                    if k == 10 {
                        for i in &held {
                            let _ = app.plc.update(plc::Msg::Press(*i, false));
                        }
                    }
                    let _ = app.plc.update(plc::Msg::Tick);
                }
            }
            if let Some(r) = n("ELECTRON_PLC_SEGMENTO") {
                let _ = app.plc.update(plc::Msg::Select(r));
            }
        }
        // ELECTRON_AREA=industria apre impianti industriali e FV; ELECTRON_INDUSTRIA=n sceglie
        // lo strumento (0 progetto, 1 FV, 2 cabina, 3 motori), ELECTRON_INDUSTRIA_PROGETTO=n
        // il progetto tipo e ELECTRON_INDUSTRIA_MOTORE=n la partenza motore.
        if area == "industria" {
            app.workspace = Workspace::Industry;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Some(e) = n("ELECTRON_INDUSTRIA_PROGETTO") {
                let _ = app.industry.update(industry::template(e));
            }
            if let Some(t) = n("ELECTRON_INDUSTRIA") {
                let _ = app.industry.update(industry::tool(t));
            }
            if let Some(i) = n("ELECTRON_INDUSTRIA_MOTORE") {
                let _ = app.industry.update(industry::Msg::Select(i));
            }
            // ELECTRON_INDUSTRIA_SCHEMA=1 apre il quadro del progetto negli schemi.
            if n("ELECTRON_INDUSTRIA_SCHEMA") == Some(1) {
                let b = app.industry.board();
                let _ = app.install.update(install::Msg::Load(Box::new(b)));
                app.workspace = Workspace::Install;
            }
        }
        if area == "impianti" {
            app.workspace = Workspace::Plant;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Some(t) = n("ELECTRON_IMPIANTI") {
                app.plant.update(plant::tool(t));
            }
            if let Some(e) = n("ELECTRON_IMPIANTI_ESEMPIO") {
                app.plant.update(plant::example(e));
            }
            // ELECTRON_LINEA_PROGETTA=1 preme "Scegli sezione e protezione".
            if std::env::var("ELECTRON_LINEA_PROGETTA").is_ok() {
                app.plant.update(plant::Msg::Line(plant::line::Msg::Design));
            }
        }
        // ELECTRON_AREA=segnali apre l'area segnali; ELECTRON_SEGNALI=n sceglie lo strumento
        // (0 filtri, 1 piano Z, 2 FFT, 3 spettrogramma, 4 wavelet, 5 campionamento, 6 convoluzione, 7 il tuo segnale),
        // ELECTRON_SEGNALI_ESEMPIO=n l'esempio.
        if area == "segnali" {
            app.workspace = Workspace::Dsp;
            app.overlay = None;
            let n = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<usize>().ok());
            if let Some(t) = n("ELECTRON_SEGNALI") {
                let _ = app.dsp.update(dsp::tool(t));
            }
            if let Some(e) = n("ELECTRON_SEGNALI_ESEMPIO") {
                let _ = app.dsp.update(dsp::example(e));
            }
            // ELECTRON_SEGNALI_FILTRO=1: nel "tuo segnale", il filtro consigliato.
            if std::env::var("ELECTRON_SEGNALI_FILTRO").as_deref() == Ok("1") {
                let _ = app.dsp.update(dsp::suggest_filter());
            }
        }
        if area == "monofase" || area == "trifase" {
            app.workspace = Workspace::Power;
            app.overlay = None;
            let rifasa = std::env::var("ELECTRON_RIFASA").as_deref() == Ok("1");
            if area == "trifase" {
                app.power.update(power::Msg::Tool(power::PowerTool::Three));
                if let Some(n) = std::env::var("ELECTRON_TRIFASE_ESEMPIO")
                    .ok()
                    .and_then(|v| v.parse::<usize>().ok())
                {
                    app.power.update(power::three_example(n));
                }
                app.power.update(power::correct_three(rifasa));
            } else {
                app.power.update(power::correct_single(rifasa));
            }
        }
        if app.workspace.transmission() {
            app.tx_last = app.workspace;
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

    fn theme(&self) -> Theme {
        theme::theme(self.prefs.dark)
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
                Key::Character("n") if modifiers.command() => Some(Message::New),
                Key::Character("f") if modifiers.command() => Some(Message::FocusSearch),
                Key::Character("?") | Key::Named(Named::F1) => {
                    Some(Message::ShowOverlay(Some(Overlay::Shortcuts)))
                }
                Key::Character("i") => Some(Message::ToggleCurrents),
                Key::Named(Named::Space) => Some(Message::ToggleSwitch),
                Key::Character("r") => Some(Message::Rotate),
                Key::Character("w") => Some(Message::SelectTool(Tool::Wire)),
                Key::Character("p") => Some(Message::SelectTool(Tool::Probe)),
                Key::Character("v") => Some(Message::SelectTool(Tool::Select)),
                Key::Named(Named::Delete | Named::Backspace) => Some(Message::Delete),
                Key::Named(Named::Escape) => Some(Message::Cancel),
                _ => None,
            }
        });
        let plc = if self.workspace == Workspace::Plc && self.plc.running() {
            iced::time::every(std::time::Duration::from_millis(plc::TICK_MS))
                .map(|_| Message::Plc(plc::Msg::Tick))
        } else {
            Subscription::none()
        };
        Subscription::batch([keys, tick, plc])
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
        self.schematic.connection_counts()
    }

    /// La corrente che entra dal primo terminale di un componente (per un diodo, quella
    /// diretta dall'anodo al catodo), nel punto di lavoro.
    pub fn component_current(&self, id: ComponentId) -> Option<f64> {
        let (n, op) = self.dc_ok()?;
        let idx = n.elements.iter().position(|e| e.component == id)?;
        op.terminal_currents.get(idx)?.first().copied()
    }

    /// La tensione tra il primo e il secondo terminale di un componente.
    pub fn component_voltage(&self, id: ComponentId) -> Option<f64> {
        let (n, op) = self.dc_ok()?;
        let e = n.elements.iter().find(|e| e.component == id)?;
        Some(op.voltage(e.nodes[0]) - op.voltage(*e.nodes.get(1)?))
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
            ComponentKind::Ammeter => format!("{}\nI = {}", e.name, fa(i[0])),
            ComponentKind::Voltmeter => format!("{}\nV = {}", e.name, fv(v(0) - v(1))),
            ComponentKind::Switch { closed } => format!(
                "{} · {}\nV = {}\nI = {}",
                e.name,
                if *closed { "chiuso" } else { "aperto" },
                fv(v(0) - v(1)),
                fa(i[0])
            ),
            ComponentKind::Lamp { power, .. } => {
                let p = (v(0) - v(1)) * i[0];
                format!(
                    "{} · {:.0}% della potenza nominale\nV = {}\nI = {}\nP = {}",
                    e.name,
                    100.0 * p / power,
                    fv(v(0) - v(1)),
                    fa(i[0]),
                    fw(p)
                )
            }
            ComponentKind::Potentiometer { .. } => format!(
                "{}\nV(A–cursore) = {}\nV(cursore–B) = {}\nV cursore = {}\nI(A) = {}\nI(B) = {}",
                e.name,
                fv(v(0) - v(1)),
                fv(v(1) - v(2)),
                fv(v(1)),
                fa(i[0]),
                fa(i[2])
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

    /// La scheda di teoria dello strumento aperto, fuori dallo schema.
    fn context_sheet(&self) -> Option<&'static str> {
        match self.workspace {
            Workspace::Schema => None,
            Workspace::Dsp => Some(self.dsp.sheet()),
            Workspace::Guide => Some(self.guide.sheet()),
            Workspace::Lines => Some(self.lines.sheet()),
            Workspace::Fiber => Some(self.fiber.sheet()),
            w => area_sheets(w).first().copied(),
        }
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
        // Le azioni della finestra di benvenuto la chiudono.
        if matches!(
            message,
            Message::New
                | Message::LoadExample(_)
                | Message::InsertTemplate(_)
                | Message::ShowLeftTab(_)
        ) {
            self.overlay = None;
        }
        // Fuori dallo schema le sue scorciatoie non devono toccarlo di nascosto.
        if self.workspace != Workspace::Schema
            && matches!(
                message,
                Message::SelectTool(_)
                    | Message::Rotate
                    | Message::Delete
                    | Message::Undo
                    | Message::Redo
                    | Message::ToggleSwitch
                    | Message::ToggleCurrents
                    | Message::FocusSearch
            )
        {
            return Task::none();
        }
        match message {
            Message::ShowWorkspace(w) => {
                self.workspace = w;
                if w.transmission() {
                    self.tx_last = w;
                }
                self.overlay = None;
                // La teoria aperta segue l'area: se la scheda non c'entra, si passa a
                // quella dello strumento aperto.
                if w != Workspace::Schema
                    && self.panel == Panel::Theory
                    && !area_sheets(w).contains(&self.sheet_id)
                {
                    match self.context_sheet() {
                        Some(id) => self.set_sheet(id),
                        None => self.panel = Panel::Properties,
                    }
                }
            }
            Message::Rf(m) => return self.rf.update(m),
            Message::Power(m) => self.power.update(m),
            Message::Plant(m) => self.plant.update(m),
            Message::Industry(m) => return self.industry.update(m),
            Message::Guide(m) => {
                let before = self.guide.sheet();
                let task = self.guide.update(m);
                if self.panel == Panel::Theory && self.guide.sheet() != before {
                    self.set_sheet(self.guide.sheet());
                }
                return task;
            }
            Message::Lines(m) => self.lines.update(m),
            Message::Fiber(m) => self.fiber.update(m),
            Message::Install(m) => return self.install.update(m),
            Message::Plc(m) => return self.plc.update(m),
            Message::Dsp(m) => {
                let before = self.dsp.sheet();
                let t = self.dsp.update(m);
                if self.panel == Panel::Theory && self.dsp.sheet() != before {
                    self.set_sheet(self.dsp.sheet());
                }
                return t;
            }
            Message::DspFromScope => {
                let (time, traces) = self.scope_traces();
                let tr: Vec<(String, Vec<f64>)> =
                    traces.into_iter().map(|t| (t.label, t.values)).collect();
                let r = dsp::from_scope(time, &tr);
                self.dsp.import(r);
                self.workspace = Workspace::Dsp;
                self.overlay = None;
            }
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
                            let is_switch = self
                                .schematic
                                .component(id)
                                .is_some_and(|c| matches!(c.kind, ComponentKind::Switch { .. }));
                            self.press_toggle =
                                (is_switch && self.selected == Some(id)).then_some(id);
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
                let moved = self.moved;
                if self.dragging.take().is_some() && moved {
                    self.changed();
                }
                if let Some(id) = self.press_toggle.take() {
                    if !moved && self.selected == Some(id) {
                        // Il doppio clic non deve scattare dopo una commutazione.
                        self.last_click = None;
                        return self.update(Message::ToggleSwitch);
                    }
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
                if self.overlay.is_some() {
                    self.overlay = None;
                } else if self.dialog.is_some() {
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
            Message::ExportChart(job) => return export::ask_path(job),
            Message::ChartExportedTo(job, Some(path)) => {
                self.status = Some(export::save_chart(&job, &path, &self.theme()));
            }
            Message::ChartExportedTo(_, None) => {}
            Message::Sheet(m) => export::dialog::update(&mut self.schematic.title_block, m),
            Message::OpenSheetDialog => {
                let tb = &mut self.schematic.title_block;
                if tb.date.is_empty() {
                    tb.date = export::dialog::today();
                }
                if tb.title.is_empty() {
                    if let Some(stem) = self.file.as_ref().and_then(|p| p.file_stem()) {
                        tb.title = stem.to_string_lossy().into_owned();
                    }
                }
                self.overlay = Some(Overlay::Sheet);
            }
            Message::ExportSheetPdf => {
                let name = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "schema".into());
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter("Documento PDF", &["pdf"])
                            .set_file_name(format!("{name}.pdf"))
                            .save_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::SheetPdfTo,
                );
            }
            Message::SheetPdfTo(Some(mut path)) => {
                if path.extension().is_none() {
                    path.set_extension("pdf");
                }
                self.status = Some(
                    match export::schematic::pdf(&self.schematic)
                        .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
                    {
                        Ok(()) => {
                            self.overlay = None;
                            format!("Schema in PDF salvato in {}", path.display())
                        }
                        Err(e) => e,
                    },
                );
            }
            Message::SheetPdfTo(None) => {}
            Message::ExportDocsPdf => {
                let name = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "progetto".into());
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter("Documento PDF", &["pdf"])
                            .set_file_name(format!("{name}-documentazione.pdf"))
                            .save_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::DocsPdfTo,
                );
            }
            Message::DocsPdfTo(Some(mut path)) => {
                if path.extension().is_none() {
                    path.set_extension("pdf");
                }
                let file = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned());
                self.status = Some(
                    match export::report::pdf(&self.schematic, self.figures(), file.as_deref())
                        .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()))
                    {
                        Ok(()) => {
                            self.overlay = None;
                            format!("Documentazione salvata in {}", path.display())
                        }
                        Err(e) => e,
                    },
                );
            }
            Message::DocsPdfTo(None) => {}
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
                self.show_instruments = true;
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
            Message::ShowPanel(p) => {
                self.panel = p;
                // Aprendo la teoria fuori dallo schema si mostra quella dello strumento.
                if p == Panel::Theory
                    && self.workspace != Workspace::Schema
                    && (self.workspace == Workspace::Dsp
                        || !area_sheets(self.workspace).contains(&self.sheet_id))
                {
                    if let Some(id) = self.context_sheet() {
                        self.set_sheet(id);
                    }
                }
            }
            Message::ShowSheet(id) => {
                self.set_sheet(id);
                self.panel = Panel::Theory;
            }
            Message::Link(_) => {}
            Message::ToggleTheme => {
                self.prefs.dark = !self.prefs.dark;
                self.prefs.save();
            }
            Message::ShowLeftTab(t) => self.left_tab = t,
            Message::Search(q) => {
                self.search = q;
                self.left_tab = LeftTab::Parts;
            }
            Message::FocusSearch => {
                self.left_tab = LeftTab::Parts;
                return iced::widget::operation::focus(SEARCH_FIELD)
                    .chain(iced::widget::operation::select_all(SEARCH_FIELD));
            }
            Message::SearchSubmit => {
                if let Some(kind) = self
                    .palette_matches()
                    .into_iter()
                    .flat_map(|(_, k)| k)
                    .next()
                {
                    self.tool = Tool::Place(kind);
                    self.place_rotation = Rotation::R0;
                    self.wire_start = None;
                }
            }
            Message::ToggleGroup(g) => {
                if !self.collapsed.remove(g) {
                    self.collapsed.insert(g);
                }
            }
            Message::ShowOverlay(o) => self.overlay = o,
            Message::WelcomeOnStart(on) => {
                self.prefs.welcome = on;
                self.prefs.save();
            }
            Message::ToggleInstruments => self.show_instruments = !self.show_instruments,
            Message::ToggleSwitch => {
                let toggled = self
                    .selected
                    .and_then(|id| self.schematic.component_mut(id))
                    .and_then(|c| match &mut c.kind {
                        ComponentKind::Switch { closed } => {
                            *closed = !*closed;
                            Some(*closed)
                        }
                        _ => None,
                    });
                if let Some(closed) = toggled {
                    self.changed();
                    self.status = Some(if closed {
                        "Interruttore chiuso".into()
                    } else {
                        "Interruttore aperto".into()
                    });
                }
            }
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
        if self.workspace != Workspace::Schema {
            return self.view_rf();
        }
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
            widgets::hrule(),
            self.view_instruments(),
        ];
        let vline = || {
            container(space())
                .width(1)
                .height(Length::Fill)
                .style(theme::divider)
        };
        let main: Element<'_, Message> = column![
            self.view_top_bar(),
            widgets::hrule(),
            row![
                self.view_left(),
                vline(),
                center.width(Length::Fill),
                vline(),
                right
            ]
            .height(Length::Fill),
            widgets::hrule(),
            self.view_status_bar(),
        ]
        .into();
        let overlay = match self.overlay {
            Some(Overlay::Welcome) => Some(help::welcome(self.prefs.welcome)),
            Some(Overlay::Shortcuts) => Some(help::shortcuts()),
            Some(Overlay::Sheet) => Some(help::modal(
                export::dialog::view(
                    &self.schematic.title_block,
                    export::schematic::sheet_count(&self.schematic),
                ),
                Message::ShowOverlay(None),
            )),
            None => self.view_dialog(),
        };
        match overlay {
            Some(o) => iced::widget::stack![main, o].into(),
            None => main,
        }
    }

    /// Le aree di progetto (RF ed elettrotecnica): campi a sinistra, grafici al centro e
    /// risultati a destra.
    fn view_rf(&self) -> Element<'_, Message> {
        let (left, center, results) = if self.workspace == Workspace::Plc {
            (
                self.plc.view_left(),
                self.plc.view_center(),
                self.plc.view_results(),
            )
        } else if self.workspace == Workspace::Install {
            (
                self.install.view_left(),
                self.install.view_center(),
                self.install.view_results(),
            )
        } else if self.workspace == Workspace::Dsp {
            (
                self.dsp.view_left(),
                self.dsp.view_center(),
                self.dsp.view_results(),
            )
        } else if self.workspace == Workspace::Guide {
            (
                self.guide.view_left(),
                self.guide.view_center(),
                self.guide.view_results(),
            )
        } else if self.workspace == Workspace::Lines {
            (
                self.lines.view_left(),
                self.lines.view_center(),
                self.lines.view_results(),
            )
        } else if self.workspace == Workspace::Fiber {
            (
                self.fiber.view_left(),
                self.fiber.view_center(),
                self.fiber.view_results(),
            )
        } else if self.workspace == Workspace::Industry {
            (
                self.industry.view_left(),
                self.industry.view_center(),
                self.industry.view_results(),
            )
        } else if self.workspace == Workspace::Plant {
            (
                self.plant.view_left(),
                self.plant.view_center(),
                self.plant.view_results(),
            )
        } else if self.workspace == Workspace::Power {
            (
                self.power.view_left(),
                self.power.view_center(),
                self.power.view_results(),
            )
        } else {
            (
                self.rf.view_left(),
                self.rf.view_center(),
                self.rf.view_results(),
            )
        };
        let right = match self.panel {
            Panel::Properties => self.right_panel(results),
            Panel::Theory => self.view_theory(),
        };
        let vline = || {
            container(space())
                .width(1)
                .height(Length::Fill)
                .style(theme::divider)
        };
        let tx_bar: Element<'_, Message> = if self.workspace.transmission() {
            column![self.view_tx_bar(), widgets::hrule()].into()
        } else {
            space().height(0).into()
        };
        let main: Element<'_, Message> = column![
            self.view_top_bar(),
            widgets::hrule(),
            tx_bar,
            row![
                left,
                vline(),
                container(center)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(theme::panel),
                vline(),
                right
            ]
            .height(Length::Fill),
            widgets::hrule(),
            self.view_status_bar(),
        ]
        .into();
        match self.overlay {
            Some(Overlay::Welcome) => {
                iced::widget::stack![main, help::welcome(self.prefs.welcome)].into()
            }
            Some(Overlay::Shortcuts) => iced::widget::stack![main, help::shortcuts()].into(),
            _ => main,
        }
    }

    /// La barra delle sezioni di "Trasmissione": dalla teoria e dagli strumenti RF al
    /// progetto guidato del collegamento.
    fn view_tx_bar(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, sub: &'static str, glyph, w: Workspace| {
            let active = self.workspace == w;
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
                    text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM),
                    text(sub).size(theme::TEXT_XS).style(theme::text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([4, 10])
            .style(theme::tab(active))
            .on_press(Message::ShowWorkspace(w))
        };
        container(
            row![
                text("TRASMISSIONE")
                    .size(theme::TEXT_XS)
                    .font(theme::SANS_SEMIBOLD)
                    .style(theme::text_muted),
                space::horizontal().width(theme::SPACE_MD),
                tab(
                    "RF e antenne",
                    "Smith · LNA · spettro · antenne",
                    icons::Glyph::Smith,
                    Workspace::Rf
                ),
                tab(
                    "Progetta un collegamento radio",
                    "dalle specifiche ai componenti",
                    icons::Glyph::Sparkle,
                    Workspace::Guide
                ),
                tab(
                    "Linee di trasmissione",
                    "coassiale · doppino · microstriscia",
                    icons::Glyph::Cable,
                    Workspace::Lines
                ),
                tab(
                    "Fibra ottica",
                    "monomodale · multimodale · SFP",
                    icons::Glyph::Fiber,
                    Workspace::Fiber
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([4, 12])
        .width(Length::Fill)
        .style(theme::toolbar)
        .into()
    }

    /// Il selettore tra lo schema e l'area RF.
    fn view_workspace_switch(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, glyph, w: Workspace| {
            // "Trasmissione" raccoglie più aree: è accesa su ognuna e riapre l'ultima.
            let (active, w) = if w.transmission() {
                (self.workspace.transmission(), self.tx_last)
            } else {
                (self.workspace == w, w)
            };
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
            .padding([4, 10])
            .style(theme::tab(active))
            .on_press(Message::ShowWorkspace(w))
        };
        container(
            row![
                tab("Schema", icons::Glyph::Wire, Workspace::Schema),
                tab("Trasmissione", icons::Glyph::Antenna, Workspace::Rf),
                tab("Elettrotecnica", icons::Glyph::Sine, Workspace::Power),
                tab("Impianti", icons::Glyph::Breaker, Workspace::Plant),
                tab("Schemi", icons::Glyph::Sheet, Workspace::Install),
                tab("Segnali", icons::Glyph::Wave, Workspace::Dsp),
                tab("PLC", icons::Glyph::Ladder, Workspace::Plc),
                tab("Industria e FV", icons::Glyph::Solar, Workspace::Industry),
            ]
            .spacing(2),
        )
        .padding(3)
        .style(|th: &Theme| {
            container::Style::default()
                .background(theme::tokens(th).panel)
                .border(
                    iced::border::rounded(theme::RADIUS_MD + 2.0)
                        .width(1)
                        .color(theme::tokens(th).border),
                )
        })
        .into()
    }

    fn view_top_bar(&self) -> Element<'_, Message> {
        use icons::Glyph as G;
        let tb = widgets::tool_button::<Message>;
        let tool = |g, title, key, detail, t: Tool| {
            tb(
                g,
                title,
                Some(key),
                Some(detail),
                Some(Message::SelectTool(t)),
                self.tool == t,
            )
        };
        let has_selection =
            self.selected.is_some() || !self.multi.is_empty() || self.selected_wire.is_some();
        let logo = row![
            icons::icon(G::Chip, 20.0, icons::Tone::Accent),
            text("ElectrON").size(16).font(theme::SANS_SEMIBOLD),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let group = |items: Vec<Element<'static, Message>>| {
            iced::widget::Row::from_vec(items)
                .spacing(2)
                .align_y(Alignment::Center)
        };
        let file = group(vec![
            tb(
                G::New,
                "Nuovo schema",
                Some("Ctrl N"),
                None,
                Some(Message::New),
                false,
            ),
            tb(
                G::Open,
                "Apri…",
                Some("Ctrl O"),
                None,
                Some(Message::Open),
                false,
            ),
            tb(
                G::Save,
                "Salva",
                Some("Ctrl S"),
                None,
                Some(Message::Save),
                false,
            ),
            tb(
                G::Layers,
                "Distinta materiali",
                None,
                Some("Esporta l'elenco dei componenti da comprare (CSV)."),
                Some(Message::Export(ExportKind::Bom)),
                false,
            ),
            tb(
                G::Sheet,
                "Esporta in PDF",
                None,
                Some("Lo schema su foglio A4/A3 con cornice e cartiglio."),
                Some(Message::OpenSheetDialog),
                false,
            ),
            tb(
                G::Export,
                "Esporta per KiCad",
                None,
                Some("Netlist con le impronte, da importare nell'editor PCB."),
                Some(Message::Export(ExportKind::Kicad)),
                false,
            ),
        ]);
        let edit = group(vec![
            tb(
                G::Undo,
                "Annulla",
                Some("Ctrl Z"),
                None,
                self.history.can_undo().then_some(Message::Undo),
                false,
            ),
            tb(
                G::Redo,
                "Ripeti",
                Some("Ctrl ⇧ Z"),
                None,
                self.history.can_redo().then_some(Message::Redo),
                false,
            ),
        ]);
        let tools = group(vec![
            tool(
                G::Select,
                "Seleziona",
                "V",
                "Clic per scegliere, trascina per spostare, doppio clic per i valori.",
                Tool::Select,
            ),
            tool(
                G::Wire,
                "Filo",
                "W",
                "Clic sul punto di partenza e poi sui punti successivi.",
                Tool::Wire,
            ),
            tool(
                G::Probe,
                "Sonda dell'oscilloscopio",
                "P",
                "Clic su un filo: fino a due canali.",
                Tool::Probe,
            ),
        ]);
        let arrange = group(vec![
            tb(
                G::Rotate,
                "Ruota",
                Some("R"),
                Some("Ruota di 90° il componente selezionato o quello da posizionare."),
                (self.selected.is_some() || matches!(self.tool, Tool::Place(_)))
                    .then_some(Message::Rotate),
                false,
            ),
            tb(
                G::Delete,
                "Elimina",
                Some("Canc"),
                None,
                has_selection.then_some(Message::Delete),
                false,
            ),
        ]);
        let currents = (self.workspace == Workspace::Schema).then(|| {
            tb(
                G::Currents,
                "Correnti animate",
                Some("I"),
                Some("I puntini scorrono nel verso della corrente convenzionale."),
                Some(Message::ToggleCurrents),
                self.show_currents,
            )
        });
        let view = group(
            currents
                .into_iter()
                .chain(vec![
                    tb(
                        if self.prefs.dark { G::Sun } else { G::Moon },
                        if self.prefs.dark {
                            "Tema chiaro"
                        } else {
                            "Tema scuro"
                        },
                        None,
                        None,
                        Some(Message::ToggleTheme),
                        false,
                    ),
                    tb(
                        G::Keyboard,
                        "Scorciatoie da tastiera",
                        Some("F1"),
                        None,
                        Some(Message::ShowOverlay(Some(Overlay::Shortcuts))),
                        false,
                    ),
                    tb(
                        G::Help,
                        "Guida rapida",
                        None,
                        Some("Come si usa ElectrON in quattro passi."),
                        Some(Message::ShowOverlay(Some(Overlay::Welcome))),
                        false,
                    ),
                ])
                .collect(),
        );
        let file_name = self
            .file
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Schema senza nome".into());
        let bar = if self.workspace != Workspace::Schema {
            row![
                logo,
                space::horizontal().width(theme::SPACE_LG),
                self.view_workspace_switch(),
                space::horizontal(),
                text(match (self.workspace, self.power.tool()) {
                    (Workspace::Install, _) => "Schemi · quadro e schema unifilare",
                    (Workspace::Plc, _) => "PLC · linguaggio a contatti e simulazione",
                    (Workspace::Industry, _) => self.industry.tool().title(),
                    (Workspace::Guide, _) => self.guide.title(),
                    (Workspace::Lines, _) => self.lines.title(),
                    (Workspace::Fiber, _) => self.fiber.title(),
                    (Workspace::Dsp, _) => self.dsp.title(),
                    (Workspace::Plant, _) => match self.plant.tool() {
                        plant::PlantTool::Protections => "Impianti · protezioni e selettività",
                        plant::PlantTool::Line => "Impianti · dimensionamento delle linee",
                        plant::PlantTool::Rcd => "Impianti · differenziale e terra",
                    },
                    (Workspace::Power, power::PowerTool::Single) => {
                        "Elettrotecnica · monofase, potenze e rifasamento"
                    }
                    (Workspace::Power, power::PowerTool::Three) => {
                        "Elettrotecnica · sistemi trifase"
                    }
                    (Workspace::Power, power::PowerTool::Transformer) => {
                        "Elettrotecnica · trasformatore"
                    }
                    (Workspace::Power, power::PowerTool::Motor) => {
                        "Elettrotecnica · motori"
                    }
                    _ => match self.rf.tool() {
                        rf::RfTool::Matching => "Trasmissione · RF · reti di adattamento",
                        rf::RfTool::Lna => "Trasmissione · RF · amplificatore a basso rumore",
                        rf::RfTool::Spectrum => "Trasmissione · RF · analisi spettrale",
                        rf::RfTool::Antenna => "Trasmissione · RF · antenne",
                    },
                })
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
                space::horizontal(),
                view,
            ]
        } else {
            row![
                logo,
                space::horizontal().width(theme::SPACE_LG),
                self.view_workspace_switch(),
                widgets::vrule(20.0),
                file,
                widgets::vrule(20.0),
                edit,
                widgets::vrule(20.0),
                tools,
                widgets::vrule(20.0),
                arrange,
                space::horizontal(),
                text(file_name)
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
                space::horizontal(),
                view,
            ]
        }
        .spacing(theme::SPACE_SM)
        .align_y(Alignment::Center);
        container(bar)
            .padding([6, 12])
            .width(Length::Fill)
            .style(theme::toolbar)
            .into()
    }

    /// Le voci della tavolozza che corrispondono alla ricerca, per gruppo.
    fn palette_matches(&self) -> Vec<(&'static str, Vec<PartKind>)> {
        let q = self.search.trim().to_lowercase();
        PartKind::groups()
            .into_iter()
            .map(|(g, items)| {
                let items = if q.is_empty() {
                    items
                } else {
                    items
                        .into_iter()
                        .filter(|k| {
                            let hay =
                                format!("{} {} {}", g, k.label(), k.subtitle()).to_lowercase();
                            q.split_whitespace().all(|w| hay.contains(w))
                        })
                        .collect()
                };
                (g, items)
            })
            .filter(|(_, items)| !items.is_empty())
            .collect()
    }

    fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, t: LeftTab| {
            button(
                text(label)
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM)
                    .width(Length::Fill)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(theme::tab(self.left_tab == t))
            .on_press(Message::ShowLeftTab(t))
        };
        let tabs = container(
            row![
                tab("Componenti", LeftTab::Parts),
                tab("Modelli", LeftTab::Templates),
                tab("Esempi", LeftTab::Examples),
            ]
            .spacing(2),
        )
        .padding(3)
        .style(|th: &Theme| {
            let t = theme::tokens(th);
            container::Style {
                background: Some(t.chrome.into()),
                border: iced::border::rounded(theme::RADIUS_MD + 2.0),
                ..container::Style::default()
            }
        });
        let body: Element<'_, Message> = match self.left_tab {
            LeftTab::Parts => self.view_parts(),
            LeftTab::Templates => self.view_templates(),
            LeftTab::Examples => self.view_examples(),
        };
        container(
            column![
                container(tabs).padding(iced::Padding {
                    top: 10.0,
                    right: 10.0,
                    bottom: 0.0,
                    left: 10.0
                }),
                body
            ]
            .spacing(8),
        )
        .width(264)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    fn view_parts(&self) -> Element<'_, Message> {
        let search = text_input("Cerca: 555, BC547, LED, regolatore…", &self.search)
            .id(SEARCH_FIELD)
            .on_input(Message::Search)
            .on_submit(Message::SearchSubmit)
            .padding([7, 10])
            .size(theme::TEXT_MD)
            .icon(text_input::Icon {
                font: theme::SANS,
                code_point: '⌕',
                size: Some(15.0.into()),
                spacing: 6.0,
                side: text_input::Side::Left,
            })
            .style(theme::input(true));
        let searching = !self.search.trim().is_empty();
        let mut list = Column::new().spacing(2).padding(iced::Padding {
            top: 0.0,
            right: 12.0,
            bottom: 12.0,
            left: 10.0,
        });
        let groups = self.palette_matches();
        if groups.is_empty() {
            list = list.push(
                container(
                    column![
                        text("Nessun componente trovato")
                            .size(theme::TEXT_MD)
                            .font(theme::SANS_MEDIUM),
                        text("Prova con la sigla (1N4148), la famiglia (MOSFET) o la funzione (Zener).")
                            .size(theme::TEXT_SM)
                            .style(theme::text_secondary),
                    ]
                    .spacing(4),
                )
                .padding([12, 4]),
            );
        }
        for (group, items) in groups {
            let open = searching || !self.collapsed.contains(group);
            let header = button(
                row![
                    icons::icon(
                        if open {
                            icons::Glyph::ChevronDown
                        } else {
                            icons::Glyph::ChevronRight
                        },
                        12.0,
                        icons::Tone::Muted
                    ),
                    widgets::section(group),
                    space::horizontal(),
                    text(items.len().to_string())
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 4])
            .style(theme::ghost)
            .on_press(Message::ToggleGroup(group));
            list = list.push(header);
            if !open {
                continue;
            }
            for kind in items {
                let active = self.tool == Tool::Place(kind);
                let item = button(
                    row![
                        container(widgets::thumb(kind.create(), active, 46.0, 30.0)).center_y(30),
                        column![
                            text(kind.label())
                                .size(theme::TEXT_MD)
                                .font(theme::SANS_MEDIUM)
                                .style(move |th: &Theme| text::Style {
                                    color: Some(if active {
                                        theme::tokens(th).accent
                                    } else {
                                        theme::tokens(th).text
                                    })
                                }),
                            text(kind.subtitle())
                                .size(theme::TEXT_XS)
                                .style(theme::text_muted)
                                .wrapping(text::Wrapping::WordOrGlyph),
                        ]
                        .spacing(1),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([5, 6])
                .style(theme::list_item(active))
                .on_press(Message::SelectTool(Tool::Place(kind)));
                list = list.push(item);
            }
            list = list.push(space::vertical().height(4));
        }
        column![
            container(search).padding([0, 10]),
            scrollable(list)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new().width(6).scroller_width(6),
                )),
        ]
        .spacing(8)
        .into()
    }

    /// Una voce di elenco con titolo e sottotitolo (modelli ed esempi).
    fn list_entry<'a>(
        glyph: icons::Glyph,
        title: &'a str,
        subtitle: String,
        on_press: Message,
    ) -> Element<'a, Message> {
        button(
            row![
                container(icons::icon(glyph, 16.0, icons::Tone::Normal))
                    .padding(6)
                    .style(theme::card),
                column![
                    text(title).size(theme::TEXT_MD).font(theme::SANS_MEDIUM),
                    text(subtitle).size(theme::TEXT_XS).style(theme::text_muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 6])
        .style(theme::list_item(false))
        .on_press(on_press)
        .into()
    }

    fn view_templates(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(2).padding(iced::Padding {
            top: 4.0,
            right: 12.0,
            bottom: 12.0,
            left: 10.0,
        });
        col = col.push(
            text("Blocchi pronti da aggiungere allo schema, con i valori già calcolati e la loro scheda di teoria.")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
        );
        col = col.push(space::vertical().height(6));
        for (i, t) in templates::TEMPLATES.iter().enumerate() {
            let subtitle = electron_learn::sheet(t.sheet)
                .map(|s| format!("Teoria: {}", s.title.to_lowercase()))
                .unwrap_or_default();
            col = col.push(Self::list_entry(
                icons::Glyph::Sparkle,
                t.title,
                subtitle,
                Message::InsertTemplate(i),
            ));
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn view_examples(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(2).padding(iced::Padding {
            top: 4.0,
            right: 12.0,
            bottom: 12.0,
            left: 10.0,
        });
        col = col.push(
            text("Circuiti completi da studiare: si aprono con le sonde già messe e il transitorio calcolato.")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
        );
        col = col.push(space::vertical().height(6));
        for (i, ex) in examples::EXAMPLES.iter().enumerate() {
            let n = (ex.build)().components.len();
            col = col.push(Self::list_entry(
                icons::Glyph::Book,
                ex.title,
                format!("{n} componenti · {} di simulazione", ex.t_stop),
                Message::LoadExample(i),
            ));
        }
        scrollable(col).height(Length::Fill).into()
    }

    fn view_banner(&self) -> Element<'_, Message> {
        let message = match &self.dc {
            Some(Err(e)) => Some(e.clone()),
            _ => None,
        };
        match message {
            Some(m) => container(
                container(
                    row![
                        icons::icon(icons::Glyph::Info, 16.0, icons::Tone::Danger),
                        column![
                            text("Il circuito non si può risolvere")
                                .size(theme::TEXT_MD)
                                .font(theme::SANS_SEMIBOLD),
                            text(m).size(theme::TEXT_SM).style(theme::text_secondary),
                        ]
                        .spacing(2),
                    ]
                    .spacing(10),
                )
                .padding([8, 12])
                .width(Length::Fill)
                .style(theme::alert),
            )
            .padding(8)
            .style(|th: &Theme| container::Style::default().background(theme::tokens(th).canvas))
            .into(),
            None => space().into(),
        }
    }

    /// La barra di stato in basso: cosa fa lo strumento attivo, lo stato della simulazione
    /// e l'ultimo messaggio.
    fn view_status_bar(&self) -> Element<'_, Message> {
        if self.workspace != Workspace::Schema {
            let power = self.workspace == Workspace::Power;
            let plant = self.workspace == Workspace::Plant;
            let install = self.workspace == Workspace::Install;
            let dsp = self.workspace == Workspace::Dsp;
            let plc = self.workspace == Workspace::Plc;
            let hint = match (power, self.power.tool()) {
                _ if self.workspace == Workspace::Industry => Some(self.industry.tool().hint()),
                _ if self.workspace == Workspace::Guide => Some(self.guide.hint()),
                _ if self.workspace == Workspace::Lines => Some(self.lines.hint()),
                _ if self.workspace == Workspace::Fiber => Some(self.fiber.hint()),
                _ if plc => Some(
                    "Tieni premuti i pulsanti a sinistra · clic su un contatto o una bobina per \
                     modificarlo · rotella per ingrandire, tasto destro per tutto il programma",
                ),
                _ if install => Some(
                    "Clic su una colonna per scegliere il circuito · rotella per ingrandire, \
                     trascina per spostare, tasto destro per il foglio intero · in rosso le \
                     verifiche non superate",
                ),
                _ if dsp => Some(self.dsp.hint()),
                _ if plant => Some(match self.plant.tool() {
                    plant::PlantTool::Protections => {
                        "Passa sopra il grafico per leggere i tempi · se le fasce non si \
                         toccano le protezioni sono selettive"
                    }
                    plant::PlantTool::Line => {
                        "Scegli un esempio o scrivi il carico · \"Scegli sezione e protezione\" \
                         trova la sezione più piccola che passa tutte le verifiche"
                    }
                    plant::PlantTool::Rcd => {
                        "Prova ad alzare RA: oltre 50 V / IΔn le masse possono restare in tensione"
                    }
                }),
                (true, power::PowerTool::Single) => Some(
                    "Passa sopra le punte delle frecce per leggere i fasori · aggiungi i \
                     carichi dal menu a sinistra",
                ),
                (true, power::PowerTool::Three) => Some(
                    "Togli la spunta a una fase per aprirla · senza neutro il centro stella \
                     del carico si sposta",
                ),
                (true, power::PowerTool::Transformer) => Some(
                    "Scegli un esempio o scrivi i dati delle prove · il diagramma di Kapp è \
                     riportato al secondario",
                ),
                (true, power::PowerTool::Motor) => Some(
                    "Il punto di lavoro è dove la coppia del motore incontra quella del carico",
                ),
                _ => None,
            };
            let bar = row![
                text(hint.unwrap_or(match self.rf.tool() {
                    rf::RfTool::Matching => {
                        "Clic sulla carta per spostare il carico · aggiungi elementi dal \
                         pannello di sinistra · ▲▼ passano al valore di commercio vicino"
                    }
                    rf::RfTool::Lna => {
                        "Clic sulla carta per scegliere Γs o ΓL a mano · le zone puntinate di \
                         rosso fanno oscillare l'amplificatore"
                    }
                    rf::RfTool::Antenna => {
                        "Il diagramma è in dB rispetto al massimo · \"Adattala nella carta di \
                         Smith\" porta l'impedenza nello strumento Smith"
                    }
                    rf::RfTool::Spectrum => {
                        "Passa sopra lo spettro per leggere le righe · i prodotti del 3° ordine \
                         sono in rosso"
                    }
                }))
                .size(theme::TEXT_XS)
                .style(theme::text_secondary),
                space::horizontal(),
                text(if plc {
                    "IEC 61131-3 · scansione simulata da 10 ms"
                } else if install {
                    "Simboli IEC 60617 · verifiche CEI 64-8 · fogli A3"
                } else if plant {
                    "Rete 230/400 V, cavi in rame, curve tipiche da catalogo"
                } else if power {
                    "Regime sinusoidale, generatore simmetrico e linee ideali"
                } else {
                    "Componenti ideali, senza perdite né parassiti"
                })
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            ]
            .spacing(theme::SPACE_MD)
            .align_y(Alignment::Center);
            return container(bar)
                .padding([5, 12])
                .width(Length::Fill)
                .style(theme::toolbar)
                .into();
        }
        let hint: String = match self.tool {
            Tool::Select => {
                "Clic per selezionare · trascina per spostare · doppio clic per i valori · \
                 trascina sul vuoto per un riquadro · tasto destro sposta la vista"
                    .into()
            }
            Tool::Wire if self.wire_start.is_some() => {
                "Clic per piegare o chiudere il filo · Esc per terminare".into()
            }
            Tool::Wire => "Clic sul punto di partenza del filo".into(),
            Tool::Probe => {
                "Clic su un filo o un terminale per una sonda (al massimo due) · clic sulla sonda per toglierla"
                    .into()
            }
            Tool::Place(kind) => format!(
                "Clic sul foglio per posizionare {} · R ruota · Esc torna alla selezione",
                kind.label()
            ),
        };
        let (dot, sim): (fn(&Theme) -> Color, String) = match &self.dc {
            None => (|th| theme::tokens(th).text_3, "Schema vuoto".into()),
            Some(Ok((_, op))) => (
                |th| theme::tokens(th).success,
                format!("Punto di lavoro calcolato ({} iterazioni)", op.iterations),
            ),
            Some(Err(_)) => (
                |th| theme::tokens(th).danger,
                "Errore nella simulazione".into(),
            ),
        };
        let led = container(space().width(7).height(7)).style(move |th: &Theme| {
            container::Style::default()
                .background(dot(th))
                .border(iced::border::rounded(4))
        });
        let n = self.schematic.components.len();
        let bar = row![
            text(hint).size(theme::TEXT_XS).style(theme::text_secondary),
            space::horizontal(),
            text(self.status.clone().unwrap_or_default())
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            widgets::vrule(12.0),
            text(format!(
                "{n} {}",
                if n == 1 { "componente" } else { "componenti" }
            ))
            .size(theme::TEXT_XS)
            .style(theme::text_secondary),
            widgets::vrule(12.0),
            row![
                led,
                text(sim).size(theme::TEXT_XS).style(theme::text_secondary)
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(theme::SPACE_MD)
        .align_y(Alignment::Center);
        container(bar)
            .padding([5, 12])
            .width(Length::Fill)
            .style(theme::toolbar)
            .into()
    }

    /// Le linguette del pannello di destra.
    fn view_right_tabs(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, glyph, p: Panel| {
            let active = self.panel == p;
            button(
                row![
                    icons::icon(
                        glyph,
                        14.0,
                        if active {
                            icons::Tone::Strong
                        } else {
                            icons::Tone::Normal
                        }
                    ),
                    text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(theme::tab(active))
            .on_press(Message::ShowPanel(p))
        };
        container(
            row![
                tab(
                    if self.workspace != Workspace::Schema {
                        "Risultati"
                    } else {
                        "Proprietà"
                    },
                    icons::Glyph::Info,
                    Panel::Properties,
                ),
                tab("Teoria", icons::Glyph::Book, Panel::Theory),
            ]
            .spacing(2),
        )
        .padding(3)
        .style(|th: &Theme| {
            container::Style::default()
                .background(theme::tokens(th).chrome)
                .border(iced::border::rounded(theme::RADIUS_MD + 2.0))
        })
        .into()
    }

    fn right_panel<'a>(&'a self, body: Element<'a, Message>) -> Element<'a, Message> {
        container(
            column![
                container(self.view_right_tabs()).padding(iced::Padding {
                    top: 10.0,
                    right: 10.0,
                    bottom: 0.0,
                    left: 10.0
                }),
                body
            ]
            .spacing(6),
        )
        .width(320)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    fn view_properties(&self) -> Element<'_, Message> {
        let mut col = Column::new()
            .spacing(theme::SPACE_MD)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            });
        let selected = self.selected.and_then(|id| self.schematic.component(id));
        if !self.multi.is_empty() || !self.multi_wires.is_empty() {
            let (nc, nw) = (self.multi.len(), self.multi_wires.len());
            let count = |n: usize, one: &str, many: &str| {
                format!("{n} {}", if n == 1 { one } else { many })
            };
            col = col.push(
                text("Selezione multipla")
                    .size(theme::TEXT_LG)
                    .font(theme::SANS_SEMIBOLD),
            );
            col = col.push(
                text(format!(
                    "{} e {} selezionati.",
                    count(nc, "componente", "componenti"),
                    count(nw, "filo", "fili")
                ))
                .size(theme::TEXT_MD)
                .style(theme::text_secondary),
            );
            col = col.push(widgets::labeled_button(
                icons::Glyph::Delete,
                "Elimina la selezione",
                icons::Tone::Danger,
                Some(Message::Delete),
                theme::danger,
            ));
            col = col.push(
                row![
                    widgets::keycap("Canc"),
                    text("elimina")
                        .size(theme::TEXT_SM)
                        .style(theme::text_muted),
                    widgets::keycap("Esc"),
                    text("annulla la selezione")
                        .size(theme::TEXT_SM)
                        .style(theme::text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
            return self.right_panel(scrollable(col).height(Length::Fill).into());
        }
        match selected {
            None => {
                col = col.push(
                    container(
                        column![
                            icons::icon(icons::Glyph::Select, 22.0, icons::Tone::Muted),
                            text("Nessun componente selezionato")
                                .size(theme::TEXT_MD)
                                .font(theme::SANS_SEMIBOLD),
                            text(
                                "Fai clic su un componente per vederne i valori e le misure. \
                                 Passa con il mouse su un filo per leggerne la tensione.",
                            )
                            .size(theme::TEXT_SM)
                            .style(theme::text_secondary)
                            .align_x(Alignment::Center),
                        ]
                        .spacing(8)
                        .align_x(Alignment::Center),
                    )
                    .padding([24, 12])
                    .width(Length::Fill)
                    .style(theme::card),
                );
                col = col.push(widgets::section("Per iniziare"));
                let tip_row = |k: &'static str, what: &'static str| {
                    row![
                        container(widgets::keycap(k)).width(58),
                        text(what).size(theme::TEXT_SM).style(theme::text_secondary)
                    ]
                    .align_y(Alignment::Center)
                };
                col = col.push(
                    column![
                        tip_row("Ctrl F", "cerca un componente"),
                        tip_row("W", "disegna un filo"),
                        tip_row("P", "metti una sonda"),
                        tip_row("R", "ruota"),
                        tip_row("F1", "tutte le scorciatoie"),
                    ]
                    .spacing(8),
                );
            }
            Some(c) => {
                let header = row![
                    container(widgets::thumb(c.kind.clone(), false, 52.0, 36.0))
                        .padding(6)
                        .style(theme::card),
                    column![
                        text(&c.name).size(18).font(theme::SANS_SEMIBOLD),
                        text(c.kind.display_name())
                            .size(theme::TEXT_SM)
                            .style(theme::text_secondary),
                    ]
                    .spacing(2),
                ]
                .spacing(12)
                .align_y(Alignment::Center);
                col = col.push(header);
                col = col.push(widgets::hrule());
                col = col.push(self.view_parameters(c, false));
                if let Some(reading) = self.component_reading(c.id) {
                    // La prima riga ripete il nome: si tiene solo lo stato, se c'è.
                    let mut lines = reading.lines();
                    let first = lines.next().unwrap_or_default();
                    let state = first.split_once(" · ").map(|(_, s)| s.to_string());
                    let body: Vec<String> = lines.map(str::to_string).collect();
                    col = col.push(widgets::section("Misure · punto di lavoro DC"));
                    let mut card = Column::new().spacing(4);
                    if let Some(s) = state {
                        card = card.push(
                            text(s)
                                .size(theme::TEXT_SM)
                                .font(theme::SANS_MEDIUM)
                                .style(theme::text_accent),
                        );
                    }
                    for line in body {
                        match line.split_once(" = ") {
                            Some((k, v)) => {
                                card = card.push(row![
                                    text(k.to_string())
                                        .size(theme::TEXT_SM)
                                        .style(theme::text_secondary),
                                    space::horizontal(),
                                    text(v.to_string()).size(theme::TEXT_MD).font(theme::MONO),
                                ]);
                            }
                            None => {
                                card = card.push(
                                    text(line).size(theme::TEXT_SM).style(theme::text_secondary),
                                );
                            }
                        }
                    }
                    col = col.push(
                        container(card)
                            .padding([10, 12])
                            .width(Length::Fill)
                            .style(theme::card),
                    );
                }
                col = col.push(
                    row![
                        widgets::labeled_button(
                            icons::Glyph::Rotate,
                            "Ruota",
                            icons::Tone::Normal,
                            Some(Message::Rotate),
                            theme::secondary
                        ),
                        widgets::labeled_button(
                            icons::Glyph::Delete,
                            "Elimina",
                            icons::Tone::Danger,
                            Some(Message::Delete),
                            theme::danger
                        ),
                    ]
                    .spacing(8),
                );
                col = col.push(
                    widgets::labeled_button(
                        icons::Glyph::Book,
                        "Come funziona",
                        icons::Tone::Accent,
                        Some(Message::ShowSheet(parts::sheet_for(&c.kind))),
                        theme::ghost,
                    )
                    .width(Length::Fill),
                );
            }
        }
        self.right_panel(scrollable(col).height(Length::Fill).into())
    }

    /// Il modello di catalogo (o la forma d'onda) e i campi numerici di un componente,
    /// usati sia nel pannello Proprietà sia nella finestrella del doppio clic.
    fn view_parameters<'a>(
        &'a self,
        c: &'a electron_core::Component,
        in_dialog: bool,
    ) -> Element<'a, Message> {
        let label = |s: String| text(s).size(theme::TEXT_SM).style(theme::text_secondary);
        let mut col = Column::new().spacing(6);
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
                col = col.push(label("Componente di catalogo".into()));
                col = col.push(
                    pick_list(options, current, Message::PartChosen)
                        .width(Length::Fill)
                        .padding([6, 10])
                        .text_size(theme::TEXT_MD),
                );
                col = col.push(
                    text(description)
                        .size(theme::TEXT_SM)
                        .style(theme::text_muted),
                );
                col = col.push(space::vertical().height(4));
            }
            ComponentKind::Switch { closed } => {
                col = col.push(label("Stato".into()));
                col = col.push(
                    widgets::labeled_button(
                        icons::Glyph::Rotate,
                        if *closed {
                            "Chiuso: fai clic per aprire"
                        } else {
                            "Aperto: fai clic per chiudere"
                        },
                        icons::Tone::Accent,
                        Some(Message::ToggleSwitch),
                        theme::secondary,
                    )
                    .width(Length::Fill),
                );
                col = col.push(
                    text("Anche Spazio, o un clic sul simbolo quando è già selezionato.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
            }
            ComponentKind::VoltageSource { waveform }
            | ComponentKind::CurrentSource { waveform } => {
                col = col.push(label("Forma d'onda".into()));
                col = col.push(
                    pick_list(
                        WaveKind::ALL,
                        Some(WaveKind::of(waveform)),
                        Message::WaveChosen,
                    )
                    .width(Length::Fill)
                    .padding([6, 10])
                    .text_size(theme::TEXT_MD),
                );
                col = col.push(space::vertical().height(4));
            }
            _ => {}
        }
        for (i, f) in parts::fields(&c.kind).iter().enumerate() {
            let value = self.field_inputs.get(i).cloned().unwrap_or_default();
            let valid = parse_si(&value).is_some();
            col = col.push(
                row![
                    label(f.label.to_string()),
                    space::horizontal(),
                    text(f.unit).size(theme::TEXT_XS).style(theme::text_muted)
                ]
                .align_y(Alignment::Center),
            );
            let mut input = text_input("valore, es. 4k7", &value)
                .on_input(move |s| Message::FieldChanged(i, s))
                .padding([6, 10])
                .size(theme::TEXT_MD)
                .font(theme::MONO)
                .style(theme::input(valid));
            if in_dialog && i == 0 {
                input = input.id(DIALOG_FIELD).on_submit(Message::CloseDialog);
            }
            if matches!(f.unit, "Ω" | "F" | "H") {
                let step = |glyph, up: bool, title| {
                    widgets::tip(
                        button(icons::icon(glyph, 14.0, icons::Tone::Normal))
                            .style(theme::secondary)
                            .padding([7, 7])
                            .on_press(Message::StepField(i, up)),
                        title,
                        None,
                        None,
                        iced::widget::tooltip::Position::Top,
                    )
                };
                col = col.push(
                    row![
                        input,
                        step(icons::Glyph::ChevronDown, false, "Valore E12 precedente"),
                        step(icons::Glyph::ChevronUp, true, "Valore E12 successivo"),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                );
            } else {
                col = col.push(input);
            }
            if !valid {
                col = col.push(
                    text("Scrivi un numero, anche con i prefissi: 4k7, 100n, 2.2u, 1M.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_danger),
                );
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
        let mut col = Column::new().spacing(14).padding(20).width(360);
        col = col.push(
            row![
                container(widgets::thumb(c.kind.clone(), false, 44.0, 30.0))
                    .padding(5)
                    .style(theme::card),
                column![
                    text(&c.name)
                        .size(theme::TEXT_LG)
                        .font(theme::SANS_SEMIBOLD),
                    text(c.kind.display_name())
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary),
                ]
                .spacing(2),
                space::horizontal(),
                button(icons::icon(icons::Glyph::Close, 16.0, icons::Tone::Normal))
                    .padding(6)
                    .style(theme::icon_button)
                    .on_press(Message::CloseDialog),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
        col = col.push(self.view_parameters(c, true));
        col = col.push(
            text(if has_fields {
                "Le modifiche si applicano mentre scrivi. Le frecce passano al valore E12 \
                 vicino. Invio o Esc chiudono."
            } else {
                "Questo componente non ha valori da impostare. Esc chiude."
            })
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(
            row![
                widgets::labeled_button(
                    icons::Glyph::Rotate,
                    "Ruota",
                    icons::Tone::Normal,
                    Some(Message::Rotate),
                    theme::secondary
                ),
                widgets::labeled_button(
                    icons::Glyph::Delete,
                    "Elimina",
                    icons::Tone::Danger,
                    Some(Message::Delete),
                    theme::danger
                ),
                space::horizontal(),
                button(text("Fatto").size(theme::TEXT_MD).font(theme::SANS_MEDIUM))
                    .padding([6, 16])
                    .style(theme::primary)
                    .on_press(Message::CloseDialog),
            ]
            .spacing(8),
        );
        Some(help::modal(col.into(), Message::CloseDialog))
    }

    fn view_theory(&self) -> Element<'_, Message> {
        #[derive(Debug, Clone, PartialEq, Eq)]
        struct SheetChoice(&'static str, &'static str);
        impl std::fmt::Display for SheetChoice {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.1)
            }
        }
        let options: Vec<SheetChoice> = electron_learn::SHEETS
            .iter()
            .map(|s| SheetChoice(s.id, s.title))
            .collect();
        let current = options.iter().find(|o| o.0 == self.sheet_id).cloned();
        let picker = pick_list(options, current, |c: SheetChoice| Message::ShowSheet(c.0))
            .width(Length::Fill)
            .padding([6, 10])
            .text_size(theme::TEXT_MD);
        let settings = markdown::Settings::with_text_size(14, markdown::Style::from(&self.theme()));
        let body = markdown::view(&self.sheet_items, settings).map(Message::Link);
        let col = column![
            container(picker).padding([0, 14]),
            scrollable(container(body).padding(iced::Padding {
                top: 4.0,
                right: 18.0,
                bottom: 18.0,
                left: 14.0
            }))
            .height(Length::Fill),
        ]
        .spacing(8)
        .padding(iced::Padding {
            top: 6.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });
        self.right_panel(col.into())
    }

    fn view_instruments(&self) -> Element<'_, Message> {
        let mut tabs = row![].spacing(2).align_y(Alignment::Center);
        tabs = tabs.push(widgets::section("Strumenti"));
        tabs = tabs.push(space::horizontal().width(8));
        for i in Instrument::ALL {
            let active = self.show_instruments && self.instrument == i;
            tabs = tabs.push(
                button(
                    text(i.label())
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM),
                )
                .padding([4, 12])
                .style(theme::tab(active))
                .on_press(Message::ShowInstrument(i)),
            );
        }
        let sheet = match self.instrument {
            Instrument::Scope => "generatori",
            Instrument::Fft => "fft",
            Instrument::Bode => "bode",
            Instrument::Sweep => "sweep",
        };
        tabs = tabs
            .push(space::horizontal())
            .push(widgets::labeled_button(
                icons::Glyph::Book,
                "Come si legge",
                icons::Tone::Normal,
                Some(Message::ShowSheet(sheet)),
                theme::ghost,
            ))
            .push(widgets::tool_button(
                if self.show_instruments {
                    icons::Glyph::ChevronDown
                } else {
                    icons::Glyph::ChevronRight
                },
                if self.show_instruments {
                    "Nascondi gli strumenti"
                } else {
                    "Mostra gli strumenti"
                },
                None,
                Some("Più spazio per lo schema."),
                Some(Message::ToggleInstruments),
                false,
            ));
        let mut col = column![tabs].spacing(8);
        if self.show_instruments {
            col = col.push(match self.instrument {
                Instrument::Scope => self.view_scope(),
                Instrument::Fft => self.view_fft(),
                Instrument::Bode => self.view_bode(),
                Instrument::Sweep => self.view_sweep(),
            });
        }
        container(col)
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::panel)
            .into()
    }

    /// Nodi sotto le sonde, con la loro etichetta e il colore del canale.
    fn probe_nodes(&self, n: &Netlist) -> Vec<(String, NodeId, Color)> {
        self.probes
            .iter()
            .enumerate()
            .filter_map(|(ch, &p)| {
                Self::node_in(n, &self.schematic, p)
                    .map(|node| (format!("CH{}", ch + 1), node, theme::CHANNELS[ch]))
            })
            .collect()
    }

    /// Il grafico mostrato da `view_fft`, usato anche dalla documentazione.
    pub fn fft_chart(&self) -> plot::Chart {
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
        chart
    }

    fn view_fft(&self) -> Element<'_, Message> {
        let controls = row![
            text("Spettro delle tracce dell'oscilloscopio").size(theme::TEXT_MD),
            checkbox(self.fft_steady)
                .label("solo la seconda metà (regime)")
                .on_toggle(Message::FftSteady)
                .text_size(theme::TEXT_SM),
            space::horizontal(),
            text("Durata")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
            text_input("10m", &self.t_stop)
                .on_input(Message::TStop)
                .style(theme::input(true))
                .on_submit(Message::RunTransient)
                .width(70)
                .padding(4),
            text("s").size(theme::TEXT_SM).style(theme::text_secondary),
            widgets::labeled_button(
                icons::Glyph::Play,
                "Simula",
                icons::Tone::OnAccent,
                Some(Message::RunTransient),
                theme::primary
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let chart = self.fft_chart();
        column![controls, export::chart(chart, "fft", Length::Fill, 230)]
            .spacing(6)
            .into()
    }

    /// Il grafico mostrato da `view_bode`, usato anche dalla documentazione.
    pub fn bode_chart(&self) -> plot::Chart {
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
                color: theme::CHANNELS[0],
                right_axis: false,
                dashed: false,
            });
            chart.series.push(plot::Series {
                label: "fase".into(),
                values: phase,
                color: Color {
                    a: 0.75,
                    ..theme::CHANNELS[0]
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
        chart
    }

    fn view_bode(&self) -> Element<'_, Message> {
        let sources = self.sources();
        let current = self
            .bode_input()
            .and_then(|id| sources.iter().find(|s| s.id == id).cloned());
        let controls = row![
            text("Ingresso")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
            pick_list(sources, current, Message::BodeSource)
                .text_size(13)
                .padding(4),
            text("da").size(theme::TEXT_SM).style(theme::text_secondary),
            text_input("10", &self.f_start)
                .on_input(Message::FStart)
                .style(theme::input(true))
                .on_submit(Message::RunBode)
                .width(70)
                .padding(4),
            text("a").size(theme::TEXT_SM).style(theme::text_secondary),
            text_input("1M", &self.f_stop)
                .on_input(Message::FStop)
                .style(theme::input(true))
                .on_submit(Message::RunBode)
                .width(70)
                .padding(4),
            text("Hz").size(theme::TEXT_SM).style(theme::text_secondary),
            widgets::labeled_button(
                icons::Glyph::Play,
                "Calcola",
                icons::Tone::OnAccent,
                Some(Message::RunBode),
                theme::primary
            ),
            space::horizontal(),
            checkbox(self.bode_impedance)
                .label("Impedenza vista dal generatore")
                .on_toggle(Message::BodeImpedance)
                .text_size(theme::TEXT_SM),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let chart = self.bode_chart();
        column![controls, export::chart(chart, "bode", Length::Fill, 230)]
            .spacing(6)
            .into()
    }

    /// Il grafico mostrato da `view_sweep`, usato anche dalla documentazione.
    pub fn sweep_chart(&self) -> plot::Chart {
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
                    color: theme::CHANNELS[ch],
                    right_axis: false,
                    dashed: false,
                });
            }
        }
        chart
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
            text("da").size(theme::TEXT_SM).style(theme::text_secondary),
            text_input("0", &self.sweep_start)
                .on_input(Message::SweepStart)
                .style(theme::input(true))
                .on_submit(Message::RunSweep)
                .width(70)
                .padding(4),
            text("a").size(theme::TEXT_SM).style(theme::text_secondary),
            text_input("10", &self.sweep_stop)
                .on_input(Message::SweepStop)
                .style(theme::input(true))
                .on_submit(Message::RunSweep)
                .width(70)
                .padding(4),
            text("punti")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
            text_input("50", &self.sweep_points)
                .on_input(Message::SweepPoints)
                .style(theme::input(true))
                .on_submit(Message::RunSweep)
                .width(50)
                .padding(4),
            checkbox(self.sweep_log)
                .label("log")
                .on_toggle(Message::SweepLog)
                .text_size(theme::TEXT_SM),
            widgets::labeled_button(
                icons::Glyph::Play,
                "Avvia",
                icons::Tone::OnAccent,
                Some(Message::RunSweep),
                theme::primary
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let chart = self.sweep_chart();
        column![
            controls,
            export::chart(chart, "sweep-dc", Length::Fill, 230)
        ]
        .spacing(6)
        .into()
    }

    /// I grafici delle analisi eseguite, per la documentazione.
    fn figures(&self) -> Vec<export::report::Figure> {
        use export::report::{Figure, FIGURE_SIZE};
        let theme = self.theme();
        let mut out = Vec::new();
        let mut add = |title: &str, p: &dyn export::Paint, caption: String| {
            out.push(Figure {
                title: title.into(),
                drawing: export::record(FIGURE_SIZE, |r, b| p.paint_to(r, b, &theme)),
                caption,
            });
        };
        let (time, traces) = self.scope_traces();
        if !traces.is_empty() && time.len() > 1 {
            let caption = traces
                .iter()
                .filter_map(|tr| {
                    let m = analysis::measure(time, &tr.values, 0.5)?;
                    Some(format!(
                        "{}: media {}, RMS {}, picco-picco {}",
                        tr.label,
                        format_si(m.mean, "V"),
                        format_si(m.rms, "V"),
                        format_si(m.max - m.min, "V")
                    ))
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let caption = format!(
                "Transitorio di {}. Misure sulla seconda metà (a regime). {caption}",
                format_si(time[time.len() - 1] - time[0], "s")
            );
            add(
                "Oscilloscopio",
                &scope::Scope {
                    time: time.to_vec(),
                    traces,
                },
                caption,
            );
        }
        for (title, chart) in [
            ("Spettro (FFT)", self.fft_chart()),
            ("Diagramma di Bode", self.bode_chart()),
            ("Sweep DC", self.sweep_chart()),
        ] {
            if !chart.series.is_empty() && chart.x.len() > 1 {
                let caption = chart.header.clone();
                add(title, &chart, caption);
            }
        }
        out
    }

    /// Tempi e tracce dell'oscilloscopio, usati anche dalla documentazione.
    pub fn scope_traces(&self) -> (&[f64], Vec<scope::Trace>) {
        match &self.transient {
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
                            color: theme::CHANNELS[ch],
                        })
                    })
                    .collect(),
            ),
            _ => (&[], Vec::new()),
        }
    }

    fn view_scope(&self) -> Element<'_, Message> {
        let controls = row![
            text("Transitorio").size(theme::TEXT_MD),
            text("durata")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
            text_input("10m", &self.t_stop)
                .on_input(Message::TStop)
                .style(theme::input(true))
                .on_submit(Message::RunTransient)
                .width(80)
                .padding(4),
            text("passo")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
            text_input("10u", &self.t_step)
                .on_input(Message::TStep)
                .style(theme::input(true))
                .on_submit(Message::RunTransient)
                .width(80)
                .padding(4),
            widgets::labeled_button(
                icons::Glyph::Play,
                "Avvia",
                icons::Tone::OnAccent,
                Some(Message::RunTransient),
                theme::primary
            ),
            widgets::labeled_button(
                icons::Glyph::Wave,
                "Analizza in Segnali",
                icons::Tone::Normal,
                matches!(&self.transient, Some(Ok(_))).then_some(Message::DspFromScope),
                theme::ghost
            ),
            space::horizontal(),
            text(match &self.transient {
                Some(Ok((_, t))) => format!("{} campioni", t.time.len()),
                Some(Err(e)) => e.clone(),
                None => "Premi Avvia per simulare nel tempo".into(),
            })
            .size(theme::TEXT_SM)
            .style(theme::text_secondary),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let (time, traces) = self.scope_traces();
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
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .color(tr.color),
                );
            }
        }
        let plot = export::chart(
            scope::Scope {
                time: time.to_vec(),
                traces,
            },
            "oscilloscopio",
            Length::Fill,
            230,
        );
        column![
            controls,
            container(column![plot, container(readings).padding([2, 8])].spacing(4))
                .padding(iced::Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 6.0,
                    left: 0.0
                })
                .style(theme::screen)
        ]
        .spacing(6)
        .into()
    }
}

/// Le schede di teoria di ogni area.
fn area_sheets(w: Workspace) -> &'static [&'static str] {
    match w {
        Workspace::Schema => &[],
        Workspace::Rf => &["smith", "lna", "spettro-rf", "antenne"],
        Workspace::Power => &["fasori", "trifase", "trasformatore", "motori"],
        Workspace::Plant => &["impianti"],
        Workspace::Install => &["schemi", "impianti"],
        Workspace::Plc => &["plc"],
        Workspace::Industry => &["industria-fv", "impianti"],
        Workspace::Dsp => dsp::SHEETS,
        Workspace::Guide => guide::SHEETS,
        Workspace::Lines => lines::SHEETS,
        Workspace::Fiber => fiber::SHEETS,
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
