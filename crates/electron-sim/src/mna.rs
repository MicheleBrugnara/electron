//! Costruzione del sistema MNA (analisi nodale modificata).
//!
//! Le incognite sono, nell'ordine:
//! 1. le tensioni dei nodi diversi dalla massa (il nodo `k` corrisponde all'incognita `k - 1`);
//! 2. le correnti di ramo dei generatori di tensione e degli induttori.
//!
//! Ogni riga di nodo esprime la legge di Kirchhoff delle correnti: la somma delle correnti
//! che **escono** dal nodo attraverso i componenti è uguale alla corrente iniettata dai
//! generatori. Ogni riga di ramo esprime la relazione tensione-corrente del componente.

use electron_core::{ComponentKind, Netlist, NodeId, GROUND};

use crate::linalg::Matrix;

/// Conduttanza minima verso massa aggiunta a ogni nodo (come GMIN in SPICE). Evita che un
/// nodo isolato, ad esempio tra due condensatori in DC, renda il sistema singolare.
pub const GMIN: f64 = 1e-12;

/// Dove si trovano le incognite di un circuito.
#[derive(Debug, Clone)]
pub struct Layout {
    /// Numero di nodi diversi dalla massa.
    pub nodes: usize,
    /// Per ogni elemento della netlist, l'indice della sua corrente di ramo (se ne ha una).
    pub branch_of: Vec<Option<usize>>,
    /// Per ogni elemento, l'indice della prima delle sue variabili interne (se ne ha): per
    /// l'op-amp è l'uscita "senza limiti", prima della saturazione; per il Darlington sono
    /// la tensione tra i due transistor e, se c'è la resistenza d'ingresso, la base interna.
    pub internal_of: Vec<Option<usize>>,
    /// Numero totale di incognite.
    pub size: usize,
}

impl Layout {
    pub fn new(netlist: &Netlist) -> Self {
        let nodes = netlist.node_count - 1;
        let mut next = nodes;
        let mut branch_of = Vec::new();
        let mut internal_of = Vec::new();
        for e in &netlist.elements {
            let mut take = || {
                next += 1;
                Some(next - 1)
            };
            match e.kind {
                ComponentKind::VoltageSource { .. }
                | ComponentKind::Inductor { .. }
                | ComponentKind::Regulator { .. }
                | ComponentKind::LogicOutput { .. }
                | ComponentKind::GateDriver { .. }
                | ComponentKind::LogicGate { .. }
                | ComponentKind::Timer { .. } => {
                    branch_of.push(take());
                    internal_of.push(None);
                }
                // Due rami consecutivi: Q e Q̄.
                ComponentKind::FlipFlop { .. } => {
                    branch_of.push(take());
                    take();
                    internal_of.push(None);
                }
                ComponentKind::OpAmp { .. } => {
                    branch_of.push(take());
                    internal_of.push(take());
                }
                ComponentKind::Bjt {
                    model:
                        electron_core::BjtModel {
                            darlington: Some(d),
                            ..
                        },
                } => {
                    branch_of.push(None);
                    let first = take();
                    if d.input_resistance > 0.0 {
                        take();
                    }
                    internal_of.push(first);
                }
                _ => {
                    branch_of.push(None);
                    internal_of.push(None);
                }
            }
        }
        Layout {
            nodes,
            branch_of,
            internal_of,
            size: next,
        }
    }

    /// Indice dell'incognita di tensione di un nodo; la massa non ha incognita.
    pub fn var(node: NodeId) -> Option<usize> {
        if node == GROUND {
            None
        } else {
            Some(node - 1)
        }
    }

    /// Tensione di un nodo letta dal vettore delle incognite.
    pub fn voltage(x: &[f64], node: NodeId) -> f64 {
        Self::var(node).map_or(0.0, |i| x[i])
    }
}

/// Il sistema `A x = b` in costruzione.
pub struct Stamper {
    pub a: Matrix,
    pub b: Vec<f64>,
}

