//! Batteria, interruttore, lampadina, potenziometro e strumenti di misura.

use electron_core::{ComponentId, ComponentKind, Element, Netlist};
use electron_sim::operating_point;

fn netlist(node_count: usize, items: Vec<(ComponentKind, Vec<usize>)>) -> Netlist {
    Netlist {
        node_count,
        elements: items
            .into_iter()
            .enumerate()
            .map(|(i, (kind, nodes))| Element {
                component: ComponentId(i as u32),
                name: format!("{}{}", kind.name_prefix(), i + 1),
                kind,
                nodes,
            })
            .collect(),
        point_nodes: Default::default(),
    }
}

fn close(got: f64, want: f64, rel: f64) -> bool {
    (got - want).abs() <= rel * want.abs().max(1e-12)
}

/// Batteria da 9 V con 1,5 Ω interni, interruttore chiuso, lampadina da 12 V 5 W e
/// amperometro in serie: I = 9 / (1,5 + 0,01 + 28,8 + 0,001).
#[test]
fn batteria_interruttore_lampadina() {
    let build = |closed: bool| {
        netlist(
            4,
            vec![
                (
                    ComponentKind::Battery {
                        voltage: 9.0,
                        internal_resistance: 1.5,
                    },
                    vec![1, 0],
                ),
                (ComponentKind::Switch { closed }, vec![1, 2]),
                (
                    ComponentKind::Lamp {
                        voltage: 12.0,
                        power: 5.0,
                    },
                    vec![2, 3],
                ),
                (ComponentKind::Ammeter, vec![3, 0]),
            ],
        )
    };
    let op = operating_point(&build(true)).unwrap();
    let i = 9.0 / (1.5 + 0.01 + 28.8 + 0.001);
    assert!(
        close(op.terminal_currents[3][0], i, 1e-6),
        "corrente {}",
        op.terminal_currents[3][0]
    );
    // La batteria eroga corrente: entra dal + verso l'interno con segno negativo.
    assert!(close(op.terminal_currents[0][0], -i, 1e-6));
    assert!(close(op.voltage(1), 9.0 - 1.5 * i, 1e-6));
    let off = operating_point(&build(false)).unwrap();
    assert!(off.terminal_currents[3][0].abs() < 1e-8);
    assert!(close(off.voltage(1), 9.0, 1e-6));
}

/// Potenziometro da 10 kΩ al 25% come partitore, letto con un voltmetro da 10 MΩ.
#[test]
fn potenziometro_e_voltmetro() {
    let n = netlist(
        3,
        vec![
            (
                ComponentKind::VoltageSource {
                    waveform: electron_core::Waveform::Dc(10.0),
                },
                vec![1, 0],
            ),
            (
                ComponentKind::Potentiometer {
                    resistance: 10e3,
                    position: 0.25,
                },
                vec![1, 2, 0],
            ),
            (ComponentKind::Voltmeter, vec![2, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    // 7,5 kΩ in basso in parallelo a 10 MΩ, 2,5 kΩ in alto.
    let low = 1.0 / (1.0 / 7.5e3 + 1.0 / 10e6);
    let want = 10.0 * low / (low + 2.5e3);
    assert!(
        close(op.voltage(2), want, 1e-6),
        "cursore {}",
        op.voltage(2)
    );
    let i = &op.terminal_currents[1];
    assert!((i[0] + i[1] + i[2]).abs() < 1e-12, "correnti {i:?}");
}
