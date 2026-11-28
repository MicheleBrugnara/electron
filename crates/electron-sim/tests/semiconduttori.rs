//! Transistor, MOSFET e op-amp in circuiti dal risultato noto.

use electron_core::catalog;
use electron_core::{
    ComponentId, ComponentKind, Element, MosChannel, MosfetModel, Netlist, OpAmpModel, Waveform,
};
use electron_sim::{operating_point, transient, TransientParams};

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
fn vdc(v: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Dc(v),
    }
}
fn part(list: Vec<catalog::Part>, code: &str) -> ComponentKind {
    list.into_iter().find(|p| p.code == code).unwrap().kind
}

#[test]
fn bc547_in_zona_attiva() {
    // Nodi: 1 = Vcc 12 V, 2 = base, 3 = collettore. RB = 470 kΩ, RC = 1 kΩ.
    let n = netlist(
        4,
        vec![
            (vdc(12.0), vec![1, 0]),
            (r(470e3), vec![1, 2]),
            (r(1e3), vec![1, 3]),
            (part(catalog::bjts(), "BC547B"), vec![3, 2, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    let vbe = op.voltage(2);
    let vce = op.voltage(3);
    let i = &op.terminal_currents[3];
    let (ic, ib, ie) = (i[0], i[1], i[2]);
    assert!((0.55..0.75).contains(&vbe), "Vbe = {vbe}");
    assert!(vce > 1.0, "deve essere in zona attiva, Vce = {vce}");
    let beta = ic / ib;
    assert!(
        (290.0..340.0).contains(&beta),
        "β = {beta} (290 più l'effetto Early)"
    );
    assert!(
        (ic + ib + ie).abs() < 1e-12,
        "Kirchhoff: somma delle correnti"
    );
    // Corrente di base fissata da RB: (12 − Vbe) / 470 kΩ.
    assert!((ib - (12.0 - vbe) / 470e3).abs() < 1e-9);
}

#[test]
fn transistor_in_saturazione() {
    // 2N2222A usato come interruttore: base da 5 V con 1 kΩ, carico 1 kΩ.
    let n = netlist(
        4,
        vec![
            (vdc(5.0), vec![1, 0]),
            (r(1e3), vec![1, 2]),
            (r(1e3), vec![1, 3]),
            (part(catalog::bjts(), "2N2222A"), vec![3, 2, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    assert!(op.voltage(3) < 0.2, "Vce(sat) = {}", op.voltage(3));
}

#[test]
fn pnp_eroga_corrente_dal_collettore() {
    // BC557B: emettitore a 5 V, base a massa con 100 kΩ, collettore a massa con 1 kΩ.
    let n = netlist(
        4,
        vec![
            (vdc(5.0), vec![1, 0]),
            (r(100e3), vec![2, 0]),
            (r(1e3), vec![3, 0]),
            (part(catalog::bjts(), "BC557B"), vec![3, 2, 1]),
        ],
    );
    let op = operating_point(&n).unwrap();
    let veb = op.voltage(1) - op.voltage(2);
    assert!((0.5..0.75).contains(&veb), "Veb = {veb}");
    // La corrente esce dal collettore: quella che "entra" è negativa.
    assert!(op.terminal_currents[3][0] < -1e-3);
    assert!(op.voltage(3) > 1.0);
}

#[test]
fn mosfet_in_saturazione_formula() {
    // β = 0,1 A/V², VTO = 2 V, λ = 0: con Vgs = 4 V, Id = β/2·(Vgs − VTO)² = 0,2 A.
    let m = ComponentKind::Mosfet {
        model: MosfetModel {
            channel: MosChannel::N,
            threshold: 2.0,
            transconductance: 0.1,
            lambda: 0.0,
        },
    };
    let n = netlist(
        4,
        vec![
            (vdc(10.0), vec![1, 0]),
            (vdc(4.0), vec![2, 0]),
            (r(10.0), vec![1, 3]),
            (m, vec![3, 2, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    let id = op.terminal_currents[3][0];
    assert!((id - 0.2).abs() < 1e-6, "Id = {id}");
    assert!((op.voltage(3) - 8.0).abs() < 1e-4);
}

#[test]
fn mosfet_logico_come_interruttore() {
    // IRLZ44N, carico 100 Ω da 12 V. Gate a 5 V: acceso; gate a 0 V: spento.
    for (vg, acceso) in [(5.0, true), (0.0, false)] {
        let n = netlist(
            4,
            vec![
                (vdc(12.0), vec![1, 0]),
                (vdc(vg), vec![2, 0]),
                (r(100.0), vec![1, 3]),
                (part(catalog::mosfets(), "IRLZ44N"), vec![3, 2, 0]),
            ],
        );
        let vds = operating_point(&n).unwrap().voltage(3);
        if acceso {
            assert!(vds < 0.1, "acceso, Vds = {vds}");
        } else {
            assert!(vds > 11.9, "spento, Vds = {vds}");
        }
    }
}

fn inverting(gain: f64, vin: f64, opamp: ComponentKind) -> Netlist {
    // Nodi: 1 = ingresso, 2 = ingresso invertente, 3 = uscita.
    netlist(
        4,
        vec![
            (vdc(vin), vec![1, 0]),
            (r(1e3), vec![1, 2]),
            (r(gain * 1e3), vec![2, 3]),
            (opamp, vec![0, 2, 3]),
        ],
    )
}

#[test]
fn amplificatore_invertente() {
    let op = operating_point(&inverting(10.0, 0.5, part(catalog::opamps(), "LM358"))).unwrap();
    let vout = op.voltage(3);
    assert!((vout + 5.0).abs() < 2e-3, "Vout = {vout}");
    // Massa virtuale.
    assert!(op.voltage(2).abs() < 1e-3);
}

#[test]
fn op_amp_in_saturazione() {
    let op = operating_point(&inverting(10.0, 2.0, part(catalog::opamps(), "LM358"))).unwrap();
    let vout = op.voltage(3);
    // Satura a −13,5 V, meno la piccola caduta sulla resistenza d'uscita (50 Ω × ~1,4 mA).
    assert!((vout + 13.5).abs() < 0.1, "Vout = {vout}");
    assert!(vout > -13.5);
}

#[test]
fn inseguitore_con_banda_finita() {
    // Inseguitore (uscita collegata all'ingresso −) con GBW = 1 MHz: la banda ad anello
    // chiuso è 1 MHz, quindi la risposta al gradino ha τ = 1/(2π·1 MHz) ≈ 159 ns.
    let m = ComponentKind::OpAmp {
        model: OpAmpModel {
            open_loop_gain: 1e5,
            gain_bandwidth: 1e6,
            output_resistance: 0.0,
            v_out_max: 15.0,
            v_out_min: -15.0,
        },
    };
    let step = ComponentKind::VoltageSource {
        waveform: Waveform::Square {
            low: 0.0,
            high: 0.1,
            frequency: 1e3,
            duty: 0.5,
        },
    };
    let n = netlist(
        3,
        vec![
            (step, vec![1, 0]),
            (m, vec![1, 2, 2]),
            (r(10e3), vec![2, 0]),
        ],
    );
    let tr = transient(
        &n,
        &TransientParams {
            t_stop: 2e-6,
            t_step: 2e-9,
        },
    )
    .unwrap();
    let tau = 1.0 / (2.0 * std::f64::consts::PI * 1e6);
    let out = tr.voltage_trace(2);
    for (i, &t) in tr.time.iter().enumerate() {
        if t > 0.0 {
            let want = 0.1 * (1.0 - (-t / tau).exp());
            assert!(
                (out[i] - want).abs() < 2e-3,
                "t = {t}: {} invece di {want}",
                out[i]
            );
        }
    }
}
