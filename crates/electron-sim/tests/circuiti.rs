//! Circuiti di riferimento confrontati con la soluzione analitica.

use electron_core::{ComponentId, ComponentKind, DiodeModel, Element, Netlist, Waveform};
use electron_sim::{operating_point, transient, SimError, TransientParams};

/// Costruisce una netlist da una lista (tipo, nodi).
fn netlist(node_count: usize, items: Vec<(ComponentKind, [usize; 2])>) -> Netlist {
    Netlist {
        node_count,
        elements: items
            .into_iter()
            .enumerate()
            .map(|(i, (kind, nodes))| Element {
                component: ComponentId(i as u32),
                name: format!("{}{}", kind.name_prefix(), i + 1),
                kind,
                nodes: nodes.to_vec(),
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
fn l(henry: f64) -> ComponentKind {
    ComponentKind::Inductor { inductance: henry }
}
fn vdc(v: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Dc(v),
    }
}
fn idc(a: f64) -> ComponentKind {
    ComponentKind::CurrentSource {
        waveform: Waveform::Dc(a),
    }
}
fn d1n4148() -> ComponentKind {
    ComponentKind::Diode {
        model: DiodeModel::SILICON,
    }
}

fn assert_close(got: f64, want: f64, tol: f64, what: &str) {
    assert!(
        (got - want).abs() <= tol,
        "{what}: ottenuto {got}, atteso {want} (tolleranza {tol})"
    );
}

#[test]
fn partitore_di_tensione() {
    // V1 = 12 V sul nodo 1, R1 = 1 kΩ tra 1 e 2, R2 = 2 kΩ tra 2 e massa.
    let n = netlist(
        3,
        vec![(vdc(12.0), [1, 0]), (r(1e3), [1, 2]), (r(2e3), [2, 0])],
    );
    let op = operating_point(&n).unwrap();
    assert_close(op.voltage(1), 12.0, 1e-9, "V(1)");
    assert_close(op.voltage(2), 8.0, 1e-6, "V(2)");
    // Corrente: 4 mA. Nel generatore entra dal + quindi è negativa.
    assert_close(op.element_currents[0], -4e-3, 1e-9, "I(V1)");
    assert_close(op.element_currents[1], 4e-3, 1e-9, "I(R1)");
    assert_eq!(op.iterations, 1);
}

#[test]
fn generatore_di_corrente_su_resistore() {
    // 2 mA che escono dal terminale 0 verso il nodo 1, su 1 kΩ: V(1) = 2 V.
    let n = netlist(2, vec![(idc(2e-3), [1, 0]), (r(1e3), [1, 0])]);
    let op = operating_point(&n).unwrap();
    assert_close(op.voltage(1), 2.0, 1e-6, "V(1)");
}

#[test]
fn ponte_di_wheatstone_bilanciato() {
    // Il ponte è bilanciato: nessuna corrente nel resistore centrale.
    let n = netlist(
        4,
        vec![
            (vdc(10.0), [1, 0]),
            (r(1e3), [1, 2]),
            (r(2e3), [2, 0]),
            (r(1.5e3), [1, 3]),
            (r(3e3), [3, 0]),
            (r(470.0), [2, 3]),
        ],
    );
    let op = operating_point(&n).unwrap();
    assert_close(op.voltage(2), op.voltage(3), 1e-6, "V(2) − V(3)");
    assert_close(op.element_currents[5], 0.0, 1e-9, "I(R centrale)");
}

#[test]
fn condensatore_aperto_e_induttore_in_corto_in_dc() {
    // V1 – R1 – nodo 2 – C verso massa: V(2) = V1. Poi L tra 2 e 3 e R tra 3 e massa.
    let n = netlist(
        4,
        vec![
            (vdc(5.0), [1, 0]),
            (r(1e3), [1, 2]),
            (c(1e-6), [2, 0]),
            (l(1e-3), [2, 3]),
            (r(1e3), [3, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    // L in corto: R1 e R2 in serie, V(2) = V(3) = 2,5 V.
    assert_close(op.voltage(2), 2.5, 1e-6, "V(2)");
    assert_close(op.voltage(3), 2.5, 1e-6, "V(3)");
    assert_close(op.element_currents[3], 2.5e-3, 1e-9, "I(L)");
}

#[test]
fn diodo_in_conduzione() {
    // 5 V, 1 kΩ, 1N4148 verso massa.
    let n = netlist(
        3,
        vec![(vdc(5.0), [1, 0]), (r(1e3), [1, 2]), (d1n4148(), [2, 0])],
    );
    let op = operating_point(&n).unwrap();
    let vd = op.voltage(2);
    assert!((0.55..0.8).contains(&vd), "caduta sul diodo {vd} V");
    // Verifica della legge di Kirchhoff: la corrente nel resistore è quella del diodo.
    let ir = (5.0 - vd) / 1e3;
    assert_close(op.element_currents[2], ir, ir * 1e-3, "I(D)");
    assert!(op.iterations > 1);
}

#[test]
fn diodo_in_inversa() {
    let n = netlist(
        3,
        vec![(vdc(-5.0), [1, 0]), (r(1e3), [1, 2]), (d1n4148(), [2, 0])],
    );
    let op = operating_point(&n).unwrap();
    assert_close(op.voltage(2), -5.0, 1e-3, "V(2)");
    assert!(op.element_currents[2].abs() < 1e-8);
}

#[test]
fn generatori_in_parallelo_danno_errore() {
    let n = netlist(2, vec![(vdc(5.0), [1, 0]), (vdc(3.0), [1, 0])]);
    assert_eq!(operating_point(&n), Err(SimError::Singular));
}

#[test]
fn resistenza_nulla_da_errore() {
    let n = netlist(2, vec![(vdc(5.0), [1, 0]), (r(0.0), [1, 0])]);
    assert!(matches!(
        operating_point(&n),
        Err(SimError::InvalidParameter { .. })
    ));
}

#[test]
fn carica_del_condensatore_rc() {
    // Gradino da 0 a 5 V a t = 0 (onda quadra lenta, che parte dal livello basso),
    // R = 1 kΩ, C = 1 µF: τ = 1 ms. A t = 0 il condensatore è scarico.
    let step = ComponentKind::VoltageSource {
        waveform: Waveform::Square {
            low: 0.0,
            high: 5.0,
            frequency: 1.0 / 20e-3,
            duty: 0.5,
        },
    };
    let n = netlist(3, vec![(step, [1, 0]), (r(1e3), [1, 2]), (c(1e-6), [2, 0])]);
    let tr = transient(
        &n,
        &TransientParams {
            t_stop: 6e-3,
            t_step: 10e-6,
        },
    )
    .unwrap();
    let tau = 1e-3;
    let t0 = 0.0;
    let vc = tr.voltage_trace(2);
    for (i, &t) in tr.time.iter().enumerate() {
        if t > t0 + 50e-6 {
            let want = 5.0 * (1.0 - (-(t - t0) / tau).exp());
            assert_close(vc[i], want, 0.01, &format!("Vc a t = {t}"));
        }
    }
    assert_close(
        *vc.last().unwrap(),
        5.0 * (1.0 - (-6.0f64).exp()),
        0.01,
        "Vc finale",
    );
}

#[test]
fn corrente_nell_induttore_rl() {
    // Gradino di 10 V a t = 0 su R = 100 Ω in serie a L = 10 mH: τ = 100 µs, I∞ = 100 mA.
    let step = ComponentKind::VoltageSource {
        waveform: Waveform::Square {
            low: 0.0,
            high: 10.0,
            frequency: 1.0 / 10e-3,
            duty: 0.5,
        },
    };
    let n = netlist(
        3,
        vec![(step, [1, 0]), (r(100.0), [1, 2]), (l(10e-3), [2, 0])],
    );
    let tr = transient(
        &n,
        &TransientParams {
            t_stop: 500e-6,
            t_step: 1e-6,
        },
    )
    .unwrap();
    let il = tr.current_trace(2);
    for (i, &t) in tr.time.iter().enumerate() {
        if t > 10e-6 {
            let want = 0.1 * (1.0 - (-t / 100e-6).exp());
            assert_close(il[i], want, 1e-3, &format!("IL a t = {t}"));
        }
    }
}

#[test]
fn raddrizzatore_a_semionda() {
    // Sinusoide 10 V di picco a 50 Hz, 1N4148, carico 1 kΩ.
    let sine = ComponentKind::VoltageSource {
        waveform: Waveform::Sine {
            offset: 0.0,
            amplitude: 10.0,
            frequency: 50.0,
            phase_deg: 0.0,
        },
    };
    let n = netlist(
        3,
        vec![(sine, [1, 0]), (d1n4148(), [1, 2]), (r(1e3), [2, 0])],
    );
    let tr = transient(
        &n,
        &TransientParams {
            t_stop: 40e-3,
            t_step: 20e-6,
        },
    )
    .unwrap();
    let vout = tr.voltage_trace(2);
    let max = vout.iter().cloned().fold(f64::MIN, f64::max);
    let min = vout.iter().cloned().fold(f64::MAX, f64::min);
    // Picco in uscita: 10 V meno la caduta del diodo (circa 0,7–0,9 V con 9 mA).
    assert!((9.0..9.5).contains(&max), "picco {max} V");
    // Nella semionda negativa il diodo è interdetto: uscita praticamente nulla.
    assert!(min > -1e-3, "minimo {min} V");
}

#[test]
fn analisi_non_valida() {
    let n = netlist(2, vec![(vdc(1.0), [1, 0]), (r(1.0), [1, 0])]);
    let p = TransientParams {
        t_stop: 1e-3,
        t_step: 0.0,
    };
    assert!(matches!(
        transient(&n, &p),
        Err(SimError::InvalidAnalysis(_))
    ));
}
