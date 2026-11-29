//! Il cuore del simulatore: inserisce i componenti nel sistema MNA e lo risolve con
//! Newton-Raphson quando ci sono componenti non lineari.

use electron_core::{
    BjtModel, ComponentKind, DiodeModel, DriverModel, Element, GateFunction, LogicFamily, Netlist,
    OpAmpModel, RegulatorModel, GROUND,
};

use crate::devices;

use crate::linalg;
use crate::mna::{Layout, Stamper, GMIN};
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

/// Corrente e conduttanza differenziale del diodo (equazione di Shockley). Nei diodi Zener
/// si aggiunge la conduzione inversa: `−Izt·(e^(−(V + Vz)/(nz·Vt)) − e^(−Vz/(nz·Vt)))`, che
/// vale circa −Izt quando la tensione inversa è Vz ed è nulla a 0 V.
pub fn diode_current(m: &DiodeModel, v: f64) -> (f64, f64) {
    let nvt = m.emission_coefficient * THERMAL_VOLTAGE;
    let e = (v / nvt).exp();
    let mut id = m.saturation_current * (e - 1.0);
    let mut gd = m.saturation_current / nvt * e;
    if m.is_zener() {
        let nz = m.breakdown_emission * THERMAL_VOLTAGE;
        let eb = (-(v + m.breakdown_voltage) / nz).exp();
        let e0 = (-m.breakdown_voltage / nz).exp();
        id -= m.breakdown_current * (eb - e0);
        gd += m.breakdown_current / nz * eb;
    }
    (id, gd)
}

/// Limitazione del passo di Newton per il diodo, in conduzione diretta e, negli Zener,
/// nella zona di breakdown.
fn limit_diode(m: &DiodeModel, v_new: f64, v_old: f64) -> f64 {
    if m.is_zener() && v_new < 0.0 {
        // Stessa limitazione della giunzione, sulla tensione "oltre il breakdown".
        let bv = m.breakdown_voltage;
        let u = limit_junction(
            -(v_new + bv),
            -(v_old + bv),
            m.breakdown_current,
            m.breakdown_emission,
        );
        -u - bv
    } else {
        limit_junction(v_new, v_old, m.saturation_current, m.emission_coefficient)
    }
}

/// Minimo e massimo "smussati" (con una curva di larghezza `w` attorno al punto in cui gli
/// argomenti si equivalgono), con la derivata rispetto al primo argomento.
fn soft_min(a: f64, b: f64, w: f64) -> (f64, f64) {
    let r = ((a - b).powi(2) + w * w).sqrt();
    ((a + b - r) / 2.0, (1.0 - (a - b) / r) / 2.0)
}

fn soft_max(a: f64, b: f64, w: f64) -> (f64, f64) {
    let r = ((a - b).powi(2) + w * w).sqrt();
    ((a + b + r) / 2.0, (1.0 + (a - b) / r) / 2.0)
}

/// Tensione d'uscita a vuoto del regolatore (rispetto al riferimento) in funzione della
/// tensione ingresso–riferimento `s`, con la derivata.
pub fn regulator_target(m: &RegulatorModel, s: f64) -> (f64, f64) {
    const W: f64 = 0.02;
    let (u, du) = soft_max(s - m.dropout, 0.0, W);
    // soft_min(u, Vset): derivata rispetto a u.
    let (t, dt) = soft_min(u, m.output_voltage, W);
    (t, dt * du)
}

