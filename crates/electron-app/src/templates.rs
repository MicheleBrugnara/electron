//! Modelli di progetto: blocchi di circuito pronti da inserire nello schema, ognuno con la
//! sua scheda che spiega come si scelgono i valori.

use electron_core::catalog::{bjts, diodes, gate_drivers, logic_outputs, mosfets, regulators};
use electron_core::{ComponentKind, Point, Rotation, Schematic, Waveform};

use crate::examples::{part, r, wires};

pub struct Template {
    pub title: &'static str,
    /// Scheda di electron-learn con la spiegazione.
    pub sheet: &'static str,
    pub build: fn() -> Schematic,
    /// Durata e passo consigliati per il transitorio.
    pub t_stop: &'static str,
    pub t_step: &'static str,
    /// Punti dove mettere le sonde dell'oscilloscopio (al massimo due).
    pub probes: &'static [(i32, i32)],
}

pub const TEMPLATES: &[Template] = &[
    Template {
        title: "Alimentazione 5 V → 3,3 V con LDO",
        sheet: "modello-ldo",
        build: ldo_supply,
        t_stop: "30m",
        t_step: "20u",
        probes: &[(-2, 4), (14, 4)],
    },
    Template {
        title: "LED su un GPIO",
        sheet: "modello-led-gpio",
        build: led_gpio,
        t_stop: "4m",
        t_step: "2u",
        probes: &[(2, 4), (10, 4)],
    },
    Template {
        title: "MOSFET low-side da 3,3 V",
        sheet: "modello-low-side",
        build: low_side_mosfet,
        t_stop: "3m",
        t_step: "1u",
        probes: &[(10, 8), (17, 6)],
    },
    Template {
        title: "Relè pilotato da un transistor",
        sheet: "modello-rele",
        build: relay_driver,
        t_stop: "30m",
        t_step: "5u",
        probes: &[(10, 8), (17, 6)],
    },
    Template {
        title: "Adattamento di livello 5 V → 3,3 V",
        sheet: "modello-livelli",
        build: level_shifter,
        t_stop: "300u",
        t_step: "200n",
        probes: &[(2, 4), (12, 4)],
    },
    Template {
        title: "Zener di protezione su un ingresso",
        sheet: "modello-zener",
        build: zener_clamp,
        t_stop: "60m",
        t_step: "20u",
        probes: &[(4, 4), (14, 4)],
    },
    Template {
        title: "Driver di gate per MOSFET di potenza",
        sheet: "modello-gate-driver",
        build: gate_driver,
        t_stop: "150u",
        t_step: "10n",
        probes: &[(14, 8), (17, 4)],
    },
];

fn ground(s: &mut Schematic, x: i32, y: i32) {
    s.add(ComponentKind::Ground, Point::new(x, y), Rotation::R0);
}

/// Componente verticale (terminale 0 in alto) centrato in (x, y).
fn vertical(s: &mut Schematic, kind: ComponentKind, x: i32, y: i32) {
    s.add(kind, Point::new(x, y), Rotation::R90);
}

fn dc(v: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Dc(v),
    }
}

fn capacitor(f: f64) -> ComponentKind {
    ComponentKind::Capacitor { capacitance: f }
}

/// Pin di un microcontrollore del catalogo, fisso alto o in PWM.
fn gpio(code: &str, frequency: f64, duty: f64) -> ComponentKind {
    match part(logic_outputs(), code) {
        ComponentKind::LogicOutput { model, .. } => ComponentKind::LogicOutput {
            model,
            frequency,
            duty,
        },
        other => other,
    }
}

