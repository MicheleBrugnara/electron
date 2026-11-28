//! Corrente in ogni tratto di filo, per animarla sullo schema.
//!
//! Il simulatore dà le correnti nei terminali dei componenti. Su ogni rete di fili si
//! applica Kirchhoff: i fili di una rete formano (quasi sempre) un albero, e la corrente in
//! ogni tratto è la somma di quelle che entrano dai terminali "a valle" di quel tratto.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use electron_core::{ComponentKind, Netlist, Point, Schematic};

/// Un tratto di filo percorso dalla corrente `current` (A) da `from` verso `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flow {
    pub from: Point,
    pub to: Point,
    pub current: f64,
}

/// Corrente in ogni tratto dei fili. `terminal_currents` sono le correnti che entrano in
/// ogni terminale di ogni elemento della netlist, come le dà il simulatore.
pub fn wire_flows(
    schematic: &Schematic,
    netlist: &Netlist,
    terminal_currents: &[Vec<f64>],
) -> Vec<Flow> {
    // Corrente che ogni punto riceve dai componenti (positiva se il componente la spinge
    // nel filo) e punti di massa.
    let mut injection: BTreeMap<Point, f64> = BTreeMap::new();
    let grounds: BTreeSet<Point> = schematic
        .components
        .iter()
        .filter(|c| matches!(c.kind, ComponentKind::Ground))
        .flat_map(|c| c.pins())
        .collect();
    for (e, currents) in netlist.elements.iter().zip(terminal_currents) {
        let Some(c) = schematic.component(e.component) else {
            continue;
        };
        for (p, i) in c.pins().into_iter().zip(currents) {
            *injection.entry(p).or_default() -= i;
        }
    }

    // I fili si spezzano nei punti in cui tocca un terminale o l'estremo di un altro filo.
    let mut special: BTreeSet<Point> = injection.keys().copied().collect();
    special.extend(grounds.iter().copied());
    for w in &schematic.wires {
        special.insert(w.a);
        special.insert(w.b);
    }
    let mut edges: Vec<(Point, Point)> = Vec::new();
    for w in &schematic.wires {
        let mut on: Vec<Point> = special.iter().copied().filter(|&p| w.contains(p)).collect();
        let key = |p: &Point| (p.x - w.a.x).abs() + (p.y - w.a.y).abs();
        on.sort_by_key(key);
        on.dedup();
        edges.extend(on.windows(2).map(|pair| (pair[0], pair[1])));
    }

    let mut adjacency: BTreeMap<Point, Vec<(Point, usize)>> = BTreeMap::new();
    for (k, &(a, b)) in edges.iter().enumerate() {
        adjacency.entry(a).or_default().push((b, k));
        adjacency.entry(b).or_default().push((a, k));
    }

    // Albero di ricoprimento di ogni rete, partendo da una massa se c'è: lì va a finire
    // la corrente che passa "attraverso la massa" verso altri simboli di massa.
    let mut parent: BTreeMap<Point, (Point, usize)> = BTreeMap::new();
    let mut visited: BTreeSet<Point> = BTreeSet::new();
    let mut order: Vec<Point> = Vec::new();
    let roots = grounds.iter().chain(adjacency.keys());
    for &root in roots {
        if !adjacency.contains_key(&root) || !visited.insert(root) {
            continue;
        }
        let mut queue = VecDeque::from([root]);
        while let Some(p) = queue.pop_front() {
            order.push(p);
            for &(q, k) in &adjacency[&p] {
                if visited.insert(q) {
                    parent.insert(q, (p, k));
                    queue.push_back(q);
                }
            }
        }
    }

    // Dalle foglie verso la radice: la corrente in un tratto è la somma delle iniezioni
    // nel sottoalbero sotto di esso.
    let mut subtree: BTreeMap<Point, f64> = BTreeMap::new();
    let mut flows = Vec::new();
    for &p in order.iter().rev() {
        let total =
            subtree.get(&p).copied().unwrap_or(0.0) + injection.get(&p).copied().unwrap_or(0.0);
        if let Some(&(up, _)) = parent.get(&p) {
            *subtree.entry(up).or_default() += total;
            flows.push(Flow {
                from: p,
                to: up,
                current: total,
            });
        }
    }
    flows
}

