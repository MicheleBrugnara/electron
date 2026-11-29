//! Circuiti d'esempio da aprire con un clic.

use electron_core::{ComponentKind, Point, Rotation, Schematic, Waveform};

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
    Example {
        title: "LED comandato da un transistor",
        build: led_switch,
        t_stop: "4m",
        t_step: "2u",
        probes: &[(8, 14), (17, 12)],
    },
    Example {
        title: "Amplificatore invertente (LM358)",
        build: inverting_amp,
        t_stop: "3m",
        t_step: "2u",
        probes: &[(4, 4), (20, 5)],
    },
    Example {
        title: "Amplificatore a emettitore comune",
        build: common_emitter,
        t_stop: "3m",
        t_step: "2u",
        probes: &[(6, 8), (22, 5)],
    },
    Example {
        title: "Oscillatore astabile con NE555",
        build: astable_555,
        t_stop: "5m",
        t_step: "1u",
        probes: &[(12, 12), (20, 10)],
    },
    Example {
        title: "Oscillatore con 74HC14",
        build: schmitt_oscillator,
        t_stop: "5m",
        t_step: "1u",
        probes: &[(8, 6), (16, 6)],
    },
    Example {
        title: "Contatore a 2 bit (74HC74)",
        build: counter,
        t_stop: "10m",
        t_step: "5u",
        probes: &[(15, 5), (27, 5)],
    },
    Example {
        title: "Convertitore buck 12 V → 5 V",
        build: buck,
        t_stop: "5m",
        t_step: "0.5u",
        probes: &[(12, 10), (22, 10)],
    },
    Example {
        title: "Convertitore boost 5 V → 12 V",
        build: boost,
        t_stop: "10m",
        t_step: "0.5u",
        probes: &[(12, 4), (20, 4)],
    },
    Example {
        title: "Adattamento a L a 10 MHz",
        build: l_match,
        t_stop: "2u",
        t_step: "1n",
        probes: &[(10, 4), (20, 4)],
    },
    Example {
        title: "Batteria, interruttore e lampadina",
        build: lamp_circuit,
        t_stop: "10m",
        t_step: "10u",
        probes: &[(4, 4), (20, 4)],
    },
    Example {
        title: "Potenziometro come partitore",
        build: pot_divider,
        t_stop: "10m",
        t_step: "10u",
        probes: &[(4, 4), (18, 8)],
    },
];

/// Un componente del catalogo, per sigla.
pub(crate) fn part(list: Vec<electron_core::catalog::Part>, code: &str) -> ComponentKind {
    list.into_iter()
        .find(|p| p.code == code)
        .map(|p| p.kind)
        .unwrap_or_else(|| panic!("{code} non è nel catalogo"))
}

pub(crate) fn r(ohm: f64) -> ComponentKind {
    ComponentKind::Resistor { resistance: ohm }
}

/// Collega in sequenza i punti con fili rettilinei.
pub(crate) fn wires(s: &mut Schematic, points: &[(i32, i32)]) {
    for w in points.windows(2) {
        s.add_wire(Point::new(w[0].0, w[0].1), Point::new(w[1].0, w[1].1));
    }
}