fn ldo_supply() -> Schematic {
    let mut s = Schematic::new();
    // Ingresso 5 V con 0,5 V di ripple a 100 Hz, come dopo un raddrizzatore.
    vertical(
        &mut s,
        ComponentKind::VoltageSource {
            waveform: Waveform::Sine {
                offset: 5.0,
                amplitude: 0.5,
                frequency: 100.0,
                phase_deg: 0.0,
            },
        },
        -2,
        6,
    );
    vertical(&mut s, capacitor(10e-6), 5, 6);
    // Regolatore: IN (8, 4), GND (11, 6), OUT (14, 4).
    s.add(
        part(regulators(), "AMS1117-3.3"),
        Point::new(11, 4),
        Rotation::R0,
    );
    vertical(&mut s, capacitor(22e-6), 17, 6);
    vertical(&mut s, r(33.0), 21, 6);
    ground(&mut s, -2, 10);
    wires(&mut s, &[(-2, 4), (8, 4)]);
    wires(&mut s, &[(14, 4), (21, 4)]);
    wires(&mut s, &[(-2, 8), (-2, 10), (21, 10), (21, 8)]);
    wires(&mut s, &[(5, 8), (5, 10)]);
    wires(&mut s, &[(11, 6), (11, 10)]);
    wires(&mut s, &[(17, 8), (17, 10)]);
    s
}

fn led_gpio() -> Schematic {
    let mut s = Schematic::new();
    vertical(&mut s, gpio("ESP32", 1e3, 1.0), 2, 6);
    s.add(r(270.0), Point::new(6, 4), Rotation::R0);
    vertical(&mut s, part(diodes(), "LED rosso 5 mm"), 10, 6);
    ground(&mut s, 2, 10);
    wires(&mut s, &[(2, 4), (4, 4)]);
    wires(&mut s, &[(8, 4), (10, 4)]);
    wires(&mut s, &[(2, 8), (2, 10), (10, 10), (10, 8)]);
    s
}

/// Comando di un carico induttivo da 12 V: `switch` sta in (12, 8), con il terminale di
/// comando in (10, 8), il drain/collettore in (13, 6) e il source/emettitore in (13, 10).
/// Il carico è una resistenza con un'induttanza in serie, con il diodo di ricircolo in
/// parallelo.
fn inductive_load(
    s: &mut Schematic,
    switch: ComponentKind,
    supply: f64,
    load_r: f64,
    load_l: f64,
    diode: &str,
) {
    s.add(switch, Point::new(12, 8), Rotation::R0);
    // Alimentazione del carico: + in (22, 7), − in (22, 11).
    vertical(s, dc(supply), 22, 9);
    vertical(s, ComponentKind::Inductor { inductance: load_l }, 13, 0);
    vertical(s, r(load_r), 13, 4);
    // Diodo di ricircolo: anodo sul drain (17, 4), catodo verso l'alimentazione (17, 0).
    s.add(part(diodes(), diode), Point::new(17, 2), Rotation::R270);
    wires(s, &[(13, -2), (22, -2), (22, 7)]);
    wires(s, &[(17, 0), (17, -2)]);
    wires(s, &[(13, 6), (17, 6), (17, 4)]);
    wires(s, &[(13, 10), (13, 14), (22, 14), (22, 11)]);
}

/// Il pin del microcontrollore a sinistra, con la resistenza in serie fino al terminale di
/// comando in (10, 8) e la massa collegata alla linea di massa in basso (y = 14).
fn gpio_with_resistor(s: &mut Schematic, pin: ComponentKind, resistor: f64) {
    // Pin: uscita (−4, 8), massa (−4, 12).
    vertical(s, pin, -4, 10);
    s.add(r(resistor), Point::new(0, 8), Rotation::R0);
    ground(s, -4, 14);
    wires(s, &[(-4, 8), (-2, 8)]);
    wires(s, &[(2, 8), (10, 8)]);
    wires(s, &[(-4, 12), (-4, 14), (13, 14)]);
}

