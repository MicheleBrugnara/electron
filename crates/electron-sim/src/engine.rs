//! Il cuore del simulatore: inserisce i componenti nel sistema MNA e lo risolve con
//! Newton-Raphson quando ci sono componenti non lineari.

use electron_core::{ComponentKind, DiodeModel, Element, Netlist, OpAmpModel};

use crate::devices;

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

/// Limitazione della tensione di giunzione tra due iterazioni (algoritmo "pnjlim" di SPICE).
/// Senza di essa l'esponenziale di diodi e transistor fa divergere Newton-Raphson.
/// `is` è la corrente di saturazione, `n` il coefficiente di emissione.
fn limit_junction(v_new: f64, v_old: f64, is: f64, n: f64) -> f64 {
    let nvt = n * THERMAL_VOLTAGE;
    let vcrit = nvt * (nvt / (std::f64::consts::SQRT_2 * is)).ln();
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
            ComponentKind::Bjt { model }
                if !(model.saturation_current > 0.0
                    && model.beta_forward > 0.0
                    && model.beta_reverse > 0.0
                    && model.early_voltage >= 0.0) =>
            {
                return bad("i parametri del transistor devono essere positivi")
            }
            ComponentKind::Mosfet { model }
                if !(model.transconductance > 0.0
                    && model.threshold >= 0.0
                    && model.lambda >= 0.0) =>
            {
                return bad("i parametri del MOSFET devono essere positivi")
            }
            ComponentKind::OpAmp { model }
                if !(model.open_loop_gain > 0.0
                    && model.gain_bandwidth >= 0.0
                    && model.output_resistance >= 0.0
                    && model.v_out_max > model.v_out_min) =>
            {
                return bad(
                    "guadagno positivo, banda e resistenza non negative, e uscita massima \
                     maggiore della minima",
                )
            }
            _ => {}
        }
    }
    Ok(())
}

fn is_nonlinear(e: &Element) -> bool {
    matches!(
        e.kind,
        ComponentKind::Diode { .. }
            | ComponentKind::Bjt { .. }
            | ComponentKind::Mosfet { .. }
            | ComponentKind::OpAmp { .. }
    )
}

/// Costante di tempo del polo dominante dell'op-amp: τ = A0 / (2π·GBW).
fn opamp_tau(m: &OpAmpModel) -> f64 {
    if m.gain_bandwidth > 0.0 {
        m.open_loop_gain / (2.0 * std::f64::consts::PI * m.gain_bandwidth)
    } else {
        0.0
    }
}

/// Tensioni dei terminali di un elemento.
fn pin_voltages<const N: usize>(x: &[f64], e: &Element) -> [f64; N] {
    std::array::from_fn(|i| Layout::voltage(x, e.nodes[i]))
}

/// Tensioni di giunzione usate all'iterazione precedente (diodo: [Vd, –];
/// BJT: [Vbe, Vbc] come in un NPN; MOSFET: [Vgs, –]).
fn initial_junctions(netlist: &Netlist, x: &[f64]) -> Vec<[f64; 2]> {
    netlist
        .elements
        .iter()
        .map(|e| match &e.kind {
            ComponentKind::Diode { .. } => {
                let [a, k] = pin_voltages::<2>(x, e);
                [a - k, 0.0]
            }
            ComponentKind::Bjt { model } => {
                let [c, b, em] = pin_voltages::<3>(x, e);
                let s = bjt_sign(model);
                [s * (b - em), s * (b - c)]
            }
            ComponentKind::Mosfet { .. } => {
                let [_, g, src] = pin_voltages::<3>(x, e);
                [g - src, 0.0]
            }
            _ => [0.0, 0.0],
        })
        .collect()
}

