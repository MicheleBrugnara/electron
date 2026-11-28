//! Analisi AC (di piccolo segnale): la risposta in frequenza del circuito linearizzato
//! attorno al punto di lavoro, quella che si disegna nel diagramma di Bode.
//!
//! Il sistema è `(G + jωC)·x = b`: `G` è la matrice di Newton-Raphson nel punto di lavoro
//! (le conduttanze di piccolo segnale di diodi e transistor ci sono già), `C` raccoglie
//! condensatori, induttori e il polo dell'op-amp. Per usare il risolutore reale, il sistema
//! complesso si scrive come sistema reale grande il doppio:
//!
//! ```text
//! [ G  −ωC ] [xr]   [br]
//! [ ωC   G ] [xi] = [bi]
//! ```

use electron_core::{ComponentKind, Netlist, NodeId};

use crate::engine::{self, Mode};
use crate::linalg::{self, Matrix};
use crate::mna::Layout;
use crate::SimError;

/// Parametri dello sweep in frequenza (logaritmico).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcParams {
    /// Frequenza iniziale (Hz).
    pub f_start: f64,
    /// Frequenza finale (Hz).
    pub f_stop: f64,
    /// Punti per decade.
    pub points_per_decade: usize,
}

/// Risultato dell'analisi AC.
#[derive(Debug, Clone, PartialEq)]
pub struct AcSweep {
    pub frequencies: Vec<f64>,
    /// Per ogni frequenza, la tensione complessa (parte reale, parte immaginaria) di ogni
    /// nodo, con un segnale d'ingresso di 1 V (o 1 A) sul generatore scelto.
    pub node_voltages: Vec<Vec<(f64, f64)>>,
    /// Per ogni frequenza, l'impedenza complessa (Ω) che il circuito presenta al
    /// generatore d'ingresso (per le uscite digitali comprende la loro resistenza).
    pub input_impedance: Vec<(f64, f64)>,
}

impl AcSweep {
    /// Guadagno in dB e fase in gradi del nodo `node` rispetto all'ingresso.
    pub fn bode(&self, node: NodeId) -> Vec<(f64, f64)> {
        let mut out = Vec::with_capacity(self.frequencies.len());
        let mut previous: Option<f64> = None;
        for v in &self.node_voltages {
            let (re, im) = v[node];
            let mag = re.hypot(im);
            let db = 20.0 * mag.max(1e-30).log10();
            // Fase "srotolata": senza salti di 360° tra un punto e l'altro.
            let mut phase = im.atan2(re).to_degrees();
            if let Some(p) = previous {
                while phase - p > 180.0 {
                    phase -= 360.0;
                }
                while phase - p < -180.0 {
                    phase += 360.0;
                }
            }
            previous = Some(phase);
            out.push((db, phase));
        }
        out
    }
}