fn low_side_mosfet() -> Schematic {
    let mut s = Schematic::new();
    // GPIO in PWM a 1 kHz, con 100 Ω sul gate.
    gpio_with_resistor(&mut s, gpio("ESP32", 1e3, 0.5), 100.0);
    // Resistenza di pull-down sul gate.
    vertical(&mut s, r(10e3), 5, 11);
    wires(&mut s, &[(5, 8), (5, 9)]);
    wires(&mut s, &[(5, 13), (5, 14)]);
    inductive_load(&mut s, part(mosfets(), "AO3400"), 12.0, 10.0, 1e-3, "SS34");
    s
}

fn relay_driver() -> Schematic {
    let mut s = Schematic::new();
    // GPIO dell'ATmega328P a 5 V: il relè scatta 50 volte al secondo.
    gpio_with_resistor(&mut s, gpio("ATmega328P", 50.0, 0.5), 1e3);
    // Bobina di un relè da 5 V: 70 Ω e circa 30 mH.
    inductive_load(&mut s, part(bjts(), "BC547B"), 5.0, 70.0, 30e-3, "1N4148");
    s
}

fn level_shifter() -> Schematic {
    let mut s = Schematic::new();
    // TX di un Arduino Uno: un segnale a 5 V a 10 kHz.
    vertical(&mut s, gpio("ATmega328P", 10e3, 0.5), 2, 6);
    s.add(r(1.8e3), Point::new(6, 4), Rotation::R0);
    vertical(&mut s, r(3.3e3), 10, 6);
    ground(&mut s, 2, 10);
    wires(&mut s, &[(2, 4), (4, 4)]);
    wires(&mut s, &[(8, 4), (12, 4)]);
    wires(&mut s, &[(2, 8), (2, 10), (10, 10), (10, 8)]);
    s
}

fn zener_clamp() -> Schematic {
    let mut s = Schematic::new();
    // Segnale a ±12 V, 50 Hz: + in (4, 4), − in (4, 8).
    vertical(
        &mut s,
        ComponentKind::VoltageSource {
            waveform: Waveform::Sine {
                offset: 0.0,
                amplitude: 12.0,
                frequency: 50.0,
                phase_deg: 0.0,
            },
        },
        4,
        6,
    );
    s.add(r(1e3), Point::new(8, 4), Rotation::R0);
    // Zener verso massa: catodo in alto (12, 6), anodo in basso (12, 10).
    s.add(
        part(diodes(), "BZX55C3V3"),
        Point::new(12, 8),
        Rotation::R270,
    );
    ground(&mut s, 4, 12);
    wires(&mut s, &[(4, 4), (6, 4)]);
    wires(&mut s, &[(10, 4), (14, 4)]);
    wires(&mut s, &[(12, 4), (12, 6)]);
    wires(&mut s, &[(4, 8), (4, 12), (12, 12), (12, 10)]);
    s
}