fn bjt_sign(m: &electron_core::BjtModel) -> f64 {
    match m.polarity {
        electron_core::BjtPolarity::Npn => 1.0,
        electron_core::BjtPolarity::Pnp => -1.0,
    }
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
    let mut junction = initial_junctions(netlist, &x);

    for iteration in 1..=MAX_ITERATIONS {
        let mut st = Stamper::new(layout);
        let mut limited = false;
        let mut limit = |v_raw: f64, v: f64| {
            if (v - v_raw).abs() > VNTOL {
                limited = true;
            }
            v
        };
        for (idx, e) in netlist.elements.iter().enumerate() {
            let a = e.nodes[0];
            let b = *e.nodes.get(1).unwrap_or(&0);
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
                        let l = limit_junction(
                            v_raw,
                            junction[idx][0],
                            model.saturation_current,
                            model.emission_coefficient,
                        );
                        limit(v_raw, l)
                    };
                    junction[idx][0] = v;
                    let (id, gd) = diode_current(model, v);
                    st.conductance(a, b, gd);
                    // Linearizzazione: i ≈ gd·v + (id − gd·v).
                    st.current(a, b, id - gd * v);
                }
                ComponentKind::Bjt { model } => {
                    let [vc, vb, ve] = pin_voltages::<3>(&x, e);
                    let s = bjt_sign(model);
                    let (raw_be, raw_bc) = (s * (vb - ve), s * (vb - vc));
                    let (be, bc) = if iteration == 1 {
                        (raw_be, raw_bc)
                    } else {
                        let is = model.saturation_current;
                        let be = limit_junction(raw_be, junction[idx][0], is, 1.0);
                        let bc = limit_junction(raw_bc, junction[idx][1], is, 1.0);
                        (limit(raw_be, be), limit(raw_bc, bc))
                    };
                    junction[idx] = [be, bc];
                    let t = devices::bjt(model, s * be, s * bc);
                    // Punto di linearizzazione coerente con le tensioni limitate.
                    let v0 = [vb - s * bc, vb, vb - s * be];
                    st.device(&e.nodes, t.currents, t.g, v0);
                }
                ComponentKind::Mosfet { model } => {
                    let [vd, vg, vs] = pin_voltages::<3>(&x, e);
                    let raw = vg - vs;
                    let vgs = if iteration == 1 {
                        raw
                    } else {
                        limit(raw, devices::limit_gate(raw, junction[idx][0]))
                    };
                    junction[idx][0] = vgs;
                    let v0 = [vd, vs + vgs, vs];
                    let t = devices::mosfet(model, v0);
                    st.device(&e.nodes, t.currents, t.g, v0);
                }
                ComponentKind::OpAmp { model } => {
                    let (p, n, out) = (e.nodes[0], e.nodes[1], e.nodes[2]);
                    let ki = layout.internal_of[idx].expect("variabile interna dell'op-amp");
                    let ko = layout.branch_of[idx].expect("ramo d'uscita dell'op-amp");
                    let a0 = model.open_loop_gain;
                    // Polo dominante: y + τ·dy/dt = A0·(V+ − V−).
                    let tau = opamp_tau(model);
                    let (c, rhs) = match mode {
                        Mode::Step {
                            h,
                            method,
                            previous,
                            ..
                        } if tau > 0.0 => {
                            let prev = previous[idx];
                            match method {
                                Integration::BackwardEuler => (tau / h, tau / h * prev.voltage),
                                Integration::Trapezoidal => {
                                    let c = 2.0 * tau / h;
                                    (c, c * prev.voltage + prev.current)
                                }
                            }
                        }
                        _ => (0.0, 0.0),
                    };
                    st.a.add(ki, ki, 1.0 + c);
                    st.add(Some(ki), Layout::var(p), -a0);
                    st.add(Some(ki), Layout::var(n), a0);
                    st.b[ki] += rhs;
                    // Uscita: V(out) − Rout·i = limite(y), linearizzato attorno a y0.
                    let (g0, dg) = devices::opamp_limit(model, x[ki]);
                    st.add(Layout::var(out), Some(ko), 1.0);
                    st.add(Some(ko), Layout::var(out), 1.0);
                    st.a.add(ko, ko, -model.output_resistance);
                    st.a.add(ko, ki, -dg);
                    st.b[ko] += g0 - dg * x[ki];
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

/// Corrente che entra in ogni terminale di ogni elemento, dato il vettore delle incognite.
pub fn terminal_currents(
    netlist: &Netlist,
    layout: &Layout,
    x: &[f64],
    mode: Mode,
) -> Vec<Vec<f64>> {
    netlist
        .elements
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            let two = |i: f64| vec![i, -i];
            let a = e.nodes[0];
            let b = *e.nodes.get(1).unwrap_or(&0);
            let v = Layout::voltage(x, a) - Layout::voltage(x, b);
            match &e.kind {
                ComponentKind::Ground => vec![0.0],
                ComponentKind::Resistor { resistance } => two(v / resistance),
                ComponentKind::Capacitor { capacitance } => two(match mode {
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
                }),
                ComponentKind::Inductor { .. } | ComponentKind::VoltageSource { .. } => {
                    two(x[layout.branch_of[idx].expect("ramo")])
                }
                ComponentKind::CurrentSource { waveform } => two(-mode.source_value(waveform)),
                ComponentKind::Diode { model } => two(diode_current(model, v).0),
                ComponentKind::Bjt { model } => {
                    let [vc, vb, ve] = pin_voltages::<3>(x, e);
                    devices::bjt(model, vb - ve, vb - vc).currents.to_vec()
                }
                ComponentKind::Mosfet { model } => devices::mosfet(model, pin_voltages::<3>(x, e))
                    .currents
                    .to_vec(),
                ComponentKind::OpAmp { .. } => {
                    vec![0.0, 0.0, x[layout.branch_of[idx].expect("ramo")]]
                }
            }
        })
        .collect()
}

/// Stato dei componenti con memoria (condensatori, induttori, polo dell'op-amp) dopo un
/// passo, da usare come "passo precedente" nel passo successivo.
pub fn reactive_state(
    netlist: &Netlist,
    layout: &Layout,
    x: &[f64],
    currents: &[Vec<f64>],
) -> Vec<ReactiveState> {
    netlist
        .elements
        .iter()
        .enumerate()
        .map(|(idx, e)| match &e.kind {
            ComponentKind::OpAmp { model } => {
                let y = x[layout.internal_of[idx].expect("variabile interna")];
                let vd = Layout::voltage(x, e.nodes[0]) - Layout::voltage(x, e.nodes[1]);
                ReactiveState {
                    voltage: y,
                    current: model.open_loop_gain * vd - y,
                }
            }
            _ => ReactiveState {
                voltage: Layout::voltage(x, e.nodes[0])
                    - Layout::voltage(x, *e.nodes.get(1).unwrap_or(&0)),
                current: currents[idx][0],
            },
        })
        .collect()
}
