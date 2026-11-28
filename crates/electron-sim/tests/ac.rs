//! Analisi AC: risposte in frequenza dal risultato noto.

use electron_core::catalog;
use electron_core::{ComponentId, ComponentKind, Element, Netlist, Waveform};
use electron_sim::{ac_sweep, AcParams};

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
fn c(f: f64) -> ComponentKind {
    ComponentKind::Capacitor { capacitance: f }
}
fn vdc(v: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Dc(v),
    }
}
fn part(list: Vec<catalog::Part>, code: &str) -> ComponentKind {
    list.into_iter().find(|p| p.code == code).unwrap().kind
}

/// Il punto dello sweep più vicino alla frequenza `f`.
fn at(sweep: &electron_sim::AcSweep, node: usize, f: f64) -> (f64, f64) {
    let i = sweep
        .frequencies
        .iter()
        .enumerate()
        .min_by(|a, b| {
            (a.1.ln() - f.ln())
                .abs()
                .total_cmp(&(b.1.ln() - f.ln()).abs())
        })
        .unwrap()
        .0;
    sweep.bode(node)[i]
}

const DECADE_100: AcParams = AcParams {
    f_start: 10.0,
    f_stop: 10e6,
    points_per_decade: 100,
};

#[test]
fn passa_basso_rc() {
    // R = 1 kΩ, C = 159,15 nF: frequenza di taglio 1 kHz.
    let n = netlist(
        3,
        vec![
            (vdc(0.0), vec![1, 0]),
            (r(1e3), vec![1, 2]),
            (c(1.0 / (2.0 * std::f64::consts::PI * 1e6)), vec![2, 0]),
        ],
    );
    let s = ac_sweep(&n, 0, &DECADE_100).unwrap();
    let (db, ph) = at(&s, 2, 1e3);
    assert!((db + 3.01).abs() < 0.05, "a fc: {db} dB");
    assert!((ph + 45.0).abs() < 0.5, "a fc: {ph}°");
    let (db, ph) = at(&s, 2, 100e3);
    assert!((db + 40.0).abs() < 0.1, "a 100 fc: {db} dB");
    assert!((ph + 89.4).abs() < 0.3, "a 100 fc: {ph}°");
    let (db, _) = at(&s, 2, 10.0);
    assert!(db.abs() < 0.01);
}

#[test]
fn risonanza_rlc() {
    // Passa banda RLC serie, uscita sulla resistenza: picco a 0 dB a f0 = 1/(2π√LC).
    let (l, cap): (f64, f64) = (10e-3, 1e-6);
    let f0 = 1.0 / (2.0 * std::f64::consts::PI * (l * cap).sqrt());
    let n = netlist(
        4,
        vec![
            (vdc(0.0), vec![1, 0]),
            (ComponentKind::Inductor { inductance: l }, vec![1, 2]),
            (c(cap), vec![2, 3]),
            (r(10.0), vec![3, 0]),
        ],
    );
    let s = ac_sweep(&n, 0, &DECADE_100).unwrap();
    let (db, ph) = at(&s, 3, f0);
    // Con Q = 10 la fase cambia in fretta: il punto più vicino a f0 dista fino all'1%.
    assert!(db.abs() < 0.3, "picco {db} dB a {f0} Hz");
    assert!(ph.abs() < 15.0, "fase {ph}°");
    assert!(at(&s, 3, f0 / 10.0).0 < -30.0);
}

#[test]
fn banda_dell_invertente_lm358() {
    // Guadagno −10 (20 dB, fase 180°); banda ≈ GBW / (1 + 10) ≈ 91 kHz.
    let n = netlist(
        4,
        vec![
            (vdc(0.0), vec![1, 0]),
            (r(1e3), vec![1, 2]),
            (r(10e3), vec![2, 3]),
            (part(catalog::opamps(), "LM358"), vec![0, 2, 3]),
        ],
    );
    let s = ac_sweep(&n, 0, &DECADE_100).unwrap();
    let (db, ph) = at(&s, 3, 100.0);
    assert!((db - 20.0).abs() < 0.05, "{db} dB");
    assert!((ph.abs() - 180.0).abs() < 1.0, "{ph}°");
    let (db, _) = at(&s, 3, 91e3);
    assert!((db - 17.0).abs() < 0.5, "a 91 kHz: {db} dB");
}