fn gate_driver() -> Schematic {
    let mut s = Schematic::new();
    // GPIO dell'ESP32 in PWM a 20 kHz: uscita (−4, 8), massa (−4, 12).
    vertical(&mut s, gpio("ESP32", 20e3, 0.5), -4, 10);
    // Driver: IN (1, 8), OUT (7, 8), GND (4, 10).
    s.add(
        part(gate_drivers(), "TC4420"),
        Point::new(4, 8),
        Rotation::R0,
    );
    s.add(r(10.0), Point::new(10, 8), Rotation::R0);
    // MOSFET: gate (14, 8), drain (17, 6), source (17, 10).
    s.add(part(mosfets(), "IRF540N"), Point::new(16, 8), Rotation::R0);
    // Capacità d'ingresso del MOSFET (Ciss dal datasheet), tra gate e source.
    vertical(&mut s, capacitor(2.2e-9), 13, 11);
    // Carico da 2 Ω tra il drain e i 12 V.
    vertical(&mut s, r(2.0), 17, 2);
    vertical(&mut s, dc(12.0), 22, 9);
    ground(&mut s, -4, 14);
    wires(&mut s, &[(-4, 8), (1, 8)]);
    wires(&mut s, &[(7, 8), (8, 8)]);
    wires(&mut s, &[(12, 8), (14, 8)]);
    wires(&mut s, &[(13, 8), (13, 9)]);
    wires(&mut s, &[(13, 13), (13, 14)]);
    wires(&mut s, &[(4, 10), (4, 14)]);
    wires(&mut s, &[(17, 4), (17, 6)]);
    wires(&mut s, &[(17, 10), (17, 14)]);
    wires(&mut s, &[(17, 0), (22, 0), (22, 7)]);
    wires(&mut s, &[(22, 11), (22, 14)]);
    wires(&mut s, &[(-4, 12), (-4, 14), (22, 14)]);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use electron_core::units::parse_si;
    use electron_core::Netlist;
    use electron_sim::TransientParams;

    fn run(i: usize) -> (Netlist, electron_sim::Transient) {
        let t = &TEMPLATES[i];
        let s = (t.build)();
        let n = Netlist::from_schematic(&s).unwrap_or_else(|e| panic!("{}: {e}", t.title));
        electron_sim::operating_point(&n).unwrap_or_else(|e| panic!("{}: {e}", t.title));
        let p = TransientParams {
            t_stop: parse_si(t.t_stop).unwrap(),
            t_step: parse_si(t.t_step).unwrap(),
        };
        let tr = electron_sim::transient(&n, &p).unwrap_or_else(|e| panic!("{}: {e}", t.title));
        (n, tr)
    }

    /// Traccia della sonda `k` del modello `i`.
    fn probe(i: usize, k: usize) -> Vec<f64> {
        let (n, tr) = run(i);
        let (x, y) = TEMPLATES[i].probes[k];
        let node = n.point_nodes[&Point::new(x, y)];
        tr.voltage_trace(node)
    }

    fn range(v: &[f64]) -> (f64, f64) {
        let lo = v.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    }

    #[test]
    fn tutti_i_modelli_si_simulano_e_hanno_la_scheda() {
        for (i, t) in TEMPLATES.iter().enumerate() {
            assert!(
                t.probes.len() <= 2,
                "{}: l'oscilloscopio ha due canali",
                t.title
            );
            run(i);
            assert!(electron_learn::sheet(t.sheet).is_some(), "{}", t.sheet);
        }
    }

    #[test]
    fn ldo_toglie_il_ripple() {
        let (lo, hi) = range(&probe(0, 1));
        assert!(lo > 3.25 && hi < 3.32, "uscita tra {lo} e {hi}");
    }

    #[test]
    fn low_side_il_diodo_limita_il_drain() {
        let (lo, hi) = range(&probe(2, 1));
        assert!(lo < 0.2, "acceso: {lo}");
        assert!(hi > 12.0 && hi < 13.0, "picco sul drain: {hi}");
    }

    #[test]
    fn rele_il_transistor_satura() {
        let (lo, hi) = range(&probe(3, 1));
        assert!(lo < 0.3, "Vce acceso = {lo}");
        assert!(hi > 5.0 && hi < 6.2, "picco = {hi}");
    }

    #[test]
    fn livelli_a_3v3() {
        let (_, hi) = range(&probe(4, 1));
        assert!((hi - 3.24).abs() < 0.05, "alto = {hi}");
    }

    #[test]
    fn zener_taglia_il_segnale() {
        let (lo, hi) = range(&probe(5, 1));
        assert!(hi > 3.2 && hi < 3.8, "massimo = {hi}");
        assert!(lo > -0.9 && lo < -0.5, "minimo = {lo}");
    }

    #[test]
    fn driver_porta_il_gate_a_12v() {
        let (_, hi) = range(&probe(6, 0));
        assert!(hi > 11.5, "gate = {hi}");
        let (lo, _) = range(&probe(6, 1));
        assert!(lo < 0.5, "drain acceso = {lo}");
    }
}