fn led_switch() -> Schematic {
    use electron_core::catalog::{bjts, diodes};
    let mut s = Schematic::new();
    // Alimentazione 9 V: + in (4, 4).
    source(&mut s, Waveform::Dc(9.0));
    // Segnale di comando: onda quadra 0–5 V a 500 Hz, + in (8, 8).
    s.add(
        ComponentKind::VoltageSource {
            waveform: Waveform::Square {
                low: 0.0,
                high: 5.0,
                frequency: 500.0,
                duty: 0.5,
            },
        },
        Point::new(8, 10),
        Rotation::R90,
    );
    s.add(r(4.7e3), Point::new(12, 8), Rotation::R0);
    s.add(part(bjts(), "2N2222A"), Point::new(16, 8), Rotation::R0);
    s.add(
        part(diodes(), "LED rosso 5 mm"),
        Point::new(17, 2),
        Rotation::R90,
    );
    s.add(r(330.0), Point::new(17, -4), Rotation::R90);
    wires(&mut s, &[(8, 8), (10, 8)]);
    wires(&mut s, &[(17, 4), (17, 6)]);
    wires(&mut s, &[(17, -2), (17, 0)]);
    wires(&mut s, &[(4, 4), (4, -6), (17, -6)]);
    wires(&mut s, &[(17, 10), (17, 12)]);
    wires(&mut s, &[(4, 12), (8, 12), (17, 12)]);
    // Sposta tutto in basso, perché l'alimentazione del LED sta sopra lo schema.
    translate(&mut s, 0, 6);
    s
}

fn translate(s: &mut Schematic, dx: i32, dy: i32) {
    let d = Point::new(dx, dy);
    for c in &mut s.components {
        c.position = c.position + d;
    }
    for w in &mut s.wires {
        w.a = w.a + d;
        w.b = w.b + d;
    }
}

fn inverting_amp() -> Schematic {
    use electron_core::catalog::opamps;
    let mut s = Schematic::new();
    source(
        &mut s,
        Waveform::Sine {
            offset: 0.0,
            amplitude: 0.5,
            frequency: 1e3,
            phase_deg: 0.0,
        },
    );
    s.add(r(1e3), Point::new(8, 4), Rotation::R0);
    s.add(r(10e3), Point::new(16, 1), Rotation::R0);
    // Op-amp: − in (13, 4), + in (13, 6), uscita in (19, 5).
    s.add(part(opamps(), "LM358"), Point::new(16, 5), Rotation::R0);
    s.add(ComponentKind::Ground, Point::new(13, 8), Rotation::R0);
    s.add(r(10e3), Point::new(22, 8), Rotation::R90);
    wires(&mut s, &[(4, 4), (6, 4)]);
    wires(&mut s, &[(10, 4), (13, 4)]);
    wires(&mut s, &[(12, 4), (12, 1), (14, 1)]);
    wires(&mut s, &[(18, 1), (20, 1), (20, 5)]);
    wires(&mut s, &[(19, 5), (22, 5), (22, 6)]);
    wires(&mut s, &[(13, 6), (13, 8)]);
    wires(&mut s, &[(22, 10), (22, 12)]);
    wires(&mut s, &[(4, 12), (22, 12)]);
    s
}

