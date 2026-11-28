//! Porte logiche, flip-flop e timer 555 in circuiti dal risultato noto.

use electron_core::catalog;
use electron_core::{ComponentId, ComponentKind, Element, Netlist, Waveform};
use electron_sim::{operating_point, transient, Transient, TransientParams};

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
fn c(farad: f64) -> ComponentKind {
    ComponentKind::Capacitor { capacitance: farad }
}
fn vdc(v: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Dc(v),
    }
}
fn clock(f: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Square {
            low: 0.0,
            high: 5.0,
            frequency: f,
            duty: 0.5,
        },
    }
}
fn part(list: Vec<catalog::Part>, code: &str) -> ComponentKind {
    list.into_iter().find(|p| p.code == code).unwrap().kind
}
fn gate(code: &str) -> ComponentKind {
    part(catalog::logic_gates(), code)
}

/// Istanti dei fronti di salita (attraversamenti di `level` verso l'alto) dopo `from`.
fn rising_edges(t: &Transient, node: usize, level: f64, from: f64) -> Vec<f64> {
    let v = t.voltage_trace(node);
    (1..v.len())
        .filter(|&i| t.time[i] >= from && v[i - 1] < level && v[i] >= level)
        .map(|i| t.time[i])
        .collect()
}

fn mean_period(edges: &[f64]) -> f64 {
    (edges[edges.len() - 1] - edges[0]) / (edges.len() - 1) as f64
}

#[test]
fn tabella_della_nand() {
    for (a, b, expected_high) in [
        (0.0, 0.0, true),
        (0.0, 5.0, true),
        (5.0, 0.0, true),
        (5.0, 5.0, false),
    ] {
        let n = netlist(
            4,
            vec![
                (vdc(a), vec![1, 0]),
                (vdc(b), vec![2, 0]),
                (gate("74HC00"), vec![1, 2, 3]),
                (r(10e3), vec![3, 0]),
            ],
        );
        let v = operating_point(&n).unwrap().voltage(3);
        if expected_high {
            // 50 Ω d'uscita su 10 kΩ di carico.
            assert!((4.9..5.0).contains(&v), "NAND({a}, {b}) = {v}");
        } else {
            assert!(v.abs() < 0.05, "NAND({a}, {b}) = {v}");
        }
    }
}