/// Livello d'uscita a vuoto del driver di gate in funzione della tensione d'ingresso, con
/// la derivata. La commutazione è una tangente iperbolica larga 50 mV.
pub fn driver_level(m: &DriverModel, vin: f64) -> (f64, f64) {
    const W: f64 = 0.05;
    let t = ((vin - m.threshold) / W).tanh();
    let (level, slope) = (
        m.supply * (1.0 + t) / 2.0,
        m.supply * (1.0 - t * t) / (2.0 * W),
    );
    if m.inverting {
        (m.supply - level, -slope)
    } else {
        (level, slope)
    }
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
            ComponentKind::Potentiometer { resistance, .. }
                if resistance.is_nan() || resistance <= 0.0 =>
            {
                return bad("la resistenza del potenziometro deve essere maggiore di zero")
            }
            ComponentKind::Lamp { voltage, power } if !(voltage > 0.0 && power > 0.0) => {
                return bad("tensione e potenza della lampadina devono essere positive")
            }
            ComponentKind::Battery {
                internal_resistance,
                ..
            } if internal_resistance.is_nan() || internal_resistance <= 0.0 => {
                return bad("la resistenza interna della batteria deve essere maggiore di zero")
            }
            ComponentKind::Inductor { inductance } if inductance.is_nan() || inductance <= 0.0 => {
                return bad("l'induttanza deve essere maggiore di zero")
            }
            ComponentKind::Diode { model }
                if !(model.saturation_current > 0.0
                    && model.emission_coefficient > 0.0
                    && model.breakdown_voltage >= 0.0
                    && (!model.is_zener() || model.breakdown_emission > 0.0)) =>
            {
                return bad("i parametri del diodo devono essere positivi")
            }
            ComponentKind::Bjt {
                model:
                    BjtModel {
                        darlington: Some(d),
                        ..
                    },
            } if !(d.input_resistance >= 0.0 && d.r_be1 >= 0.0 && d.r_be2 >= 0.0) => {
                return bad("le resistenze interne del Darlington non possono essere negative")
            }
            ComponentKind::Regulator { model }
                if !(model.output_voltage > 0.0
                    && model.dropout >= 0.0
                    && model.quiescent_current >= 0.0
                    && model.output_resistance >= 0.0) =>
            {
                return bad(
                    "tensione d'uscita positiva, dropout, corrente e resistenza non negativi",
                )
            }
            ComponentKind::LogicOutput {
                model, frequency, ..
            } if !(model.supply >= 0.0 && model.output_resistance >= 0.0 && frequency >= 0.0) => {
                return bad(
                    "alimentazione, resistenza d'uscita e frequenza non possono essere negative",
                )
            }
            ComponentKind::GateDriver { model }
                if !(model.supply > 0.0 && model.output_resistance >= 0.0) =>
            {
                return bad("l'alimentazione del driver deve essere positiva")
            }
            ComponentKind::LogicGate { model, .. } | ComponentKind::FlipFlop { model }
                if !(model.supply > 0.0
                    && model.output_resistance >= 0.0
                    && model.hysteresis >= 0.0) =>
            {
                return bad("l'alimentazione deve essere positiva e la resistenza non negativa")
            }
            ComponentKind::Timer { model }
                if !(model.discharge_resistance > 0.0
                    && model.divider_resistance > 0.0
                    && model.output_resistance >= 0.0
                    && model.high_drop >= 0.0
                    && model.quiescent_current >= 0.0) =>
            {
                return bad("le resistenze di scarica e del partitore devono essere positive")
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
            | ComponentKind::Regulator { .. }
            | ComponentKind::GateDriver { .. }
            | ComponentKind::LogicGate { .. }
    )
}

/// Soglia d'ingresso di una porta. Ogni elemento ha una soglia leggermente diversa
/// (±2%), come nei componenti veri: così un latch fatto di porte, partito da uno stato
/// simmetrico, sceglie comunque da che parte cadere invece di oscillare.
fn gate_threshold(m: &LogicFamily, idx: usize) -> f64 {
    let spread = ((idx * 7) % 5) as f64 - 2.0;
    m.threshold * (1.0 + 0.01 * spread)
}

/// Livello logico "sfumato" (0..1) di un ingresso e la sua derivata, usato solo per il
/// punto di lavoro: la transizione è larga il 2% dell'alimentazione.
fn soft_level(m: &LogicFamily, threshold: f64, v: f64) -> (f64, f64) {
    let w = 0.02 * m.supply;
    let s = 1.0 / (1.0 + (-(v - threshold) / w).exp());
    (s, s * (1.0 - s) / w)
}

/// Stato logico registrato di una porta, di un flip-flop o di un timer, cioè il livello
/// deciso all'ultimo passo accettato. Prima del transitorio è 0.
fn logic_state(mode: Mode, idx: usize) -> Option<ReactiveState> {
    match mode {
        Mode::Step { previous, .. } => Some(previous[idx]),
        Mode::Dc { .. } => None,
    }
}