fn common_emitter() -> Schematic {
    use electron_core::catalog::bjts;
    let mut s = Schematic::new();
    // Alimentazione 12 V: + in (2, 6), − in (2, 10).
    s.add(
        ComponentKind::VoltageSource {
            waveform: Waveform::Dc(12.0),
        },
        Point::new(2, 8),
        Rotation::R90,
    );
    s.add(ComponentKind::Ground, Point::new(2, 14), Rotation::R0);
    wires(&mut s, &[(2, 10), (2, 14)]);
    wires(&mut s, &[(2, 6), (2, 0), (17, 0)]);
    // Partitore di polarizzazione 47 kΩ / 10 kΩ sulla base.
    s.add(r(47e3), Point::new(12, 3), Rotation::R90);
    s.add(r(10e3), Point::new(12, 11), Rotation::R90);
    wires(&mut s, &[(12, 0), (12, 1)]);
    wires(&mut s, &[(12, 5), (12, 9)]);
    wires(&mut s, &[(12, 13), (12, 14)]);
    // Transistor: base (14, 7), collettore (17, 5), emettitore (17, 9).
    s.add(part(bjts(), "BC547B"), Point::new(16, 7), Rotation::R0);
    wires(&mut s, &[(12, 7), (14, 7)]);
    s.add(r(4.7e3), Point::new(17, 2), Rotation::R90);
    wires(&mut s, &[(17, 4), (17, 5)]);
    s.add(r(1e3), Point::new(17, 12), Rotation::R90);
    wires(&mut s, &[(17, 9), (17, 10)]);
    // Ingresso: sinusoide 200 mV a 1 kHz con condensatore di accoppiamento.
    s.add(
        ComponentKind::VoltageSource {
            waveform: Waveform::Sine {
                offset: 0.0,
                amplitude: 0.2,
                frequency: 1e3,
                phase_deg: 0.0,
            },
        },
        Point::new(6, 10),
        Rotation::R90,
    );
    s.add(
        ComponentKind::Capacitor { capacitance: 10e-6 },
        Point::new(10, 7),
        Rotation::R0,
    );
    wires(&mut s, &[(6, 8), (6, 7), (8, 7)]);
    wires(&mut s, &[(6, 12), (6, 14)]);
    // Uscita: condensatore di accoppiamento e carico 10 kΩ.
    s.add(
        ComponentKind::Capacitor { capacitance: 10e-6 },
        Point::new(20, 5),
        Rotation::R0,
    );
    wires(&mut s, &[(17, 5), (18, 5)]);
    s.add(r(10e3), Point::new(22, 9), Rotation::R90);
    wires(&mut s, &[(22, 5), (22, 7)]);
    wires(&mut s, &[(22, 11), (22, 14)]);
    wires(&mut s, &[(2, 14), (22, 14)]);
    s
}

fn astable_555() -> Schematic {
    use electron_core::catalog::{diodes, timers};
    let mut s = Schematic::new();
    source(&mut s, Waveform::Dc(9.0));
    // 555 al centro: VCC (16, 6), GND (16, 14), DIS (12, 8), THR (12, 10), TRIG (12, 12),
    // OUT (20, 10).
    s.add(part(timers(), "NE555"), Point::new(16, 10), Rotation::R0);
    wires(&mut s, &[(4, 4), (4, 2), (16, 2), (16, 6)]);
    // R1 dall'alimentazione a DIS, R2 da DIS al condensatore.
    s.add(r(1e3), Point::new(9, 4), Rotation::R90);
    s.add(r(10e3), Point::new(9, 10), Rotation::R90);
    s.add(
        ComponentKind::Capacitor {
            capacitance: 100e-9,
        },
        Point::new(9, 14),
        Rotation::R90,
    );
    wires(&mut s, &[(9, 6), (9, 8), (12, 8)]);
    wires(&mut s, &[(9, 12), (12, 12), (12, 10)]);
    // Uscita su un LED con 1 kΩ in serie.
    s.add(r(1e3), Point::new(22, 10), Rotation::R0);
    s.add(
        part(diodes(), "LED rosso 5 mm"),
        Point::new(24, 14),
        Rotation::R90,
    );
    wires(&mut s, &[(24, 10), (24, 12)]);
    // Massa comune in basso.
    wires(&mut s, &[(4, 12), (4, 18), (9, 18), (16, 18), (24, 18)]);
    wires(&mut s, &[(9, 16), (9, 18)]);
    wires(&mut s, &[(16, 14), (16, 18)]);
    wires(&mut s, &[(24, 16), (24, 18)]);
    s
}

fn schmitt_oscillator() -> Schematic {
    use electron_core::catalog::logic_gates;
    let mut s = Schematic::new();
    s.add(
        part(logic_gates(), "74HC14"),
        Point::new(12, 6),
        Rotation::R0,
    );
    // Resistenza di retroazione dall'uscita all'ingresso, condensatore verso massa.
    s.add(r(10e3), Point::new(12, 2), Rotation::R0);
    wires(&mut s, &[(15, 6), (16, 6), (16, 2), (14, 2)]);
    wires(&mut s, &[(10, 2), (8, 2), (8, 6), (9, 6)]);
    s.add(
        ComponentKind::Capacitor {
            capacitance: 100e-9,
        },
        Point::new(8, 8),
        Rotation::R90,
    );
    s.add(ComponentKind::Ground, Point::new(8, 12), Rotation::R0);
    wires(&mut s, &[(8, 10), (8, 12)]);
    s
}