#[cfg(test)]
mod tests {
    use super::*;
    use electron_core::{Rotation, Waveform};

    #[test]
    fn la_corrente_gira_nel_circuito() {
        // 10 V su 1 kΩ: 10 mA che escono dal + del generatore, passano nella resistenza e
        // tornano al −.
        let mut s = Schematic::new();
        s.add(
            ComponentKind::VoltageSource {
                waveform: Waveform::Dc(10.0),
            },
            Point::new(0, 2),
            Rotation::R90,
        );
        s.add(ComponentKind::Ground, Point::new(0, 6), Rotation::R0);
        s.add(
            ComponentKind::Resistor { resistance: 1e3 },
            Point::new(6, 2),
            Rotation::R90,
        );
        // + in (0, 0), − in (0, 4); resistenza da (6, 0) a (6, 4).
        s.add_wire(Point::new(0, 0), Point::new(6, 0));
        s.add_wire(Point::new(0, 4), Point::new(0, 6));
        s.add_wire(Point::new(0, 6), Point::new(6, 6));
        s.add_wire(Point::new(6, 6), Point::new(6, 4));
        let n = Netlist::from_schematic(&s).unwrap();
        let op = electron_sim::operating_point(&n).unwrap();
        let flows = wire_flows(&s, &n, &op.terminal_currents);
        let along = |a: Point, b: Point| {
            flows
                .iter()
                .find_map(|f| {
                    if (f.from, f.to) == (a, b) {
                        Some(f.current)
                    } else if (f.from, f.to) == (b, a) {
                        Some(-f.current)
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        // In alto la corrente va dal generatore verso la resistenza.
        assert!((along(Point::new(0, 0), Point::new(6, 0)) - 10e-3).abs() < 1e-9);
        // In basso torna dalla resistenza verso il generatore.
        assert!((along(Point::new(6, 6), Point::new(0, 6)) - 10e-3).abs() < 1e-9);
        assert!((along(Point::new(0, 6), Point::new(0, 4)) - 10e-3).abs() < 1e-9);
    }

    #[test]
    fn due_simboli_di_massa_separati() {
        // Il generatore e la resistenza hanno ognuno la sua massa, senza un filo tra le
        // due: la corrente "passa dalla massa" e i fili verso le masse la portano.
        let mut s = Schematic::new();
        s.add(
            ComponentKind::VoltageSource {
                waveform: Waveform::Dc(5.0),
            },
            Point::new(0, 2),
            Rotation::R90,
        );
        s.add(ComponentKind::Ground, Point::new(0, 6), Rotation::R0);
        s.add(
            ComponentKind::Resistor { resistance: 500.0 },
            Point::new(6, 2),
            Rotation::R90,
        );
        s.add(ComponentKind::Ground, Point::new(6, 6), Rotation::R0);
        s.add_wire(Point::new(0, 0), Point::new(6, 0));
        s.add_wire(Point::new(0, 4), Point::new(0, 6));
        s.add_wire(Point::new(6, 4), Point::new(6, 6));
        let n = Netlist::from_schematic(&s).unwrap();
        let op = electron_sim::operating_point(&n).unwrap();
        let flows = wire_flows(&s, &n, &op.terminal_currents);
        for f in &flows {
            assert!((f.current.abs() - 10e-3).abs() < 1e-9, "{f:?}");
        }
        // Dalla resistenza verso la sua massa.
        let down = flows
            .iter()
            .find(|f| f.from == Point::new(6, 4) || f.to == Point::new(6, 4))
            .unwrap();
        let toward_ground = if down.to == Point::new(6, 6) {
            down.current
        } else {
            -down.current
        };
        assert!(toward_ground > 0.0);
    }
}