/// Costante di tempo del polo dominante dell'op-amp: τ = A0 / (2π·GBW).
pub(crate) fn opamp_tau(m: &OpAmpModel) -> f64 {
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

/// Registra se la limitazione ha cambiato la tensione proposta da Newton e restituisce
/// la tensione limitata.
fn note(limited: &mut bool, v_raw: f64, v: f64) -> f64 {
    if (v - v_raw).abs() > VNTOL {
        *limited = true;
    }
    v
}

/// Tensione di un'incognita (`None` è la massa).
fn value(x: &[f64], var: Option<usize>) -> f64 {
    var.map_or(0.0, |i| x[i])
}

/// Le incognite di tensione dei due transistor di un Darlington: (Q1, Q2), ciascuno come
/// [collettore, base, emettitore].
fn darlington_vars(
    e: &Element,
    layout: &Layout,
    idx: usize,
    rin: f64,
) -> ([Option<usize>; 3], [Option<usize>; 3]) {
    let [c, b, em] = [0, 1, 2].map(|i| Layout::var(e.nodes[i]));
    let mid = layout.internal_of[idx].expect("nodo interno del Darlington");
    let base = if rin > 0.0 { Some(mid + 1) } else { b };
    ([c, base, Some(mid)], [c, Some(mid), em])
}

/// Tensioni di giunzione usate all'iterazione precedente (diodo: [Vd, –];
/// BJT: [Vbe, Vbc] come in un NPN, e per il Darlington anche quelle del secondo
/// transistor; MOSFET: [Vgs, –]).
pub(crate) fn initial_junctions(netlist: &Netlist, layout: &Layout, x: &[f64]) -> Vec<[f64; 4]> {
    netlist
        .elements
        .iter()
        .enumerate()
        .map(|(idx, e)| match &e.kind {
            ComponentKind::Diode { .. } => {
                let [a, k] = pin_voltages::<2>(x, e);
                [a - k, 0.0, 0.0, 0.0]
            }
            ComponentKind::Bjt { model } => {
                let s = bjt_sign(model);
                let j = |v: [Option<usize>; 3]| {
                    let [c, b, em] = v.map(|v| value(x, v));
                    [s * (b - em), s * (b - c)]
                };
                match model.darlington {
                    Some(d) => {
                        let (q1, q2) = darlington_vars(e, layout, idx, d.input_resistance);
                        let ([a, b], [c, dd]) = (j(q1), j(q2));
                        [a, b, c, dd]
                    }
                    None => {
                        let [a, b] = j([0, 1, 2].map(|i| Layout::var(e.nodes[i])));
                        [a, b, 0.0, 0.0]
                    }
                }
            }
            ComponentKind::Mosfet { .. } => {
                let [_, g, src] = pin_voltages::<3>(x, e);
                [g - src, 0.0, 0.0, 0.0]
            }
            _ => [0.0; 4],
        })
        .collect()
}

/// Un transistor bipolare tra le incognite `vars` ([collettore, base, emettitore]):
/// limita le giunzioni rispetto a `previous`, inserisce il modello linearizzato e
/// restituisce le giunzioni usate e se la limitazione è intervenuta.
fn stamp_bjt(
    st: &mut Stamper,
    model: &BjtModel,
    x: &[f64],
    vars: [Option<usize>; 3],
    previous: Option<[f64; 2]>,
) -> ([f64; 2], bool) {
    let [vc, vb, ve] = vars.map(|v| value(x, v));
    let s = bjt_sign(model);
    let (raw_be, raw_bc) = (s * (vb - ve), s * (vb - vc));
    let (be, bc) = match previous {
        None => (raw_be, raw_bc),
        Some([old_be, old_bc]) => {
            let is = model.saturation_current;
            (
                limit_junction(raw_be, old_be, is, 1.0),
                limit_junction(raw_bc, old_bc, is, 1.0),
            )
        }
    };
    let limited = (be - raw_be).abs() > VNTOL || (bc - raw_bc).abs() > VNTOL;
    let t = devices::bjt(model, s * be, s * bc);
    // Punto di linearizzazione coerente con le tensioni limitate.
    let v0 = [vb - s * bc, vb, vb - s * be];
    st.device_vars(vars, t.currents, t.g, v0);
    ([be, bc], limited)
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
    let mut junction = initial_junctions(netlist, layout, &x);

    for iteration in 1..=MAX_ITERATIONS {
        let (st, limited) = assemble(netlist, layout, mode, &x, iteration, &mut junction);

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

/// Costruisce il sistema linearizzato attorno a `x` (un'iterazione di Newton-Raphson).
/// Alla prima iterazione le giunzioni non vengono limitate. Restituisce il sistema e se la
/// limitazione è intervenuta.
pub(crate) fn assemble(
    netlist: &Netlist,
    layout: &Layout,
    mode: Mode,
    x: &[f64],
    iteration: usize,
    junction: &mut [[f64; 4]],
) -> (Stamper, bool) {
    let mut st = Stamper::new(layout);
    let mut limited = false;
    for (idx, e) in netlist.elements.iter().enumerate() {
        let a = e.nodes[0];
        let b = *e.nodes.get(1).unwrap_or(&0);
        match &e.kind {
            ComponentKind::Ground => {}
            ComponentKind::Resistor { resistance } => st.conductance(a, b, 1.0 / resistance),
            ComponentKind::Switch { .. }
            | ComponentKind::Lamp { .. }
            | ComponentKind::Ammeter
            | ComponentKind::Voltmeter => {
                let r = e
                    .kind
                    .equivalent_resistance()
                    .expect("componente resistivo");
                st.conductance(a, b, 1.0 / r);
            }
            ComponentKind::Potentiometer {
                resistance,
                position,
            } => {
                let (ra, rb) = ComponentKind::pot_halves(*resistance, *position);
                st.conductance(e.nodes[0], e.nodes[1], 1.0 / ra);
                st.conductance(e.nodes[1], e.nodes[2], 1.0 / rb);
            }
            ComponentKind::Battery {
                voltage,
                internal_resistance,
            } => {
                // Equivalente di Norton: V/r in parallelo a r.
                let g = 1.0 / internal_resistance;
                st.conductance(a, b, g);
                st.current(
                    b,
                    a,
                    mode.source_value(&electron_core::Waveform::Dc(*voltage)) * g,
                );
            }
            ComponentKind::Capacitor { capacitance } => {
                if let Mode::Step {
                    h,
                    method,
                    previous,
                    ..
                } = mode
                {
                    let (geq, ihist) = capacitor_companion(*capacitance, h, method, previous[idx]);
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
                        let (req, e) = inductor_companion(*inductance, h, method, previous[idx]);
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
                let v_raw = Layout::voltage(x, a) - Layout::voltage(x, b);
                let v = if iteration == 1 {
                    v_raw
                } else {
                    note(
                        &mut limited,
                        v_raw,
                        limit_diode(model, v_raw, junction[idx][0]),
                    )
                };
                junction[idx][0] = v;
                let (id, gd) = diode_current(model, v);
                st.conductance(a, b, gd);
                // Linearizzazione: i ≈ gd·v + (id − gd·v).
                st.current(a, b, id - gd * v);
            }
            ComponentKind::Bjt { model } => {
                let prev =
                    |k: usize| (iteration > 1).then(|| [junction[idx][k], junction[idx][k + 1]]);
                match model.darlington {
                    None => {
                        let vars = [0, 1, 2].map(|i| Layout::var(e.nodes[i]));
                        let (j, l) = stamp_bjt(&mut st, model, x, vars, prev(0));
                        junction[idx][..2].copy_from_slice(&j);
                        limited |= l;
                    }
                    Some(d) => {
                        let (q1, q2) = darlington_vars(e, layout, idx, d.input_resistance);
                        let (p1, p2) = (prev(0), prev(2));
                        let (j1, l1) = stamp_bjt(&mut st, model, x, q1, p1);
                        let (j2, l2) = stamp_bjt(&mut st, model, x, q2, p2);
                        junction[idx] = [j1[0], j1[1], j2[0], j2[1]];
                        limited |= l1 || l2;
                        // Resistenze interne e GMIN sui nodi interni.
                        let b = Layout::var(e.nodes[1]);
                        if d.input_resistance > 0.0 {
                            st.conductance_vars(b, q1[1], 1.0 / d.input_resistance);
                            st.conductance_vars(q1[1], None, GMIN);
                        }
                        if d.r_be1 > 0.0 {
                            st.conductance_vars(q1[1], q1[2], 1.0 / d.r_be1);
                        }
                        if d.r_be2 > 0.0 {
                            st.conductance_vars(q2[1], q2[2], 1.0 / d.r_be2);
                        }
                        st.conductance_vars(q1[2], None, GMIN);
                    }
                }
            }
            ComponentKind::Mosfet { model } => {
                let [vd, vg, vs] = pin_voltages::<3>(x, e);
                let raw = vg - vs;
                let vgs = if iteration == 1 {
                    raw
                } else {
                    note(
                        &mut limited,
                        raw,
                        devices::limit_gate(raw, junction[idx][0]),
                    )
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
            ComponentKind::Regulator { model } => {
                let (vin, vref, out) = (e.nodes[0], e.nodes[1], e.nodes[2]);
                let k = layout.branch_of[idx].expect("ramo del regolatore");
                // La corrente di ramo `i` entra dal terminale OUT (è negativa quando il
                // regolatore alimenta il carico) e arriva dal terminale IN.
                st.add(Layout::var(out), Some(k), 1.0);
                st.add(Layout::var(vin), Some(k), -1.0);
                // Corrente di riposo: entra da IN, esce dal riferimento.
                st.current(vin, vref, model.quiescent_current);
                // V(out) − V(ref) − Rout·i = f(V(in) − V(ref)), linearizzata.
                let s0 = Layout::voltage(x, vin) - Layout::voltage(x, vref);
                let (f0, df) = regulator_target(model, s0);
                st.add(Some(k), Layout::var(out), 1.0);
                st.add(Some(k), Layout::var(vref), -1.0 + df);
                st.add(Some(k), Layout::var(vin), -df);
                st.a.add(k, k, -model.output_resistance);
                st.b[k] += f0 - df * s0;
            }
            ComponentKind::LogicOutput {
                model,
                frequency,
                duty,
            } => {
                let k = layout.branch_of[idx].expect("ramo dell'uscita digitale");
                let w = model.waveform(*frequency, *duty);
                st.branch(k, a, b, model.output_resistance, mode.source_value(&w));
            }
            ComponentKind::GateDriver { model } => {
                let (vin, out, gnd) = (e.nodes[0], e.nodes[1], e.nodes[2]);
                let k = layout.branch_of[idx].expect("ramo del driver");
                let s0 = Layout::voltage(x, vin) - Layout::voltage(x, gnd);
                let (f0, df) = driver_level(model, s0);
                st.branch(k, out, gnd, model.output_resistance, f0 - df * s0);
                st.add(Some(k), Layout::var(vin), -df);
                st.add(Some(k), Layout::var(gnd), df);
            }
            ComponentKind::LogicGate { model, function } => {
                let n_in = function.inputs();
                let out = e.nodes[n_in];
                let k = layout.branch_of[idx].expect("ramo della porta");
                match logic_state(mode, idx) {
                    // Nel tempo l'uscita è il livello deciso al passo precedente: ogni
                    // porta ritarda di un passo, come il suo ritardo di propagazione.
                    Some(state) => st.branch(
                        k,
                        out,
                        GROUND,
                        model.output_resistance,
                        model.supply * state.voltage,
                    ),
                    // Nel punto di lavoro la funzione logica è "sfumata" e linearizzata.
                    None => {
                        let th = gate_threshold(model, idx);
                        let mut lv = [(0.0, 0.0); 2];
                        let mut v = [0.0; 2];
                        for i in 0..n_in {
                            // La transizione è ripida: Newton si muove al massimo di
                            // 4 larghezze per iterazione, per non saltarla avanti e indietro.
                            let raw = Layout::voltage(x, e.nodes[i]);
                            v[i] = if iteration == 1 {
                                raw
                            } else {
                                let step = 0.08 * model.supply;
                                let old = junction[idx][i];
                                note(&mut limited, raw, old + (raw - old).clamp(-step, step))
                            };
                            junction[idx][i] = v[i];
                            lv[i] = soft_level(model, th, v[i]);
                        }
                        let (a, b) = (lv[0].0, lv[1].0);
                        let g = function.eval(a, b);
                        // La funzione è lineare in ciascun ingresso: derivate esatte.
                        let dga = function.eval(1.0, b) - function.eval(0.0, b);
                        let dgb = function.eval(a, 1.0) - function.eval(a, 0.0);
                        let df = [model.supply * dga * lv[0].1, model.supply * dgb * lv[1].1];
                        let mut e0 = model.supply * g;
                        for i in 0..n_in {
                            e0 -= df[i] * v[i];
                            st.add(Some(k), Layout::var(e.nodes[i]), -df[i]);
                        }
                        st.branch(k, out, GROUND, model.output_resistance, e0);
                    }
                }
            }
            ComponentKind::FlipFlop { model } => {
                let k = layout.branch_of[idx].expect("rami del flip-flop");
                let q = logic_state(mode, idx).map_or(0.0, |s| s.voltage);
                let r = model.output_resistance;
                st.branch(k, e.nodes[2], GROUND, r, model.supply * q);
                st.branch(k + 1, e.nodes[3], GROUND, r, model.supply * (1.0 - q));
            }
            ComponentKind::Timer { model } => {
                let [vcc, gnd, _trig, _thr, dis, out] = std::array::from_fn(|i| e.nodes[i]);
                let k = layout.branch_of[idx].expect("ramo del 555");
                let q = logic_state(mode, idx).map_or(0.0, |s| s.voltage);
                // Partitore interno e consumo.
                st.conductance(vcc, gnd, 1.0 / model.divider_resistance);
                st.current(vcc, gnd, model.quiescent_current);
                // Uscita: V(out) = q·(V(vcc) − drop) + (1 − q)·V(gnd), con Rout in serie. La
                // corrente arriva dall'alimentazione quando è alta, va a massa quando è bassa.
                let ret = if q > 0.5 { vcc } else { gnd };
                st.add(Layout::var(out), Some(k), 1.0);
                st.add(Layout::var(ret), Some(k), -1.0);
                st.add(Some(k), Layout::var(out), 1.0);
                st.add(Some(k), Layout::var(vcc), -q);
                st.add(Some(k), Layout::var(gnd), -(1.0 - q));
                st.a.add(k, k, -model.output_resistance);
                st.b[k] -= q * model.high_drop;
                // Transistor di scarica: conduce quando l'uscita è bassa.
                if q < 0.5 {
                    st.conductance(dis, gnd, 1.0 / model.discharge_resistance);
                }
            }
        }
    }
    (st, limited)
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
                ComponentKind::Switch { .. }
                | ComponentKind::Lamp { .. }
                | ComponentKind::Ammeter
                | ComponentKind::Voltmeter => two(v / e
                    .kind
                    .equivalent_resistance()
                    .expect("componente resistivo")),
                ComponentKind::Potentiometer {
                    resistance,
                    position,
                } => {
                    let (ra, rb) = ComponentKind::pot_halves(*resistance, *position);
                    let [va, vw, vb] = pin_voltages::<3>(x, e);
                    let (ia, ib) = ((va - vw) / ra, (vb - vw) / rb);
                    vec![ia, -(ia + ib), ib]
                }
                ComponentKind::Battery {
                    voltage,
                    internal_resistance,
                } => two(
                    (v - mode.source_value(&electron_core::Waveform::Dc(*voltage)))
                        / internal_resistance,
                ),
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
                ComponentKind::Bjt { model } => match model.darlington {
                    None => {
                        let [vc, vb, ve] = pin_voltages::<3>(x, e);
                        devices::bjt(model, vb - ve, vb - vc).currents.to_vec()
                    }
                    Some(d) => {
                        let (q1, q2) = darlington_vars(e, layout, idx, d.input_resistance);
                        let q = |vars: [Option<usize>; 3]| {
                            let [vc, vb, ve] = vars.map(|v| value(x, v));
                            devices::bjt(model, vb - ve, vb - vc).currents
                        };
                        let (t1, t2) = (q(q1), q(q2));
                        let mut ie = t2[2];
                        if d.r_be2 > 0.0 {
                            ie += (value(x, q2[2]) - value(x, q2[1])) / d.r_be2;
                        }
                        let ic = t1[0] + t2[0];
                        vec![ic, -(ic + ie), ie]
                    }
                },
                ComponentKind::Mosfet { model } => devices::mosfet(model, pin_voltages::<3>(x, e))
                    .currents
                    .to_vec(),
                ComponentKind::OpAmp { .. } => {
                    vec![0.0, 0.0, x[layout.branch_of[idx].expect("ramo")]]
                }
                ComponentKind::Regulator { model } => {
                    let i = x[layout.branch_of[idx].expect("ramo")];
                    let iq = model.quiescent_current;
                    vec![-i + iq, -iq, i]
                }
                ComponentKind::LogicOutput { .. } => two(x[layout.branch_of[idx].expect("ramo")]),
                ComponentKind::GateDriver { .. } => {
                    let i = x[layout.branch_of[idx].expect("ramo")];
                    vec![0.0, i, -i]
                }
                ComponentKind::LogicGate { function, .. } => {
                    let mut c = vec![0.0; function.inputs()];
                    c.push(x[layout.branch_of[idx].expect("ramo")]);
                    c
                }
                ComponentKind::FlipFlop { .. } => {
                    let k = layout.branch_of[idx].expect("ramo");
                    vec![0.0, 0.0, x[k], x[k + 1]]
                }
                ComponentKind::Timer { model } => {
                    let q = logic_state(mode, idx).map_or(0.0, |s| s.voltage);
                    let [vcc, gnd, _, _, vdis, _] = pin_voltages::<6>(x, e);
                    let i_out = x[layout.branch_of[idx].expect("ramo")];
                    let i_internal =
                        (vcc - gnd) / model.divider_resistance + model.quiescent_current;
                    let i_dis = if q < 0.5 {
                        (vdis - gnd) / model.discharge_resistance
                    } else {
                        0.0
                    };
                    let (from_vcc, to_gnd) = if q > 0.5 { (i_out, 0.0) } else { (0.0, i_out) };
                    vec![
                        i_internal - from_vcc,
                        -i_internal - to_gnd - i_dis,
                        0.0,
                        0.0,
                        i_dis,
                        i_out,
                    ]
                }
            }
        })
        .collect()
}

/// Stato dei componenti con memoria (condensatori, induttori, polo dell'op-amp) dopo un
/// passo, da usare come "passo precedente" nel passo successivo.
///
/// Per porte, flip-flop e timer è invece lo stato logico deciso guardando gli ingressi in
/// questo istante (`previous` è lo stato al passo prima, `None` all'inizio):
/// - porta: `voltage` = uscita (0 o 1); nel trigger di Schmitt `current` = ingresso dopo
///   l'isteresi;
/// - flip-flop: `voltage` = Q, `current` = livello del clock, per riconoscere il fronte;
/// - timer: `voltage` = stato del latch interno (1 = uscita alta).
pub fn reactive_state(
    netlist: &Netlist,
    layout: &Layout,
    x: &[f64],
    currents: &[Vec<f64>],
    previous: Option<&[ReactiveState]>,
) -> Vec<ReactiveState> {
    let level = |v: f64, th: f64| if v > th { 1.0 } else { 0.0 };
    netlist
        .elements
        .iter()
        .enumerate()
        .map(|(idx, e)| match &e.kind {
            ComponentKind::LogicGate { model, function } => {
                let v = |i: usize| Layout::voltage(x, e.nodes[i]);
                if *function == GateFunction::SchmittNot {
                    let half = model.hysteresis / 2.0;
                    let vin = v(0);
                    let input = if vin > model.threshold + half {
                        1.0
                    } else if vin < model.threshold - half {
                        0.0
                    } else {
                        previous.map_or(level(vin, model.threshold), |p| p[idx].current)
                    };
                    ReactiveState {
                        voltage: 1.0 - input,
                        current: input,
                    }
                } else {
                    let th = gate_threshold(model, idx);
                    let a = level(v(0), th);
                    let b = if function.inputs() > 1 {
                        level(v(1), th)
                    } else {
                        0.0
                    };
                    ReactiveState {
                        voltage: function.eval(a, b),
                        current: 0.0,
                    }
                }
            }
            ComponentKind::FlipFlop { model } => {
                let d = level(Layout::voltage(x, e.nodes[0]), model.threshold);
                let clk = level(Layout::voltage(x, e.nodes[1]), model.threshold);
                let q = match previous {
                    Some(p) if p[idx].current < 0.5 && clk > 0.5 => d,
                    Some(p) => p[idx].voltage,
                    None => 0.0,
                };
                ReactiveState {
                    voltage: q,
                    current: clk,
                }
            }
            ComponentKind::Timer { .. } => {
                let [vcc, gnd, trig, thr, _, _] = pin_voltages::<6>(x, e);
                let span = vcc - gnd;
                // Il trigger ha la precedenza sulla soglia, come nel 555 vero.
                let q = if trig < gnd + span / 3.0 {
                    1.0
                } else if thr > gnd + 2.0 * span / 3.0 {
                    0.0
                } else {
                    previous.map_or(0.0, |p| p[idx].voltage)
                };
                ReactiveState {
                    voltage: q,
                    current: 0.0,
                }
            }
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
