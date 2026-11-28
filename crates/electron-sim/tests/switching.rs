//! Convertitori switching: buck e boost con componenti del catalogo.

use electron_core::catalog;
use electron_core::{ComponentId, ComponentKind, Element, Netlist, Waveform};
use electron_sim::{transient, TransientParams};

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

fn r(ohm: f64) -> ComponentKind {
    ComponentKind::Resistor { resistance: ohm }
}
fn l(h: f64) -> ComponentKind {
    ComponentKind::Inductor { inductance: h }
}
fn c(f: f64) -> ComponentKind {
    ComponentKind::Capacitor { capacitance: f }
}
fn vdc(v: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Dc(v),
    }
}
fn pwm(high: f64, f: f64, duty: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Square {
            low: 0.0,
            high,
            frequency: f,
            duty,
        },
    }
}
fn part(list: Vec<catalog::Part>, code: &str) -> ComponentKind {
    list.into_iter().find(|p| p.code == code).unwrap().kind
}

/// Media dell'ultimo quinto della traccia.
fn settled_mean(v: &[f64]) -> f64 {
    let tail = &v[v.len() * 4 / 5..];
    tail.iter().sum::<f64>() / tail.len() as f64
}

#[test]
fn buck_da_12_a_5_volt() {
    // MOSFET P IRF9540N acceso quando il gate è a 0 V: con duty del comando 58% conduce
    // il 42% del tempo. Vout ≈ D·Vin − (1 − D)·Vf ≈ 5 V.
    let n = netlist(
        5,
        vec![
            (vdc(12.0), vec![1, 0]),
            (pwm(12.0, 50e3, 0.58), vec![2, 0]),
            (part(catalog::mosfets(), "IRF9540N"), vec![3, 2, 1]),
            (part(catalog::diodes(), "SS34"), vec![0, 3]),
            (l(100e-6), vec![3, 4]),
            (c(100e-6), vec![4, 0]),
            (r(5.0), vec![4, 0]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 8e-3,
            t_step: 0.5e-6,
        },
    )
    .unwrap();
    let vout = settled_mean(&t.voltage_trace(4));
    assert!((4.4..5.4).contains(&vout), "Vout = {vout}");
}

#[test]
fn boost_da_5_a_12_volt() {
    // MOSFET N IRLZ44N comandato a 5 V, duty 60%: Vout ≈ (Vin)/(1 − D) − Vf ≈ 12 V.
    let n = netlist(
        5,
        vec![
            (vdc(5.0), vec![1, 0]),
            (pwm(5.0, 50e3, 0.6), vec![2, 0]),
            (l(100e-6), vec![1, 3]),
            (part(catalog::mosfets(), "IRLZ44N"), vec![3, 2, 0]),
            (part(catalog::diodes(), "SS34"), vec![3, 4]),
            (c(100e-6), vec![4, 0]),
            (r(50.0), vec![4, 0]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 8e-3,
            t_step: 0.5e-6,
        },
    )
    .unwrap();
    let vout = settled_mean(&t.voltage_trace(4));
    assert!((10.5..12.5).contains(&vout), "Vout = {vout}");
}
