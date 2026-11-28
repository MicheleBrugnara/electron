//! Circuiti d'esempio da aprire con un clic.

use electron_core::{ComponentKind, DiodeModel, Point, Rotation, Schematic, Waveform};

pub struct Example {
    pub title: &'static str,
    pub build: fn() -> Schematic,
    /// Durata e passo consigliati per il transitorio.
    pub t_stop: &'static str,
    pub t_step: &'static str,
    /// Punti dove mettere le sonde dell'oscilloscopio.
    pub probes: &'static [(i32, i32)],
}

pub const EXAMPLES: &[Example] = &[
    Example {
        title: "Partitore di tensione",
        build: divider,
        t_stop: "10m",
        t_step: "10u",
        probes: &[(4, 4), (12, 4)],
    },
    Example {
        title: "Carica di un condensatore (RC)",
        build: rc,
        t_stop: "4m",
        t_step: "2u",
        probes: &[(4, 4), (12, 4)],
    },
    Example {
        title: "Raddrizzatore a semionda",
        build: rectifier,
        t_stop: "60m",
        t_step: "20u",
        probes: &[(4, 4), (16, 4)],
    },
];

fn source(s: &mut Schematic, waveform: Waveform) {
    // Generatore verticale con il + in (4, 4) e il − in (4, 8).
    s.add(
        ComponentKind::VoltageSource { waveform },
        Point::new(4, 6),
        Rotation::R90,
    );
    s.add(ComponentKind::Ground, Point::new(4, 12), Rotation::R0);
    s.add_wire(Point::new(4, 8), Point::new(4, 12));
}

fn divider() -> Schematic {
    let mut s = Schematic::new();
    source(&mut s, Waveform::Dc(10.0));
    s.add(
        ComponentKind::Resistor { resistance: 1e3 },
        Point::new(8, 4),
        Rotation::R0,
    );
    s.add_wire(Point::new(4, 4), Point::new(6, 4));
    s.add_wire(Point::new(10, 4), Point::new(12, 4));
    s.add(
        ComponentKind::Resistor { resistance: 2.2e3 },
        Point::new(12, 8),
        Rotation::R90,
    );
    s.add_wire(Point::new(12, 4), Point::new(12, 6));
    s.add_wire(Point::new(12, 10), Point::new(12, 12));
    s.add_wire(Point::new(4, 12), Point::new(12, 12));
    s
}

fn rc() -> Schematic {
    let mut s = Schematic::new();
    source(
        &mut s,
        Waveform::Square {
            low: 0.0,
            high: 5.0,
            frequency: 250.0,
            duty: 0.5,
        },
    );
    s.add(
        ComponentKind::Resistor { resistance: 1e3 },
        Point::new(8, 4),
        Rotation::R0,
    );
    s.add_wire(Point::new(4, 4), Point::new(6, 4));
    s.add_wire(Point::new(10, 4), Point::new(12, 4));
    s.add(
        ComponentKind::Capacitor {
            capacitance: 220e-9,
        },
        Point::new(12, 8),
        Rotation::R90,
    );
    s.add_wire(Point::new(12, 4), Point::new(12, 6));
    s.add_wire(Point::new(12, 10), Point::new(12, 12));
    s.add_wire(Point::new(4, 12), Point::new(12, 12));
    s
}

fn rectifier() -> Schematic {
    let mut s = Schematic::new();
    source(
        &mut s,
        Waveform::Sine {
            offset: 0.0,
            amplitude: 12.0,
            frequency: 50.0,
            phase_deg: 0.0,
        },
    );
    s.add(
        ComponentKind::Diode {
            model: electron_core::catalog::diodes()[1]
                .kind
                .clone()
                .diode_model()
                .unwrap_or(DiodeModel::SILICON),
        },
        Point::new(8, 4),
        Rotation::R0,
    );
    s.add_wire(Point::new(4, 4), Point::new(6, 4));
    s.add_wire(Point::new(10, 4), Point::new(16, 4));
    s.add(
        ComponentKind::Capacitor {
            capacitance: 100e-6,
        },
        Point::new(12, 8),
        Rotation::R90,
    );
    s.add_wire(Point::new(12, 4), Point::new(12, 6));
    s.add(
        ComponentKind::Resistor { resistance: 1e3 },
        Point::new(16, 8),
        Rotation::R90,
    );
    s.add_wire(Point::new(16, 4), Point::new(16, 6));
    s.add_wire(Point::new(12, 10), Point::new(12, 12));
    s.add_wire(Point::new(16, 10), Point::new(16, 12));
    s.add_wire(Point::new(4, 12), Point::new(16, 12));
    s
}

trait DiodeOf {
    fn diode_model(self) -> Option<DiodeModel>;
}

impl DiodeOf for ComponentKind {
    fn diode_model(self) -> Option<DiodeModel> {
        match self {
            ComponentKind::Diode { model } => Some(model),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gli_esempi_si_simulano() {
        for ex in EXAMPLES {
            let s = (ex.build)();
            let n = electron_core::Netlist::from_schematic(&s).unwrap();
            electron_sim::operating_point(&n).unwrap_or_else(|e| panic!("{}: {e}", ex.title));
            let p = electron_sim::TransientParams {
                t_stop: electron_core::units::parse_si(ex.t_stop).unwrap(),
                t_step: electron_core::units::parse_si(ex.t_step).unwrap(),
            };
            electron_sim::transient(&n, &p).unwrap_or_else(|e| panic!("{}: {e}", ex.title));
            for &(x, y) in ex.probes {
                assert!(
                    n.point_nodes.contains_key(&Point::new(x, y)),
                    "{}: sonda",
                    ex.title
                );
            }
        }
    }
}
