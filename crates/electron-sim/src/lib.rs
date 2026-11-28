//! # electron-sim
//!
//! Il motore di simulazione di ElectrON, basato sull'analisi nodale modificata (MNA), lo
//! stesso metodo usato da SPICE. Analisi disponibili:
//!
//! - [`operating_point`]: punto di lavoro in continua (DC);
//! - [`transient`]: andamento nel tempo (transitorio);
//! - [`ac_sweep`]: risposta in frequenza di piccolo segnale (diagramma di Bode).
//!
//! Convenzione delle correnti: per ogni elemento si riporta la corrente che **entra dal
//! terminale 0** e attraversa il componente. Per un generatore di tensione che eroga
//! potenza questa corrente è quindi negativa.

pub mod ac;
pub mod devices;
pub mod engine;
pub mod linalg;
pub mod mna;

pub use ac::{ac_sweep, AcParams, AcSweep};
use electron_core::{ComponentKind, Netlist, NodeId};

use engine::{Integration, Mode};
use mna::Layout;

/// Errori della simulazione, con messaggi pensati per chi sta imparando.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SimError {
    #[error(
        "Il circuito non ha un'unica soluzione. Controlla che non ci siano generatori di \
         tensione o induttori in parallelo tra loro o chiusi ad anello, e che ogni parte del \
         circuito sia collegata alla massa."
    )]
    Singular,
    #[error(
        "La simulazione non converge. Spesso succede con valori estremi: controlla i \
         parametri dei componenti e le tensioni dei generatori."
    )]
    NoConvergence,
    #[error("{element}: {message}.")]
    InvalidParameter { element: String, message: String },
    #[error("Parametri dell'analisi non validi: {0}.")]
    InvalidAnalysis(String),
}

/// Risultato dell'analisi del punto di lavoro.
#[derive(Debug, Clone, PartialEq)]
pub struct OperatingPoint {
    /// Tensione di ogni nodo, indicizzata per [`NodeId`]. La posizione 0 (massa) vale 0.
    pub node_voltages: Vec<f64>,
    /// Per ogni elemento (nell'ordine della netlist), la corrente che entra in ciascuno dei
    /// suoi terminali.
    pub terminal_currents: Vec<Vec<f64>>,
    /// Iterazioni di Newton-Raphson usate (1 per i circuiti lineari).
    pub iterations: usize,
}

impl OperatingPoint {
    pub fn voltage(&self, node: NodeId) -> f64 {
        self.node_voltages[node]
    }

    /// Corrente che entra dal terminale 0 di un elemento (per i bipoli, "la" corrente).
    pub fn current(&self, element: usize) -> f64 {
        self.terminal_currents[element][0]
    }
}

fn node_voltages(netlist: &Netlist, x: &[f64]) -> Vec<f64> {
    (0..netlist.node_count)
        .map(|n| Layout::voltage(x, n))
        .collect()
}

/// Calcola il punto di lavoro in continua.
///
/// Se Newton-Raphson non converge direttamente, riprova aumentando gradualmente le sorgenti
/// dal 10% al 100% ("source stepping"), usando ogni soluzione come punto di partenza della
/// successiva.
pub fn operating_point(netlist: &Netlist) -> Result<OperatingPoint, SimError> {
    engine::validate(netlist)?;
    let layout = Layout::new(netlist);
    let (x, iterations) = dc_solution(netlist, &layout)?;
    Ok(OperatingPoint {
        node_voltages: node_voltages(netlist, &x),
        terminal_currents: engine::terminal_currents(
            netlist,
            &layout,
            &x,
            Mode::Dc { source_scale: 1.0 },
        ),
        iterations,
    })
}

/// Vettore completo delle incognite nel punto di lavoro.
pub(crate) fn dc_solution(
    netlist: &Netlist,
    layout: &Layout,
) -> Result<(Vec<f64>, usize), SimError> {
    let zero = vec![0.0; layout.size];
    let full = Mode::Dc { source_scale: 1.0 };
    match engine::solve_point(netlist, layout, full, &zero) {
        Ok(r) => Ok(r),
        Err(SimError::NoConvergence) => {
            let mut x = zero;
            let mut total = 0;
            for step in 1..=20 {
                let mode = Mode::Dc {
                    source_scale: step as f64 / 20.0,
                };
                let (xs, it) = engine::solve_point(netlist, layout, mode, &x)?;
                x = xs;
                total += it;
            }
            Ok((x, total))
        }
        Err(e) => Err(e),
    }
}

/// Parametri dell'analisi nel tempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientParams {
    /// Durata della simulazione, in secondi.
    pub t_stop: f64,
    /// Passo di calcolo, in secondi. È anche la distanza tra i campioni salvati.
    pub t_step: f64,
}

/// Numero massimo di passi, per evitare simulazioni che bloccano l'interfaccia.
pub const MAX_STEPS: usize = 2_000_000;

