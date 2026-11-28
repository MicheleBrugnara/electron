//! Il cuore del simulatore: inserisce i componenti nel sistema MNA e lo risolve con
//! Newton-Raphson quando ci sono componenti non lineari.

use electron_core::{ComponentKind, DiodeModel, Element, Netlist};

use crate::linalg;
use crate::mna::{Layout, Stamper};
use crate::SimError;

/// Tensione termica kT/q a 27 °C (300,15 K), in volt.
pub const THERMAL_VOLTAGE: f64 = 0.025_865;

/// Tolleranze di convergenza, con gli stessi valori predefiniti di SPICE.
const RELTOL: f64 = 1e-3;
const VNTOL: f64 = 1e-6;
const ABSTOL: f64 = 1e-12;
const MAX_ITERATIONS: usize = 150;

/// Metodo di integrazione per condensatori e induttori.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Integration {
    /// Eulero all'indietro: molto stabile, poco preciso. Si usa al primo passo e dopo ogni
    /// variazione brusca degli ingressi, per non innescare oscillazioni numeriche.
    BackwardEuler,
    /// Regola dei trapezi: precisa al secondo ordine. È il metodo standard.
    Trapezoidal,
}

/// Stato di un componente reattivo al passo precedente.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReactiveState {
    /// Tensione ai capi (terminale 0 meno terminale 1).
    pub voltage: f64,
    /// Corrente che entra dal terminale 0.
    pub current: f64,
}

/// Il tipo di analisi in corso.
#[derive(Debug, Clone, Copy)]
pub enum Mode<'a> {
    /// Punto di lavoro: condensatori aperti, induttori in cortocircuito, sorgenti al valore DC.
    /// `source_scale` (0..1) riduce tutte le sorgenti, per la tecnica del "source stepping".
    Dc { source_scale: f64 },
    /// Un passo di simulazione nel tempo, da `t − h` a `t`.
    Step {
        t: f64,
        h: f64,
        method: Integration,
        /// Stato dei componenti reattivi all'istante `t − h`, uno per elemento.
        previous: &'a [ReactiveState],
    },
}

impl Mode<'_> {
    fn source_value(&self, w: &electron_core::Waveform) -> f64 {
        match *self {
            Mode::Dc { source_scale } => w.dc_value() * source_scale,
            Mode::Step { t, .. } => w.value_at(t),
        }
    }
}

/// Modello del condensatore come conduttanza equivalente più generatore di corrente
/// ("modello compagno"): `i = geq · v − ihist`.
fn capacitor_companion(c: f64, h: f64, method: Integration, prev: ReactiveState) -> (f64, f64) {
    match method {
        Integration::BackwardEuler => {
            let geq = c / h;
            (geq, geq * prev.voltage)
        }
        Integration::Trapezoidal => {
            let geq = 2.0 * c / h;
            (geq, geq * prev.voltage + prev.current)
        }
    }
}

/// Modello compagno dell'induttore sul suo ramo: `v − req · i = e`.
fn inductor_companion(l: f64, h: f64, method: Integration, prev: ReactiveState) -> (f64, f64) {
    match method {
        Integration::BackwardEuler => {
            let req = l / h;
            (req, -req * prev.current)
        }
        Integration::Trapezoidal => {
            let req = 2.0 * l / h;
            (req, -req * prev.current - prev.voltage)
        }
    }
}

/// Corrente e conduttanza differenziale del diodo (equazione di Shockley).
pub fn diode_current(m: &DiodeModel, v: f64) -> (f64, f64) {
    let nvt = m.emission_coefficient * THERMAL_VOLTAGE;
    let e = (v / nvt).exp();
    let id = m.saturation_current * (e - 1.0);
    let gd = m.saturation_current / nvt * e;
    (id, gd)
}

/// Tensione critica oltre la quale si limita il passo di Newton sulla giunzione.
fn critical_voltage(m: &DiodeModel) -> f64 {
    let nvt = m.emission_coefficient * THERMAL_VOLTAGE;
    nvt * (nvt / (std::f64::consts::SQRT_2 * m.saturation_current)).ln()
}

/// Limitazione della tensione di giunzione tra due iterazioni (algoritmo "pnjlim" di SPICE).
/// Senza di essa l'esponenziale del diodo fa divergere Newton-Raphson.
fn limit_junction(v_new: f64, v_old: f64, m: &DiodeModel) -> f64 {
    let nvt = m.emission_coefficient * THERMAL_VOLTAGE;
    let vcrit = critical_voltage(m);
    if v_new > vcrit && (v_new - v_old).abs() > 2.0 * nvt {
        if v_old > 0.0 {
            let arg = 1.0 + (v_new - v_old) / nvt;
            if arg > 0.0 {
                v_old + nvt * arg.ln()
            } else {
                vcrit
            }
        } else {
            nvt * (v_new / nvt).ln()
        }
    } else {
        v_new
    }
}

/// Controlla i parametri prima di simulare.
pub fn validate(netlist: &Netlist) -> Result<(), SimError> {
    for e in &netlist.elements {
        let bad = |msg: &str| {
            Err(SimError::InvalidParameter {
                element: e.name.clone(),
                message: msg.to_string(),
            })
        };
        match e.kind {
            ComponentKind::Resistor { resistance } if resistance.is_nan() || resistance <= 0.0 => {
                return bad("la resistenza deve essere maggiore di zero")
            }
            ComponentKind::Capacitor { capacitance }
                if capacitance.is_nan() || capacitance <= 0.0 =>
            {
                return bad("la capacità deve essere maggiore di zero")
            }
            ComponentKind::Inductor { inductance } if inductance.is_nan() || inductance <= 0.0 => {
                return bad("l'induttanza deve essere maggiore di zero")
            }
            ComponentKind::Diode { model }
                if !(model.saturation_current > 0.0 && model.emission_coefficient > 0.0) =>
            {
                return bad("i parametri del diodo devono essere positivi")
            }
            _ => {}
        }
    }
    Ok(())
}

