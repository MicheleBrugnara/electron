//! Estrazione della netlist: dallo schema disegnato ai nodi elettrici.
//!
//! Due punti appartengono allo stesso nodo se sono collegati da un filo, se coincidono,
//! oppure se uno giace sul tratto di un filo (collegamento "a T").

use std::collections::{BTreeMap, BTreeSet};

use crate::component::ComponentKind;
use crate::schematic::{ComponentId, Point, Schematic};

/// Indice di un nodo. Il nodo 0 è sempre la massa.
pub type NodeId = usize;

/// Il nodo di riferimento (massa, 0 V).
pub const GROUND: NodeId = 0;

/// Un elemento della netlist: un componente con i nodi a cui sono collegati i suoi terminali.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub component: ComponentId,
    pub name: String,
    pub kind: ComponentKind,
    pub nodes: Vec<NodeId>,
}

/// Il circuito pronto per il simulatore.
#[derive(Debug, Clone, PartialEq)]
pub struct Netlist {
    /// Numero di nodi, massa compresa.
    pub node_count: usize,
    pub elements: Vec<Element>,
    /// Nodo di ogni punto significativo dello schema (terminali ed estremi dei fili).
    pub point_nodes: BTreeMap<Point, NodeId>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NetlistError {
    #[error("Il circuito non ha una massa: aggiungi il simbolo di massa per fissare il riferimento a 0 V.")]
    MissingGround,
    #[error("Il circuito è vuoto.")]
    Empty,
}

impl Netlist {
    /// Costruisce la netlist da uno schema.
    pub fn from_schematic(s: &Schematic) -> Result<Netlist, NetlistError> {
        let electrical: Vec<_> = s
            .components
            .iter()
            .filter(|c| !matches!(c.kind, ComponentKind::Ground))
            .collect();
        if electrical.is_empty() {
            return Err(NetlistError::Empty);
        }

        // Tutti i punti di interesse.
        let mut points: BTreeSet<Point> = BTreeSet::new();
        for c in &s.components {
            points.extend(c.pins());
        }
        for w in &s.wires {
            points.insert(w.a);
            points.insert(w.b);
        }
        let points: Vec<Point> = points.into_iter().collect();
        let index: BTreeMap<Point, usize> =
            points.iter().enumerate().map(|(i, &p)| (p, i)).collect();

        let mut uf = UnionFind::new(points.len());
        for w in &s.wires {
            let a = index[&w.a];
            uf.union(a, index[&w.b]);
            for (i, &p) in points.iter().enumerate() {
                if w.contains(p) {
                    uf.union(a, i);
                }
            }
        }

        // La classe che contiene un simbolo di massa diventa il nodo 0.
        let ground_roots: BTreeSet<usize> = s
            .components
            .iter()
            .filter(|c| matches!(c.kind, ComponentKind::Ground))
            .map(|c| uf.find(index[&c.pins()[0]]))
            .collect();
        if ground_roots.is_empty() {
            return Err(NetlistError::MissingGround);
        }

        let mut root_to_node: BTreeMap<usize, NodeId> = BTreeMap::new();
        for &r in &ground_roots {
            root_to_node.insert(r, GROUND);
        }
        let mut next = 1;
        let mut point_nodes = BTreeMap::new();
        for (i, &p) in points.iter().enumerate() {
            let r = uf.find(i);
            let node = *root_to_node.entry(r).or_insert_with(|| {
                next += 1;
                next - 1
            });
            point_nodes.insert(p, node);
        }

        let elements = electrical
            .into_iter()
            .map(|c| Element {
                component: c.id,
                name: c.name.clone(),
                kind: c.kind.clone(),
                nodes: c.pins().iter().map(|p| point_nodes[p]).collect(),
            })
            .collect();

        Ok(Netlist {
            node_count: next,
            elements,
            point_nodes,
        })
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::Waveform;
    use crate::schematic::Rotation;

    /// Partitore: V1 verticale a sinistra, R1 e R2 in serie, massa in basso.
    fn partitore() -> Schematic {
        let mut s = Schematic::new();
        // V1 tra (0,0) [+] e (0,4) [-]
        s.add(
            ComponentKind::VoltageSource {
                waveform: Waveform::Dc(10.0),
            },
            Point::new(0, 2),
            Rotation::R90,
        );
        // R1 tra (4,0) e (8,0)
        s.add(
            ComponentKind::Resistor { resistance: 1000.0 },
            Point::new(6, 0),
            Rotation::R0,
        );
        // R2 tra (8,0) e (8,4)
        s.add(
            ComponentKind::Resistor { resistance: 1000.0 },
            Point::new(8, 2),
            Rotation::R90,
        );
        s.add(ComponentKind::Ground, Point::new(0, 4), Rotation::R0);
        s.add_wire(Point::new(0, 0), Point::new(4, 0));
        s.add_wire(Point::new(0, 4), Point::new(8, 4));
        s
    }

    #[test]
    fn nodi_del_partitore() {
        let n = Netlist::from_schematic(&partitore()).unwrap();
        assert_eq!(n.node_count, 3);
        assert_eq!(n.elements.len(), 3);
        let v1 = &n.elements[0].nodes;
        assert_eq!(v1[1], GROUND);
        let r1 = &n.elements[1].nodes;
        let r2 = &n.elements[2].nodes;
        assert_eq!(r1[0], v1[0]);
        assert_eq!(r1[1], r2[0]);
        assert_eq!(r2[1], GROUND);
    }

    #[test]
    fn collegamento_a_t() {
        let mut s = Schematic::new();
        s.add(ComponentKind::Ground, Point::new(0, 0), Rotation::R0);
        s.add(
            ComponentKind::Resistor { resistance: 1.0 },
            Point::new(3, 2),
            Rotation::R90,
        );
        // Filo da (0,0) a (6,0); il resistore tocca il filo a metà, in (3,0).
        s.add_wire(Point::new(0, 0), Point::new(6, 0));
        let n = Netlist::from_schematic(&s).unwrap();
        assert_eq!(n.elements[0].nodes[0], GROUND);
    }

    #[test]
    fn senza_massa() {
        let mut s = partitore();
        s.components
            .retain(|c| !matches!(c.kind, ComponentKind::Ground));
        assert_eq!(
            Netlist::from_schematic(&s),
            Err(NetlistError::MissingGround)
        );
    }
}