#[test]
fn invertitore_e_xor_nel_tempo() {
    // Clock a 1 kHz in un 74HC04 e, con lo stesso clock e 5 V fissi, in una XOR.
    let n = netlist(
        5,
        vec![
            (clock(1e3), vec![1, 0]),
            (vdc(5.0), vec![2, 0]),
            (gate("74HC04"), vec![1, 3]),
            (gate("74HC86"), vec![1, 2, 4]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 3e-3,
            t_step: 10e-6,
        },
    )
    .unwrap();
    for (i, &time) in t.time.iter().enumerate() {
        // Un passo di ritardo dopo ogni fronte.
        let phase = (time * 1e3).fract();
        if (0.05..0.45).contains(&phase) || (0.55..0.95).contains(&phase) {
            let clk = t.node_voltages[i][1];
            let not = t.node_voltages[i][3];
            let xor = t.node_voltages[i][4];
            assert!(
                (clk + not - 5.0).abs() < 0.01,
                "t = {time}: NOT({clk}) = {not}"
            );
            assert!(
                (clk + xor - 5.0).abs() < 0.01,
                "t = {time}: XOR({clk}, 5) = {xor}"
            );
        }
    }
}

#[test]
fn contatore_a_due_bit() {
    // Due flip-flop D con Q̄ riportato su D dividono per 2 e per 4.
    let ff = part(catalog::flip_flops(), "74HC74");
    let n = netlist(
        6,
        vec![
            (clock(1e3), vec![1, 0]),
            // D1 = Q̄1, CLK1 = clock, Q1 = 2, Q̄1 = 3.
            (ff.clone(), vec![3, 1, 2, 3]),
            // D2 = Q̄2, CLK2 = Q̄1 (conta in avanti), Q2 = 4, Q̄2 = 5.
            (ff, vec![5, 3, 4, 5]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 20e-3,
            t_step: 10e-6,
        },
    )
    .unwrap();
    let p1 = mean_period(&rising_edges(&t, 2, 2.5, 1e-3));
    let p2 = mean_period(&rising_edges(&t, 4, 2.5, 1e-3));
    assert!((p1 - 2e-3).abs() < 2e-5, "Q1: periodo {p1}");
    assert!((p2 - 4e-3).abs() < 2e-5, "Q2: periodo {p2}");
}

#[test]
fn latch_sr_con_due_nand() {
    // S̄ e R̄ a 1: il latch tiene lo stato e non oscilla, con Q e Q̄ opposti.
    let n = netlist(
        4,
        vec![
            (vdc(5.0), vec![1, 0]),
            (gate("74HC00"), vec![1, 3, 2]),
            (gate("74HC00"), vec![1, 2, 3]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 1e-3,
            t_step: 10e-6,
        },
    )
    .unwrap();
    let last = t.node_voltages.len() - 1;
    for v in &t.node_voltages[last / 2..] {
        assert!(
            (v[2] + v[3] - 5.0).abs() < 0.01,
            "Q = {}, Q̄ = {}",
            v[2],
            v[3]
        );
        assert!(
            (v[2] - t.node_voltages[last][2]).abs() < 0.01,
            "il latch cambia stato"
        );
    }
}

#[test]
fn oscillatore_con_trigger_di_schmitt() {
    // 74HC14 con 10 kΩ dall'uscita all'ingresso e 100 nF verso massa. Con soglie a 2,6 V
    // e 1,6 V: T = RC·(ln(3,4/2,4) + ln(2,6/1,6)) ≈ 0,834 ms.
    let n = netlist(
        3,
        vec![
            (gate("74HC14"), vec![1, 2]),
            (r(10e3), vec![2, 1]),
            (c(100e-9), vec![1, 0]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 10e-3,
            t_step: 1e-6,
        },
    )
    .unwrap();
    let period = mean_period(&rising_edges(&t, 2, 2.5, 2e-3));
    let expected = 10e3 * 100e-9 * ((3.4f64 / 2.4).ln() + (2.6f64 / 1.6).ln());
    assert!(
        (period / expected - 1.0).abs() < 0.03,
        "periodo {period}, atteso {expected}"
    );
}

#[test]
fn ne555_astabile() {
    // R1 = 1 kΩ, R2 = 10 kΩ, C = 100 nF a 9 V: f = 1,44 / ((R1 + 2·R2)·C) ≈ 686 Hz,
    // con duty cycle (R1 + R2)/(R1 + 2·R2) ≈ 52%.
    let timer = part(catalog::timers(), "NE555");
    // Nodi: 1 = VCC, 2 = DIS, 3 = condensatore (TRIG e THR), 4 = OUT.
    let n = netlist(
        5,
        vec![
            (vdc(9.0), vec![1, 0]),
            (r(1e3), vec![1, 2]),
            (r(10e3), vec![2, 3]),
            (c(100e-9), vec![3, 0]),
            (timer, vec![1, 0, 3, 3, 2, 4]),
            (r(1e3), vec![4, 0]),
        ],
    );
    let t = transient(
        &n,
        &TransientParams {
            t_stop: 12e-3,
            t_step: 1e-6,
        },
    )
    .unwrap();
    let edges = rising_edges(&t, 4, 4.0, 3e-3);
    let f = 1.0 / mean_period(&edges);
    assert!((f / 686.0 - 1.0).abs() < 0.05, "f = {f} Hz");
    // Il condensatore oscilla tra 3 V e 6 V (1/3 e 2/3 di 9 V).
    let vc = t.voltage_trace(3);
    let late = &vc[vc.len() / 2..];
    let max = late.iter().cloned().fold(f64::MIN, f64::max);
    let min = late.iter().cloned().fold(f64::MAX, f64::min);
    assert!(
        (max - 6.0).abs() < 0.1 && (min - 3.0).abs() < 0.1,
        "{min}..{max}"
    );
    // Uscita alta circa 1,7 V sotto l'alimentazione.
    let high = t.voltage_trace(4).iter().cloned().fold(f64::MIN, f64::max);
    assert!((7.0..7.4).contains(&high), "livello alto {high}");
}