#[test]
fn guadagno_dell_emettitore_comune() {
    // Lo stesso amplificatore dell'esempio: guadagno ≈ RC/RE ≈ 3,2 (circa 10 dB) a 1 kHz,
    // con i condensatori di accoppiamento che tagliano le basse frequenze.
    let n = netlist(
        7,
        vec![
            (vdc(12.0), vec![1, 0]),
            (vdc(0.0), vec![2, 0]),
            (c(10e-6), vec![2, 3]),
            (r(47e3), vec![1, 3]),
            (r(10e3), vec![3, 0]),
            (r(4.7e3), vec![1, 4]),
            (part(catalog::bjts(), "BC547B"), vec![4, 3, 5]),
            (r(1e3), vec![5, 0]),
            (c(10e-6), vec![4, 6]),
            (r(10e3), vec![6, 0]),
        ],
    );
    let s = ac_sweep(
        &n,
        1,
        &AcParams {
            f_start: 0.1,
            ..DECADE_100
        },
    )
    .unwrap();
    let (db, ph) = at(&s, 6, 1e3);
    assert!((9.0..10.6).contains(&db), "{db} dB");
    assert!((ph.abs() - 180.0).abs() < 10.0, "{ph}°");
    // I condensatori di accoppiamento con le resistenze di polarizzazione e di carico
    // tagliano intorno a 2 Hz.
    assert!(
        at(&s, 6, 0.5).0 < db - 6.0,
        "deve tagliare le basse frequenze"
    );
}

#[test]
fn adattamento_a_l_da_50_a_200_ohm() {
    // Rete a L passa-basso a 10 MHz: Q = √(200/50 − 1) = √3, L = Q·50/ω, C = Q/(200·ω).
    let w = 2.0 * std::f64::consts::PI * 10e6;
    let q = 3f64.sqrt();
    let (l, cap) = (q * 50.0 / w, q / (200.0 * w));
    // Senza la resistenza del generatore: l'ingresso deve valere 50 Ω.
    let n = netlist(
        3,
        vec![
            (vdc(0.0), vec![1, 0]),
            (ComponentKind::Inductor { inductance: l }, vec![1, 2]),
            (c(cap), vec![2, 0]),
            (r(200.0), vec![2, 0]),
        ],
    );
    let params = AcParams {
        f_start: 1e6,
        f_stop: 100e6,
        points_per_decade: 200,
    };
    let s = ac_sweep(&n, 0, &params).unwrap();
    let i = s
        .frequencies
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - 10e6).abs().total_cmp(&(b.1 - 10e6).abs()))
        .unwrap()
        .0;
    let (zr, zi) = s.input_impedance[i];
    assert!(
        (zr - 50.0).abs() < 2.0 && zi.abs() < 4.0,
        "Zin = {zr} + j{zi}"
    );
    // Con 50 Ω di generatore il carico riceve tutta la potenza disponibile: 1 V di
    // ampiezza su 200 Ω, cioè 0 dB rispetto alla sorgente da 1 V.
    let n = netlist(
        4,
        vec![
            (vdc(0.0), vec![1, 0]),
            (r(50.0), vec![1, 3]),
            (ComponentKind::Inductor { inductance: l }, vec![3, 2]),
            (c(cap), vec![2, 0]),
            (r(200.0), vec![2, 0]),
        ],
    );
    let s = ac_sweep(&n, 0, &params).unwrap();
    let (db, _) = at(&s, 2, 10e6);
    assert!(db.abs() < 0.1, "{db} dB");
}
