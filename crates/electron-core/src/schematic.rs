//! Lo schema elettrico: componenti posizionati su una griglia e fili che li collegano.

use serde::{Deserialize, Serialize};

use crate::component::ComponentKind;

/// Punto della griglia dello schema (unità di griglia, non pixel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }
}

impl std::ops::Add for Point {
    type Output = Point;
    fn add(self, o: Point) -> Point {
        Point::new(self.x + o.x, self.y + o.y)
    }
}

/// Rotazione di un componente a scatti di 90° in senso orario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    R0,
    R90,
    R180,
    R270,
}

impl Rotation {
    /// La rotazione successiva (+90°).
    pub fn next(self) -> Rotation {
        match self {
            Rotation::R0 => Rotation::R90,
            Rotation::R90 => Rotation::R180,
            Rotation::R180 => Rotation::R270,
            Rotation::R270 => Rotation::R0,
        }
    }

    /// Ruota un vettore della griglia. L'asse y punta verso il basso, come sullo schermo.
    pub fn apply(self, p: Point) -> Point {
        match self {
            Rotation::R0 => p,
            Rotation::R90 => Point::new(-p.y, p.x),
            Rotation::R180 => Point::new(-p.x, -p.y),
            Rotation::R270 => Point::new(p.y, -p.x),
        }
    }
}

/// Identificatore stabile di un componente all'interno dello schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ComponentId(pub u32);

/// Un componente posizionato nello schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: ComponentId,
    /// Nome mostrato, ad esempio "R1".
    pub name: String,
    pub kind: ComponentKind,
    /// Centro del componente sulla griglia.
    pub position: Point,
    #[serde(default)]
    pub rotation: Rotation,
}

/// Distanza dei terminali dal centro per i componenti a due terminali.
pub const HALF_LENGTH: i32 = 2;

impl Component {
    /// Posizione dei terminali sulla griglia, nell'ordine definito da [`ComponentKind`].
    pub fn pins(&self) -> Vec<Point> {
        let offsets: &[Point] = match &self.kind {
            ComponentKind::Ground => &[Point::new(0, 0)],
            // Collettore/drain in alto a destra, base/gate a sinistra, emettitore/source in basso.
            ComponentKind::Bjt { .. } | ComponentKind::Mosfet { .. } => {
                &[Point::new(1, -2), Point::new(-2, 0), Point::new(1, 2)]
            }
            // Ingresso + in basso a sinistra, − in alto a sinistra, uscita a destra.
            ComponentKind::OpAmp { .. } => {
                &[Point::new(-3, 1), Point::new(-3, -1), Point::new(3, 0)]
            }
            // Ingresso a sinistra, riferimento in basso, uscita a destra.
            ComponentKind::Regulator { .. } => {
                &[Point::new(-3, 0), Point::new(0, 2), Point::new(3, 0)]
            }
            // Estremi a sinistra e a destra, cursore in alto.
            ComponentKind::Potentiometer { .. } => {
                &[Point::new(-2, 0), Point::new(0, -2), Point::new(2, 0)]
            }
            // Ingresso a sinistra, uscita a destra, massa in basso.
            ComponentKind::GateDriver { .. } => {
                &[Point::new(-3, 0), Point::new(3, 0), Point::new(0, 2)]
            }
            ComponentKind::LogicGate { function, .. } if function.inputs() == 1 => {
                &[Point::new(-3, 0), Point::new(3, 0)]
            }
            // Ingressi A e B a sinistra, uscita a destra.
            ComponentKind::LogicGate { .. } => {
                &[Point::new(-3, -1), Point::new(-3, 1), Point::new(3, 0)]
            }
            // D e CLK a sinistra, Q e Q̄ a destra.
            ComponentKind::FlipFlop { .. } => &[
                Point::new(-3, -1),
                Point::new(-3, 1),
                Point::new(3, -1),
                Point::new(3, 1),
            ],
            // VCC in alto, GND in basso, a sinistra DIS, THR e TRIG dall'alto in basso
            // (così l'astabile si disegna senza incroci), OUT a destra.
            ComponentKind::Timer { .. } => &[
                Point::new(0, -4),
                Point::new(0, 4),
                Point::new(-4, 2),
                Point::new(-4, 0),
                Point::new(-4, -2),
                Point::new(4, 0),
            ],
            _ => &[Point::new(-HALF_LENGTH, 0), Point::new(HALF_LENGTH, 0)],
        };
        offsets
            .iter()
            .map(|&o| self.position + self.rotation.apply(o))
            .collect()
    }
}