fn is_nonlinear(e: &Element) -> bool {
    matches!(e.kind, ComponentKind::Diode { .. })
}

/// Risolve il circuito in un punto (DC o un passo nel tempo) partendo dalla stima `guess`.
/// Restituisce il vettore delle incognite e il numero di iterazioni usate.
pub fn solve_point(
    netlist: &Netlist,
    layout: &Layout,
    mode: Mode,
    guess: &[f64],
) -> Result<(Vec<f64>, usize), SimError> {
    let nonlinear = netlist.elements.iter().any(is_nonlinear);
    let mut x = guess.to_vec();
    // Tensioni di giunzione usate all'iterazione precedente, una per elemento.
    let mut junction: Vec<f64> = netlist
        .elements
        .iter()
        .map(|e| {
            Layout::voltage(&x, e.nodes[0]) - Layout::voltage(&x, *e.nodes.get(1).unwrap_or(&0))
        })
        .collect();

    for iteration in 1..=MAX_ITERATIONS {
        let mut st = Stamper::new(layout);
        let mut limited = false;
        for (idx, e) in netlist.elements.iter().enumerate() {
            let (a, b) = (e.nodes[0], e.nodes[1]);
            match &e.kind {
                ComponentKind::Ground => {}
                ComponentKind::Resistor { resistance } => st.conductance(a, b, 1.0 / resistance),
                ComponentKind::Capacitor { capacitance } => {
                    if let Mode::Step {
                        h,
                        method,
                        previous,
                        ..
                    } = mode
                    {
                        let (geq, ihist) =
                            capacitor_companion(*capacitance, h, method, previous[idx]);
                        st.conductance(a, b, geq);
                        // i = geq·v − ihist: la parte −ihist è una corrente che entra in `a`.
                        st.current(b, a, ihist);
                    }
                    // In DC il condensatore è un circuito aperto: nessun contributo.
                }
                ComponentKind::Inductor { inductance } => {
                    let k = layout.branch_of[idx].expect("ramo dell'induttore");
                    match mode {
                        // In DC l'induttore è un cortocircuito: V(a) − V(b) = 0.
                        Mode::Dc { .. } => st.branch(k, a, b, 0.0, 0.0),
                        Mode::Step {
                            h,
                            method,
                            previous,
                            ..
                        } => {
                            let (req, e) =
                                inductor_companion(*inductance, h, method, previous[idx]);
                            st.branch(k, a, b, req, e);
                        }
                    }
                }
                ComponentKind::VoltageSource { waveform } => {
                    let k = layout.branch_of[idx].expect("ramo del generatore");
                    st.branch(k, a, b, 0.0, mode.source_value(waveform));
                }
                ComponentKind::CurrentSource { waveform } => {
                    // La corrente esce dal terminale 0 verso il circuito.
                    st.current(b, a, mode.source_value(waveform));
                }
                ComponentKind::Diode { model } => {
                    let v_raw = Layout::voltage(&x, a) - Layout::voltage(&x, b);
                    let v = if iteration == 1 {
                        v_raw
                    } else {
                        limit_junction(v_raw, junction[idx], model)
                    };
                    if (v - v_raw).abs() > VNTOL {
                        limited = true;
                    }
                    junction[idx] = v;
                    let (id, gd) = diode_current(model, v);
                    st.conductance(a, b, gd);
                    // Linearizzazione: i ≈ gd·v + (id − gd·v).
                    st.current(a, b, id - gd * v);
                }
            }
        }

        let x_new = linalg::solve(st.a, st.b).map_err(|_| SimError::Singular)?;
        if x_new.iter().any(|v| !v.is_finite()) {
            return Err(SimError::NoConvergence);
        }
        if !nonlinear {
            return Ok((x_new, iteration));
        }
        let converged = !limited
            && x_new.iter().zip(&x).enumerate().all(|(i, (&n, &o))| {
                let abs = if i < layout.nodes { VNTOL } else { ABSTOL };
                (n - o).abs() <= RELTOL * n.abs().max(o.abs()) + abs
            });
        x = x_new;
        if converged && iteration > 1 {
            return Ok((x, iteration));
        }
    }
    Err(SimError::NoConvergence)
}

/// Corrente che entra dal terminale 0 di ogni elemento, dato il vettore delle incognite.
pub fn element_currents(netlist: &Netlist, layout: &Layout, x: &[f64], mode: Mode) -> Vec<f64> {
    netlist
        .elements
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            let (a, b) = (e.nodes[0], e.nodes[1]);
            let v = Layout::voltage(x, a) - Layout::voltage(x, b);
            match &e.kind {
                ComponentKind::Ground => 0.0,
                ComponentKind::Resistor { resistance } => v / resistance,
                ComponentKind::Capacitor { capacitance } => match mode {
                    Mode::Dc { .. } => 0.0,
                    Mode::Step {
                        h,
                        method,
                        previous,
                        ..
                    } => {
                        let (geq, ihist) =
                            capacitor_companion(*capacitance, h, method, previous[idx]);
                        geq * v - ihist
                    }
                },
                ComponentKind::Inductor { .. } | ComponentKind::VoltageSource { .. } => {
                    x[layout.branch_of[idx].expect("ramo")]
                }
                ComponentKind::CurrentSource { waveform } => -mode.source_value(waveform),
                ComponentKind::Diode { model } => diode_current(model, v).0,
            }
        })
        .collect()
}