impl Stamper {
    pub fn new(layout: &Layout) -> Self {
        let mut s = Stamper {
            a: Matrix::zeros(layout.size),
            b: vec![0.0; layout.size],
        };
        for i in 0..layout.nodes {
            s.a.add(i, i, GMIN);
        }
        s
    }

    /// Conduttanza `g` tra i nodi `n1` e `n2`.
    pub fn conductance(&mut self, n1: NodeId, n2: NodeId, g: f64) {
        self.conductance_vars(Layout::var(n1), Layout::var(n2), g);
    }

    /// Conduttanza `g` tra due incognite di tensione (`None` è la massa).
    pub fn conductance_vars(&mut self, v1: Option<usize>, v2: Option<usize>, g: f64) {
        if let Some(i) = v1 {
            self.a.add(i, i, g);
        }
        if let Some(j) = v2 {
            self.a.add(j, j, g);
        }
        if let (Some(i), Some(j)) = (v1, v2) {
            self.a.add(i, j, -g);
            self.a.add(j, i, -g);
        }
    }

    /// Generatore di corrente ideale che preleva `i` dal nodo `from` e la inietta nel nodo `to`.
    pub fn current(&mut self, from: NodeId, to: NodeId, i: f64) {
        if let Some(f) = Layout::var(from) {
            self.b[f] -= i;
        }
        if let Some(t) = Layout::var(to) {
            self.b[t] += i;
        }
    }

    /// Aggiunge `v` all'elemento (riga, colonna) se entrambe le incognite esistono.
    pub fn add(&mut self, row: Option<usize>, col: Option<usize>, v: f64) {
        if let (Some(r), Some(c)) = (row, col) {
            self.a.add(r, c, v);
        }
    }

    /// Componente non lineare a più terminali, linearizzato attorno alle tensioni `v0`:
    /// `I_i ≈ I_i(v0) + Σ_j g[i][j]·(V_j − V_j(v0))`, dove `I_i` è la corrente che entra
    /// nel terminale `i`, cioè che esce dal nodo a cui è collegato.
    pub fn device<const N: usize>(
        &mut self,
        nodes: &[NodeId],
        currents: [f64; N],
        g: [[f64; N]; N],
        v0: [f64; N],
    ) {
        let vars: [Option<usize>; N] = std::array::from_fn(|i| Layout::var(nodes[i]));
        self.device_vars(vars, currents, g, v0);
    }

    /// Come [`Stamper::device`], ma con i terminali dati come incognite di tensione, così
    /// da poter usare anche i nodi interni di un componente.
    pub fn device_vars<const N: usize>(
        &mut self,
        vars: [Option<usize>; N],
        currents: [f64; N],
        g: [[f64; N]; N],
        v0: [f64; N],
    ) {
        for i in 0..N {
            let Some(row) = vars[i] else {
                continue;
            };
            let mut rhs = currents[i];
            for j in 0..N {
                rhs -= g[i][j] * v0[j];
                if let Some(col) = vars[j] {
                    self.a.add(row, col, g[i][j]);
                }
            }
            self.b[row] -= rhs;
        }
    }

    /// Ramo `k` tra `p` e `n`, con la corrente di ramo che entra in `p` ed esce da `n`
    /// attraverso il componente. Equazione del ramo: `V(p) − V(n) − r·i = e`.
    pub fn branch(&mut self, k: usize, p: NodeId, n: NodeId, r: f64, e: f64) {
        if let Some(i) = Layout::var(p) {
            self.a.add(i, k, 1.0);
            self.a.add(k, i, 1.0);
        }
        if let Some(j) = Layout::var(n) {
            self.a.add(j, k, -1.0);
            self.a.add(k, j, -1.0);
        }
        if r != 0.0 {
            self.a.add(k, k, -r);
        }
        self.b[k] += e;
    }
}
