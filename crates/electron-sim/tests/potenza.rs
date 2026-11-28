//! Componenti di potenza, regolatori, uscite digitali e driver in circuiti dal risultato noto.

use electron_core::catalog;
use electron_core::{ComponentId, ComponentKind, Element, Netlist, Waveform};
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
fn zener_stabilizza() {
    // 12 V → 220 Ω → 1N4733A (5,1 V) verso massa: Iz = (12 − 5,1)/220 ≈ 31 mA.
    let n = netlist(
        3,
        vec![
            (vdc(12.0), vec![1, 0]),
            (r(220.0), vec![1, 2]),
            (part(catalog::diodes(), "1N4733A"), vec![0, 2]),
        ],
    );
    let op = operating_point(&n).unwrap();
    let vz = op.voltage(2);
    // Sotto Izt (49 mA) la tensione è un po' più bassa di 5,1 V: Zz·ΔI ≈ 7 Ω · 18 mA.
    assert!((4.85..5.1).contains(&vz), "Vz = {vz}");
    // Con 15 V l'uscita cambia di poco: è un riferimento di tensione.
    let mut n15 = n.clone();
    n15.elements[0].kind = vdc(15.0);
    let vz15 = operating_point(&n15).unwrap().voltage(2);
    assert!(vz15 - vz < 0.15, "da {vz} a {vz15}");
    // In diretta si comporta come un diodo normale.
    let mut fwd = n.clone();
    fwd.elements[2].nodes = vec![2, 0];
    let vf = operating_point(&fwd).unwrap().voltage(2);
    assert!((0.6..0.9).contains(&vf), "Vf = {vf}");
}

#[test]
fn darlington_tip120() {
    // TIP120 come interruttore: base da 5 V con 1 kΩ, carico 10 Ω da 12 V.
    let n = netlist(
        4,
        vec![
            (vdc(12.0), vec![1, 0]),
            (vdc(5.0), vec![2, 0]),
            (r(1e3), vec![2, 3]),
            (r(10.0), vec![1, 4]),
            (part(catalog::bjts(), "TIP120"), vec![4, 3, 0]),
        ]
        .into_iter()
        .collect(),
    );
    let n = Netlist { node_count: 5, ..n };
    let op = operating_point(&n).unwrap();
    let vbe = op.voltage(3);
    let vce = op.voltage(4);
    // Due giunzioni in serie: Vbe ≈ 1,2–1,5 V. Il Darlington non satura mai del tutto:
    // Vce(sat) ≈ Vbe del secondo transistor + Vce del primo.
    assert!((1.1..1.6).contains(&vbe), "Vbe = {vbe}");
    assert!((0.6..1.2).contains(&vce), "Vce = {vce}");
    let i = &op.terminal_currents[4];
    assert!((i[0] + i[1] + i[2]).abs() < 1e-9, "Kirchhoff");
    assert!(i[0] > 1.0, "Ic = {}", i[0]);
    // In zona attiva il guadagno supera 1000 con correnti forti (base con 1 kΩ, carico 1 Ω). Con correnti
    // di base troppo piccole le resistenze interne "rubano" corrente e il TIP120 resta
    // spento o con poco guadagno: è anche il motivo per cui le hanno messe.
    let mut lin = n.clone();
    lin.elements[2].kind = r(1e3);
    lin.elements[3].kind = r(1.0);
    let op = operating_point(&lin).unwrap();
    let i = &op.terminal_currents[4];
    assert!(
        op.voltage(4) > 2.0,
        "deve essere in zona attiva: Vce = {}",
        op.voltage(4)
    );
    assert!(i[0] / i[1] > 1000.0, "β = {}", i[0] / i[1]);
}