fn counter() -> Schematic {
    use electron_core::catalog::flip_flops;
    let mut s = Schematic::new();
    source(
        &mut s,
        Waveform::Square {
            low: 0.0,
            high: 5.0,
            frequency: 1e3,
            duty: 0.5,
        },
    );
    // Due flip-flop con Q̄ riportato su D: ognuno divide per 2. Il secondo prende il clock
    // da Q̄ del primo, così i due Q contano in avanti 0, 1, 2, 3.
    s.add(
        part(flip_flops(), "74HC74"),
        Point::new(12, 6),
        Rotation::R0,
    );
    s.add(
        part(flip_flops(), "74HC74"),
        Point::new(24, 6),
        Rotation::R0,
    );
    wires(&mut s, &[(4, 4), (6, 4), (6, 7), (9, 7)]);
    wires(&mut s, &[(15, 7), (17, 7), (17, 2), (8, 2), (8, 5), (9, 5)]);
    wires(&mut s, &[(17, 7), (21, 7)]);
    wires(
        &mut s,
        &[(27, 7), (29, 7), (29, 2), (20, 2), (20, 5), (21, 5)],
    );
    s
}

fn pwm(high: f64, duty: f64) -> ComponentKind {
    ComponentKind::VoltageSource {
        waveform: Waveform::Square {
            low: 0.0,
            high,
            frequency: 50e3,
            duty,
        },
    }
}

fn buck() -> Schematic {
    use electron_core::catalog::{diodes, mosfets};
    let mut s = Schematic::new();
    source(&mut s, Waveform::Dc(12.0));
    // MOSFET P in orizzontale: source (6, 4) verso l'alimentazione, drain (10, 4) sul nodo
    // di commutazione, gate (8, 1) in alto. Conduce quando il gate è a 0 V.
    s.add(part(mosfets(), "IRF9540N"), Point::new(8, 3), Rotation::R90);
    wires(&mut s, &[(4, 4), (6, 4)]);
    wires(&mut s, &[(10, 4), (12, 4)]);
    // Comando PWM a 50 kHz sopra il MOSFET: gate basso per il 42% del periodo.
    s.add(pwm(12.0, 0.58), Point::new(8, -3), Rotation::R270);
    wires(&mut s, &[(8, -1), (8, 1)]);
    s.add(ComponentKind::Ground, Point::new(12, -5), Rotation::R0);
    wires(&mut s, &[(8, -5), (12, -5)]);
    // Diodo di ricircolo dal nodo di commutazione verso massa.
    s.add(part(diodes(), "SS34"), Point::new(12, 6), Rotation::R270);
    wires(&mut s, &[(12, 8), (12, 12)]);
    // Filtro LC e carico da 5 Ω (1 A).
    s.add(
        ComponentKind::Inductor { inductance: 100e-6 },
        Point::new(16, 4),
        Rotation::R0,
    );
    s.add(
        ComponentKind::Capacitor {
            capacitance: 100e-6,
        },
        Point::new(18, 8),
        Rotation::R90,
    );
    s.add(r(5.0), Point::new(22, 8), Rotation::R90);
    wires(&mut s, &[(12, 4), (14, 4)]);
    wires(&mut s, &[(18, 4), (18, 6)]);
    wires(&mut s, &[(18, 4), (22, 4), (22, 6)]);
    wires(&mut s, &[(18, 10), (18, 12)]);
    wires(&mut s, &[(22, 10), (22, 12)]);
    wires(&mut s, &[(4, 12), (12, 12), (18, 12), (22, 12)]);
    translate(&mut s, 0, 6);
    s
}