/// Un filo rettilineo tra due punti della griglia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    pub a: Point,
    pub b: Point,
}

impl Wire {
    pub fn new(a: Point, b: Point) -> Self {
        Wire { a, b }
    }

    /// Vero se `p` giace sul segmento (estremi compresi).
    pub fn contains(&self, p: Point) -> bool {
        let (ax, ay, bx, by) = (
            self.a.x as i64,
            self.a.y as i64,
            self.b.x as i64,
            self.b.y as i64,
        );
        let (px, py) = (p.x as i64, p.y as i64);
        let cross = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
        cross == 0 && px >= ax.min(bx) && px <= ax.max(bx) && py >= ay.min(by) && py <= ay.max(by)
    }
}

/// Lo schema completo, cioè quello che viene salvato su file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Schematic {
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    #[serde(default)]
    next_id: u32,
    /// Il cartiglio (titolo, autore, revisione...) per i disegni in PDF.
    #[serde(default)]
    pub title_block: crate::TitleBlock,
}

impl Schematic {
    pub fn new() -> Self {
        Self::default()
    }

    /// Quanti collegamenti arrivano in ogni punto (terminali, estremi e tratti dei fili):
    /// tre o più fanno una giunzione, uno solo un terminale scollegato.
    pub fn connection_counts(&self) -> std::collections::BTreeMap<Point, usize> {
        let mut counts: std::collections::BTreeMap<Point, usize> = Default::default();
        for c in &self.components {
            for p in c.pins() {
                *counts.entry(p).or_default() += 1;
            }
        }
        for w in &self.wires {
            *counts.entry(w.a).or_default() += 1;
            *counts.entry(w.b).or_default() += 1;
        }
        let points: Vec<Point> = counts.keys().copied().collect();
        for w in &self.wires {
            for &p in &points {
                if p != w.a && p != w.b && w.contains(p) {
                    *counts.entry(p).or_default() += 2;
                }
            }
        }
        counts
    }

    /// Aggiunge un componente con un nome automatico (R1, R2, ...) e ne restituisce l'id.
    pub fn add(&mut self, kind: ComponentKind, position: Point, rotation: Rotation) -> ComponentId {
        let id = ComponentId(self.next_id);
        self.next_id += 1;
        let name = self.next_name(&kind);
        self.components.push(Component {
            id,
            name,
            kind,
            position,
            rotation,
        });
        id
    }

    /// Aggiunge un filo. I fili di lunghezza zero vengono ignorati.
    pub fn add_wire(&mut self, a: Point, b: Point) {
        if a != b {
            self.wires.push(Wire::new(a, b));
        }
    }

    pub fn component(&self, id: ComponentId) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn component_mut(&mut self, id: ComponentId) -> Option<&mut Component> {
        self.components.iter_mut().find(|c| c.id == id)
    }

    pub fn remove(&mut self, id: ComponentId) -> Option<Component> {
        let i = self.components.iter().position(|c| c.id == id)?;
        Some(self.components.remove(i))
    }

    fn next_name(&self, kind: &ComponentKind) -> String {
        let prefix = kind.name_prefix();
        if matches!(kind, ComponentKind::Ground) {
            return prefix.to_string();
        }
        let max = self
            .components
            .iter()
            .filter_map(|c| c.name.strip_prefix(prefix)?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("{prefix}{}", max + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotazione_dei_terminali() {
        let mut s = Schematic::new();
        let id = s.add(
            ComponentKind::Resistor { resistance: 1.0 },
            Point::new(10, 10),
            Rotation::R90,
        );
        let pins = s.component(id).unwrap().pins();
        assert_eq!(pins, vec![Point::new(10, 8), Point::new(10, 12)]);
    }

    #[test]
    fn nomi_automatici() {
        let mut s = Schematic::new();
        let r = ComponentKind::Resistor { resistance: 1.0 };
        s.add(r.clone(), Point::new(0, 0), Rotation::R0);
        s.add(r.clone(), Point::new(0, 4), Rotation::R0);
        let id = s.add(
            ComponentKind::Capacitor { capacitance: 1e-6 },
            Point::new(0, 8),
            Rotation::R0,
        );
        assert_eq!(s.components[1].name, "R2");
        assert_eq!(s.component(id).unwrap().name, "C1");
    }

    #[test]
    fn punto_su_filo() {
        let w = Wire::new(Point::new(0, 0), Point::new(6, 0));
        assert!(w.contains(Point::new(3, 0)));
        assert!(w.contains(Point::new(6, 0)));
        assert!(!w.contains(Point::new(7, 0)));
        assert!(!w.contains(Point::new(3, 1)));
    }
}