/// Risultato dell'analisi nel tempo.
#[derive(Debug, Clone, PartialEq)]
pub struct Transient {
    /// Istanti di tempo calcolati, in secondi.
    pub time: Vec<f64>,
    /// Per ogni istante, la tensione di ogni nodo (come in [`OperatingPoint::node_voltages`]).
    pub node_voltages: Vec<Vec<f64>>,
    /// Per ogni istante, le correnti dei terminali di ogni elemento.
    pub terminal_currents: Vec<Vec<Vec<f64>>>,
}

impl Transient {
    /// Andamento nel tempo della tensione di un nodo.
    pub fn voltage_trace(&self, node: NodeId) -> Vec<f64> {
        self.node_voltages.iter().map(|v| v[node]).collect()
    }

    /// Andamento nel tempo della corrente che entra dal terminale 0 di un elemento.
    pub fn current_trace(&self, element: usize) -> Vec<f64> {
        self.terminal_trace(element, 0)
    }

    /// Andamento nel tempo della corrente che entra in un terminale di un elemento.
    pub fn terminal_trace(&self, element: usize, terminal: usize) -> Vec<f64> {
        self.terminal_currents
            .iter()
            .map(|i| i[element][terminal])
            .collect()
    }
}

/// Simula il circuito nel tempo, a partire dal punto di lavoro DC.
///
/// Il passo è fisso, ma viene accorciato per cadere esattamente sui fronti delle onde
/// quadre, e dimezzato (fino a 10 volte) se Newton-Raphson non converge. Dopo ogni fronte
/// si usa un passo di Eulero all'indietro per evitare oscillazioni numeriche.
pub fn transient(netlist: &Netlist, params: &TransientParams) -> Result<Transient, SimError> {
    let TransientParams { t_stop, t_step } = *params;
    if !(t_stop > 0.0 && t_step > 0.0 && t_step <= t_stop) {
        return Err(SimError::InvalidAnalysis(
            "la durata e il passo devono essere positivi, e il passo non più lungo della durata"
                .into(),
        ));
    }
    if t_stop / t_step > MAX_STEPS as f64 {
        return Err(SimError::InvalidAnalysis(format!(
            "servirebbero più di {MAX_STEPS} passi: aumenta il passo o riduci la durata"
        )));
    }
    engine::validate(netlist)?;
    let layout = Layout::new(netlist);

    let (mut x, _) = dc_solution(netlist, &layout)?;
    let dc = Mode::Dc { source_scale: 1.0 };
    let currents0 = engine::terminal_currents(netlist, &layout, &x, dc);
    let mut state = engine::reactive_state(netlist, &layout, &x, &currents0, None);

    // Istanti in cui un ingresso cambia bruscamente.
    let mut breakpoints: Vec<f64> = netlist
        .elements
        .iter()
        .filter_map(|e| match &e.kind {
            ComponentKind::VoltageSource { waveform }
            | ComponentKind::CurrentSource { waveform } => Some(waveform.breakpoints(t_stop)),
            ComponentKind::LogicOutput {
                model,
                frequency,
                duty,
            } => Some(model.waveform(*frequency, *duty).breakpoints(t_stop)),
            _ => None,
        })
        .flatten()
        .collect();
    breakpoints.sort_by(f64::total_cmp);
    breakpoints.dedup_by(|a, b| (*a - *b).abs() < t_step * 1e-9);
    let mut next_bp = breakpoints.into_iter().peekable();

    let mut out = Transient {
        time: vec![0.0],
        node_voltages: vec![node_voltages(netlist, &x)],
        terminal_currents: vec![currents0],
    };
    let mut t = 0.0;
    let mut method = Integration::BackwardEuler;
    let eps = t_step * 1e-9;

    while t < t_stop - eps {
        while next_bp.peek().is_some_and(|&b| b <= t + eps) {
            next_bp.next();
        }
        let mut h = t_step.min(t_stop - t);
        let mut hits_breakpoint = false;
        if let Some(&b) = next_bp.peek() {
            if b < t + h + eps {
                h = b - t;
                hits_breakpoint = true;
            }
        }

        let mut halvings = 0;
        let (x_new, h_used) = loop {
            let mode = Mode::Step {
                t: t + h,
                h,
                method,
                previous: &state,
            };
            match engine::solve_point(netlist, &layout, mode, &x) {
                Ok((xn, _)) => break (xn, h),
                Err(SimError::NoConvergence) if halvings < 10 => {
                    h /= 2.0;
                    hits_breakpoint = false;
                    halvings += 1;
                    method = Integration::BackwardEuler;
                }
                Err(e) => return Err(e),
            }
        };

        let mode = Mode::Step {
            t: t + h_used,
            h: h_used,
            method,
            previous: &state,
        };
        let currents = engine::terminal_currents(netlist, &layout, &x_new, mode);
        state = engine::reactive_state(netlist, &layout, &x_new, &currents, Some(&state));
        t += h_used;
        x = x_new;
        out.time.push(t);
        out.node_voltages.push(node_voltages(netlist, &x));
        out.terminal_currents.push(currents);

        method = if hits_breakpoint || halvings > 0 {
            Integration::BackwardEuler
        } else {
            Integration::Trapezoidal
        };
    }
    Ok(out)
}