/// Analisi AC con il segnale applicato al generatore `source` (indice nella netlist). Gli
/// altri generatori restano al loro valore DC per il punto di lavoro e sono spenti per il
/// piccolo segnale.
pub fn ac_sweep(netlist: &Netlist, source: usize, params: &AcParams) -> Result<AcSweep, SimError> {
    let AcParams {
        f_start,
        f_stop,
        points_per_decade,
    } = *params;
    if !(f_start > 0.0 && f_stop > f_start && points_per_decade > 0) {
        return Err(SimError::InvalidAnalysis(
            "le frequenze devono essere positive, con la finale maggiore dell'iniziale".into(),
        ));
    }
    let Some(src) = netlist.elements.get(source) else {
        return Err(SimError::InvalidAnalysis(
            "generatore d'ingresso inesistente".into(),
        ));
    };
    engine::validate(netlist)?;
    let layout = Layout::new(netlist);
    let (x0, _) = crate::dc_solution(netlist, &layout)?;

    // Matrice G: il sistema di Newton nel punto di lavoro, senza limitazioni.
    let mut junction = engine::initial_junctions(netlist, &layout, &x0);
    let dc = Mode::Dc { source_scale: 1.0 };
    let (st, _) = engine::assemble(netlist, &layout, dc, &x0, 1, &mut junction);
    let g = st.a;
    let n = layout.size;

    // Matrice C (moltiplica jω).
    let mut c = vec![vec![0.0; n]; n];
    let mut add = |r: Option<usize>, col: Option<usize>, v: f64| {
        if let (Some(r), Some(col)) = (r, col) {
            c[r][col] += v;
        }
    };
    for (idx, e) in netlist.elements.iter().enumerate() {
        let va = Layout::var(e.nodes[0]);
        let vb = e.nodes.get(1).and_then(|&b| Layout::var(b));
        match &e.kind {
            ComponentKind::Capacitor { capacitance } => {
                add(va, va, *capacitance);
                add(vb, vb, *capacitance);
                add(va, vb, -capacitance);
                add(vb, va, -capacitance);
            }
            ComponentKind::Inductor { inductance } => {
                // Ramo: V(a) − V(b) − jωL·i = 0.
                let k = layout.branch_of[idx];
                add(k, k, -inductance);
            }
            ComponentKind::OpAmp { model } => {
                // Polo dominante: (1 + jωτ)·y = A0·(V+ − V−).
                let ki = layout.internal_of[idx];
                add(ki, ki, engine::opamp_tau(model));
            }
            _ => {}
        }
    }

    // Termine noto: 1 V (o 1 A) sul generatore d'ingresso.
    let mut b = vec![0.0; n];
    match &src.kind {
        ComponentKind::VoltageSource { .. } | ComponentKind::LogicOutput { .. } => {
            let k = layout.branch_of[source].expect("ramo del generatore");
            b[k] = 1.0;
        }
        ComponentKind::CurrentSource { .. } => {
            // 1 A che esce dal terminale 0 verso il circuito.
            if let Some(a) = Layout::var(src.nodes[0]) {
                b[a] += 1.0;
            }
            if let Some(m) = Layout::var(src.nodes[1]) {
                b[m] -= 1.0;
            }
        }
        _ => {
            return Err(SimError::InvalidAnalysis(format!(
                "{} non è un generatore: scegli un generatore come ingresso",
                src.name
            )))
        }
    }

    let decades = (f_stop / f_start).log10();
    let count = ((decades * points_per_decade as f64).ceil() as usize).max(1) + 1;
    let mut out = AcSweep {
        frequencies: Vec::with_capacity(count),
        node_voltages: Vec::with_capacity(count),
        input_impedance: Vec::with_capacity(count),
    };
    for i in 0..count {
        let f = f_start * 10f64.powf(decades * i as f64 / (count - 1) as f64);
        let w = 2.0 * std::f64::consts::PI * f;
        let mut big = Matrix::zeros(2 * n);
        for (r, c_row) in c.iter().enumerate() {
            for (col, &c_rc) in c_row.iter().enumerate() {
                let gv = g.get(r, col);
                let cv = w * c_rc;
                if gv != 0.0 {
                    big.add(r, col, gv);
                    big.add(n + r, n + col, gv);
                }
                if cv != 0.0 {
                    big.add(r, n + col, -cv);
                    big.add(n + r, col, cv);
                }
            }
        }
        let mut rhs = vec![0.0; 2 * n];
        rhs[..n].copy_from_slice(&b);
        let sol = linalg::solve(big, rhs).map_err(|_| SimError::Singular)?;
        let volts = (0..netlist.node_count)
            .map(|node| match Layout::var(node) {
                Some(i) => (sol[i], sol[n + i]),
                None => (0.0, 0.0),
            })
            .collect();
        let z = match layout.branch_of[source] {
            // Con 1 V applicato, Z = −1 / I (la corrente di ramo entra dal +).
            Some(k) => {
                let (ir, ii) = (sol[k], sol[n + k]);
                let d = ir * ir + ii * ii;
                if d > 0.0 {
                    (-ir / d, ii / d)
                } else {
                    (f64::INFINITY, 0.0)
                }
            }
            // Con 1 A iniettato, Z = V(+) − V(−).
            None => {
                let v = |node: NodeId| match Layout::var(node) {
                    Some(i) => (sol[i], sol[n + i]),
                    None => (0.0, 0.0),
                };
                let (a, m) = (v(src.nodes[0]), v(src.nodes[1]));
                (a.0 - m.0, a.1 - m.1)
            }
        };
        out.frequencies.push(f);
        out.node_voltages.push(volts);
        out.input_impedance.push(z);
    }
    Ok(out)
}