#[test]
fn uln2003_pilotato_da_3v3() {
    // Un canale dell'ULN2003 pilotato a 3,3 V accende un relè da 12 V (circa 400 Ω).
    let n = netlist(
        4,
        vec![
            (vdc(12.0), vec![1, 0]),
            (vdc(3.3), vec![2, 0]),
            (r(400.0), vec![1, 3]),
            (part(catalog::bjts(), "ULN2003 (1 canale)"), vec![3, 2, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    let vce = op.voltage(3);
    assert!((0.6..1.2).contains(&vce), "Vce = {vce}");
    // Corrente d'ingresso intorno a 1 mA, fissata dai 2,7 kΩ.
    let ib = op.terminal_currents[3][1];
    assert!((0.4e-3..1.0e-3).contains(&ib), "Ib = {ib}");
}

#[test]
fn ldo_regola_e_va_in_dropout() {
    // AMS1117-3.3 con carico da 33 Ω (100 mA).
    let mk = |vin: f64| {
        netlist(
            3,
            vec![
                (vdc(vin), vec![1, 0]),
                (part(catalog::regulators(), "AMS1117-3.3"), vec![1, 0, 2]),
                (r(33.0), vec![2, 0]),
            ],
        )
    };
    let op = operating_point(&mk(5.0)).unwrap();
    let vout = op.voltage(2);
    assert!((vout - 3.3).abs() < 0.01, "Vout = {vout}");
    // Ingresso = carico + corrente di riposo (5 mA).
    let iin = op.terminal_currents[1][0];
    assert!((iin - (vout / 33.0 + 5e-3)).abs() < 1e-6, "Iin = {iin}");
    let i = &op.terminal_currents[1];
    assert!((i[0] + i[1] + i[2]).abs() < 1e-12);
    // Con 4 V in ingresso è in dropout: Vout ≈ 4 − 1,1 V.
    let vout = operating_point(&mk(4.0)).unwrap().voltage(2);
    assert!((vout - 2.9).abs() < 0.05, "Vout in dropout = {vout}");
    // Con l'ingresso spento l'uscita è a zero.
    let vout = operating_point(&mk(0.0)).unwrap().voltage(2);
    assert!(vout.abs() < 0.02, "Vout = {vout}");
}

#[test]
fn lm317_regolabile() {
    // LM317 con R1 = 240 Ω (OUT → ADJ) e R2 = 720 Ω (ADJ → massa):
    // Vout = 1,25·(1 + 720/240) + Iadj·R2 = 5,0 V + 36 mV.
    let n = netlist(
        4,
        vec![
            (vdc(12.0), vec![1, 0]),
            (part(catalog::regulators(), "LM317"), vec![1, 3, 2]),
            (r(240.0), vec![2, 3]),
            (r(720.0), vec![3, 0]),
            (r(100.0), vec![2, 0]),
        ],
    );
    let vout = operating_point(&n).unwrap().voltage(2);
    assert!((vout - 5.036).abs() < 0.01, "Vout = {vout}");
}

#[test]
fn gpio_con_led_e_pwm() {
    // GPIO dell'ATmega328P alto, 220 Ω e LED rosso verso massa.
    let gpio = part(catalog::logic_outputs(), "ATmega328P");
    let n = netlist(
        3,
        vec![
            (gpio.clone(), vec![1, 0]),
            (r(220.0), vec![1, 2]),
            (part(catalog::diodes(), "LED rosso 5 mm"), vec![2, 0]),
        ],
    );
    let op = operating_point(&n).unwrap();
    let pin = op.voltage(1);
    let i = -op.terminal_currents[0][0];
    // La resistenza d'uscita (40 Ω) fa scendere il pin sotto i 5 V.
    assert!((10e-3..15e-3).contains(&i), "I = {i}");
    assert!((pin - (5.0 - 40.0 * i)).abs() < 1e-6, "Vpin = {pin}");

    // In PWM al 25% a 1 kHz il pin passa un quarto del tempo alto.
    let ComponentKind::LogicOutput { model, .. } = gpio else {
        unreachable!()
    };
    let mut pwm = n.clone();
    pwm.elements[0].kind = ComponentKind::LogicOutput {
        model,
        frequency: 1e3,
        duty: 0.25,
    };
    let tr = transient(
        &pwm,
        &TransientParams {
            t_stop: 4e-3,
            t_step: 1e-6,
        },
    )
    .unwrap();
    let v = tr.voltage_trace(1);
    let high = v.iter().filter(|&&x| x > 2.5).count() as f64 / v.len() as f64;
    assert!((high - 0.25).abs() < 0.02, "frazione alta {high}");
}

#[test]
fn driver_di_gate_accende_il_mosfet() {
    // GPIO a 3,3 V → TC4420 (12 V) → gate dell'IRF540N, carico 1 Ω da 12 V.
    let mk = |level: f64| {
        let ComponentKind::LogicOutput { model, .. } = part(catalog::logic_outputs(), "ESP32")
        else {
            unreachable!()
        };
        netlist(
            5,
            vec![
                (
                    ComponentKind::LogicOutput {
                        model,
                        frequency: 0.0,
                        duty: level,
                    },
                    vec![1, 0],
                ),
                (part(catalog::gate_drivers(), "TC4420"), vec![1, 2, 0]),
                (vdc(12.0), vec![3, 0]),
                (r(1.0), vec![3, 4]),
                (part(catalog::mosfets(), "IRF540N"), vec![4, 2, 0]),
            ],
        )
    };
    let on = operating_point(&mk(1.0)).unwrap();
    assert!(
        (on.voltage(2) - 12.0).abs() < 0.01,
        "gate = {}",
        on.voltage(2)
    );
    // Rds(on) di circa 44 mΩ: quasi tutti i 12 V sul carico.
    assert!(on.voltage(4) < 0.7, "Vds = {}", on.voltage(4));
    let off = operating_point(&mk(0.0)).unwrap();
    assert!(off.voltage(2).abs() < 0.01);
    assert!((off.voltage(4) - 12.0).abs() < 0.01);
    // Il TC4429 inverte.
    let mut inv = mk(1.0);
    inv.elements[1].kind = part(catalog::gate_drivers(), "TC4429");
    assert!(operating_point(&inv).unwrap().voltage(2).abs() < 0.01);
}