fn boost() -> Schematic {
    use electron_core::catalog::{diodes, mosfets};
    let mut s = Schematic::new();
    source(&mut s, Waveform::Dc(5.0));
    s.add(
        ComponentKind::Inductor { inductance: 100e-6 },
        Point::new(8, 4),
        Rotation::R0,
    );
    wires(&mut s, &[(4, 4), (6, 4)]);
    wires(&mut s, &[(10, 4), (12, 4)]);
    // MOSFET N verso massa: drain (12, 6), gate (9, 8), source (12, 10).
    s.add(part(mosfets(), "IRLZ44N"), Point::new(11, 8), Rotation::R0);
    wires(&mut s, &[(12, 4), (12, 6)]);
    // Comando PWM 0–5 V a 50 kHz con duty 60%: Vout ≈ Vin / (1 − D).
    s.add(pwm(5.0, 0.6), Point::new(7, 10), Rotation::R90);
    wires(&mut s, &[(7, 8), (9, 8)]);
    s.add(part(diodes(), "SS34"), Point::new(14, 4), Rotation::R0);
    s.add(
        ComponentKind::Capacitor {
            capacitance: 100e-6,
        },
        Point::new(16, 8),
        Rotation::R90,
    );
    s.add(r(50.0), Point::new(20, 8), Rotation::R90);
    wires(&mut s, &[(16, 4), (16, 6)]);
    wires(&mut s, &[(16, 4), (20, 4), (20, 6)]);
    wires(&mut s, &[(12, 10), (12, 12)]);
    wires(&mut s, &[(16, 10), (16, 12)]);
    wires(&mut s, &[(20, 10), (20, 12)]);
    wires(&mut s, &[(4, 12), (7, 12), (12, 12), (16, 12), (20, 12)]);
    s
}

fn l_match() -> Schematic {
    let mut s = Schematic::new();
    // Generatore da 50 Ω (sinusoide a 10 MHz) e carico da 200 Ω, adattati da una rete a
    // L: Q = √(200/50 − 1), L = Q·50/ω ≈ 1,38 µH, C = Q/(200·ω) ≈ 138 pF.
    source(
        &mut s,
        Waveform::Sine {
            offset: 0.0,
            amplitude: 1.0,
            frequency: 10e6,
            phase_deg: 0.0,
        },
    );
    s.add(r(50.0), Point::new(8, 4), Rotation::R0);
    wires(&mut s, &[(4, 4), (6, 4)]);
    s.add(
        ComponentKind::Inductor {
            inductance: 1.38e-6,
        },
        Point::new(14, 4),
        Rotation::R0,
    );
    wires(&mut s, &[(10, 4), (12, 4)]);
    s.add(
        ComponentKind::Capacitor {
            capacitance: 138e-12,
        },
        Point::new(16, 8),
        Rotation::R90,
    );
    s.add(r(200.0), Point::new(20, 8), Rotation::R90);
    wires(&mut s, &[(16, 4), (16, 6)]);
    wires(&mut s, &[(16, 4), (20, 4), (20, 6)]);
    wires(&mut s, &[(16, 10), (16, 12)]);
    wires(&mut s, &[(20, 10), (20, 12)]);
    wires(&mut s, &[(4, 12), (16, 12), (20, 12)]);
    s
}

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

fn lamp_circuit() -> Schematic {
    let mut s = Schematic::new();
    s.add(
        ComponentKind::Battery {
            voltage: 9.0,
            internal_resistance: 1.5,
        },
        Point::new(4, 8),
        Rotation::R90,
    );
    s.add(ComponentKind::Ground, Point::new(4, 12), Rotation::R0);
    s.add_wire(Point::new(4, 10), Point::new(4, 12));
    s.add_wire(Point::new(4, 6), Point::new(4, 4));
    s.add_wire(Point::new(4, 4), Point::new(6, 4));
    s.add(
        ComponentKind::Switch { closed: true },
        Point::new(8, 4),
        Rotation::R0,
    );
    s.add_wire(Point::new(10, 4), Point::new(14, 4));
    s.add(ComponentKind::Ammeter, Point::new(16, 4), Rotation::R0);
    s.add_wire(Point::new(18, 4), Point::new(20, 4));
    s.add(
        ComponentKind::Lamp {
            voltage: 12.0,
            power: 5.0,
        },
        Point::new(20, 8),
        Rotation::R90,
    );
    s.add_wire(Point::new(20, 4), Point::new(20, 6));
    s.add_wire(Point::new(20, 10), Point::new(20, 12));
    s.add(ComponentKind::Voltmeter, Point::new(25, 8), Rotation::R90);
    s.add_wire(Point::new(20, 4), Point::new(25, 4));
    s.add_wire(Point::new(25, 4), Point::new(25, 6));
    s.add_wire(Point::new(25, 10), Point::new(25, 12));
    s.add_wire(Point::new(4, 12), Point::new(25, 12));
    s
}

fn pot_divider() -> Schematic {
    let mut s = Schematic::new();
    source(&mut s, Waveform::Dc(10.0));
    s.add(
        ComponentKind::Potentiometer {
            resistance: 10e3,
            position: 0.3,
        },
        Point::new(12, 8),
        Rotation::R90,
    );
    s.add_wire(Point::new(4, 4), Point::new(12, 4));
    s.add_wire(Point::new(12, 4), Point::new(12, 6));
    s.add_wire(Point::new(12, 10), Point::new(12, 12));
    s.add_wire(Point::new(4, 12), Point::new(12, 12));
    s.add_wire(Point::new(14, 8), Point::new(18, 8));
    s.add(ComponentKind::Voltmeter, Point::new(18, 10), Rotation::R90);
    s.add_wire(Point::new(18, 12), Point::new(12, 12));
    s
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
        part(electron_core::catalog::diodes(), "1N4007"),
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

    /// Ampiezza picco-picco di una traccia, dopo il primo millisecondo.
    fn peak_to_peak(ex: usize, probe: usize) -> f64 {
        let e = &EXAMPLES[ex];
        let s = (e.build)();
        let n = electron_core::Netlist::from_schematic(&s).unwrap();
        let p = electron_sim::TransientParams {
            t_stop: electron_core::units::parse_si(e.t_stop).unwrap(),
            t_step: electron_core::units::parse_si(e.t_step).unwrap(),
        };
        let tr = electron_sim::transient(&n, &p).unwrap();
        let (x, y) = e.probes[probe];
        let node = n.point_nodes[&Point::new(x, y)];
        let v: Vec<f64> = tr
            .time
            .iter()
            .zip(tr.voltage_trace(node))
            .filter(|(t, _)| **t > 1e-3)
            .map(|(_, v)| v)
            .collect();
        let max = v.iter().cloned().fold(f64::MIN, f64::max);
        let min = v.iter().cloned().fold(f64::MAX, f64::min);
        max - min
    }

    #[test]
    fn guadagni_degli_amplificatori() {
        // Invertente: 1 V picco-picco in ingresso, guadagno −10.
        let inv = peak_to_peak(4, 1);
        assert!((inv - 10.0).abs() < 0.05, "invertente: {inv} Vpp");
        // Emettitore comune senza bypass: guadagno ≈ −(RC ∥ RL)/RE ≈ −3,2.
        let ce = peak_to_peak(5, 1) / 0.4;
        assert!((2.8..3.4).contains(&ce), "emettitore comune: guadagno {ce}");
    }

    #[test]
    fn il_led_si_accende_e_si_spegne() {
        // Sul collettore la tensione oscilla quasi tra 9 V meno il LED e la saturazione.
        let swing = peak_to_peak(3, 1);
        assert!(swing > 6.0, "escursione del collettore {swing} V");
    }
}
