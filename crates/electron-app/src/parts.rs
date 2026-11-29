//! La tavolozza dei componenti e i loro parametri modificabili.

use electron_core::catalog;
use electron_core::units::format_si;
use electron_core::{ComponentKind, Waveform};

/// Un elemento della tavolozza.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Resistor,
    Capacitor,
    Inductor,
    VoltageDc,
    VoltageSine,
    VoltageSquare,
    VoltageTriangle,
    CurrentDc,
    /// Diodo del catalogo, per indice in [`catalog::diodes`].
    Diode(usize),
    /// Transistor bipolare del catalogo, per indice in [`catalog::bjts`].
    Bjt(usize),
    /// MOSFET del catalogo, per indice in [`catalog::mosfets`].
    Mosfet(usize),
    /// Op-amp del catalogo, per indice in [`catalog::opamps`].
    OpAmp(usize),
    /// Regolatore del catalogo, per indice in [`catalog::regulators`].
    Regulator(usize),
    /// Pin di MCU o convertitore USB-seriale, per indice in [`catalog::logic_outputs`].
    Logic(usize),
    /// Driver di gate, per indice in [`catalog::gate_drivers`].
    Driver(usize),
    /// Porta logica, per indice in [`catalog::logic_gates`].
    Gate(usize),
    /// Flip-flop, per indice in [`catalog::flip_flops`].
    FlipFlop(usize),
    /// Timer, per indice in [`catalog::timers`].
    Timer(usize),
    Ground,
    Battery9V,
    BatteryAA,
    Switch,
    Potentiometer,
    Lamp,
    Ammeter,
    Voltmeter,
}

impl PartKind {
    pub fn label(self) -> String {
        match self {
            PartKind::Resistor => "Resistore".into(),
            PartKind::Capacitor => "Condensatore".into(),
            PartKind::Inductor => "Induttore".into(),
            PartKind::VoltageDc => "Generatore DC".into(),
            PartKind::VoltageSine => "Generatore sinusoidale".into(),
            PartKind::VoltageSquare => "Onda quadra".into(),
            PartKind::VoltageTriangle => "Onda triangolare".into(),
            PartKind::CurrentDc => "Generatore di corrente".into(),
            PartKind::Diode(i) => catalog::diodes()[i].code.to_string(),
            PartKind::Bjt(i) => catalog::bjts()[i].code.to_string(),
            PartKind::Mosfet(i) => catalog::mosfets()[i].code.to_string(),
            PartKind::OpAmp(i) => match catalog::opamps()[i].code {
                "Ideale" => "Op-amp ideale".to_string(),
                code => code.to_string(),
            },
            PartKind::Regulator(i) => catalog::regulators()[i].code.to_string(),
            PartKind::Logic(i) => catalog::logic_outputs()[i].code.to_string(),
            PartKind::Driver(i) => catalog::gate_drivers()[i].code.to_string(),
            PartKind::Gate(i) => {
                let p = &catalog::logic_gates()[i];
                match &p.kind {
                    ComponentKind::LogicGate { function, .. } => {
                        format!("{} ({})", p.code, gate_short(*function))
                    }
                    _ => p.code.to_string(),
                }
            }
            PartKind::FlipFlop(i) => format!("{} (flip-flop D)", catalog::flip_flops()[i].code),
            PartKind::Timer(i) => catalog::timers()[i].code.to_string(),
            PartKind::Ground => "Massa".into(),
            PartKind::Battery9V => "Batteria 9 V".into(),
            PartKind::BatteryAA => "Pila stilo AA".into(),
            PartKind::Switch => "Interruttore".into(),
            PartKind::Potentiometer => "Potenziometro".into(),
            PartKind::Lamp => "Lampadina".into(),
            PartKind::Ammeter => "Amperometro".into(),
            PartKind::Voltmeter => "Voltmetro".into(),
        }
    }

    /// Una riga di descrizione per la tavolozza.
    pub fn subtitle(self) -> String {
        let catalog_part = |list: Vec<catalog::Part>, i: usize| list[i].description.to_string();
        match self {
            PartKind::Resistor => "1 kΩ · valori E12".into(),
            PartKind::Capacitor => "1 µF · ceramico o elettrolitico".into(),
            PartKind::Inductor => "10 mH".into(),
            PartKind::VoltageDc => "Alimentatore o batteria, 5 V".into(),
            PartKind::VoltageSine => "5 V di picco, 50 Hz".into(),
            PartKind::VoltageSquare => "0–5 V, 1 kHz".into(),
            PartKind::VoltageTriangle => "±5 V, 1 kHz".into(),
            PartKind::CurrentDc => "1 mA costante".into(),
            PartKind::Ground => "Riferimento a 0 V".into(),
            PartKind::Battery9V => "Alcalina 6LR61, resistenza interna 1,5 Ω".into(),
            PartKind::BatteryAA => "Alcalina 1,5 V, resistenza interna 0,15 Ω".into(),
            PartKind::Switch => {
                "Clic sul simbolo selezionato o Spazio per aprire e chiudere".into()
            }
            PartKind::Potentiometer => "10 kΩ con il cursore regolabile".into(),
            PartKind::Lamp => "12 V 5 W: si illumina con la potenza".into(),
            PartKind::Ammeter => "In serie: misura la corrente".into(),
            PartKind::Voltmeter => "In parallelo: misura la tensione (10 MΩ)".into(),
            PartKind::Diode(i) => catalog_part(catalog::diodes(), i),
            PartKind::Bjt(i) => catalog_part(catalog::bjts(), i),
            PartKind::Mosfet(i) => catalog_part(catalog::mosfets(), i),
            PartKind::OpAmp(i) => catalog_part(catalog::opamps(), i),
            PartKind::Regulator(i) => catalog_part(catalog::regulators(), i),
            PartKind::Logic(i) => catalog_part(catalog::logic_outputs(), i),
            PartKind::Driver(i) => catalog_part(catalog::gate_drivers(), i),
            PartKind::Gate(i) => catalog_part(catalog::logic_gates(), i),
            PartKind::FlipFlop(i) => catalog_part(catalog::flip_flops(), i),
            PartKind::Timer(i) => catalog_part(catalog::timers(), i),
        }
    }

    /// Componente con valori di partenza tipici (valori standard E12).
    pub fn create(self) -> ComponentKind {
        match self {
            PartKind::Resistor => ComponentKind::Resistor { resistance: 1e3 },
            PartKind::Capacitor => ComponentKind::Capacitor { capacitance: 1e-6 },
            PartKind::Inductor => ComponentKind::Inductor { inductance: 10e-3 },
            PartKind::VoltageDc => ComponentKind::VoltageSource {
                waveform: Waveform::Dc(5.0),
            },
            PartKind::VoltageSine => ComponentKind::VoltageSource {
                waveform: Waveform::Sine {
                    offset: 0.0,
                    amplitude: 5.0,
                    frequency: 50.0,
                    phase_deg: 0.0,
                },
            },
            PartKind::VoltageSquare => ComponentKind::VoltageSource {
                waveform: Waveform::Square {
                    low: 0.0,
                    high: 5.0,
                    frequency: 1e3,
                    duty: 0.5,
                },
            },
            PartKind::VoltageTriangle => ComponentKind::VoltageSource {
                waveform: Waveform::Triangle {
                    low: -5.0,
                    high: 5.0,
                    frequency: 1e3,
                },
            },
            PartKind::CurrentDc => ComponentKind::CurrentSource {
                waveform: Waveform::Dc(1e-3),
            },
            PartKind::Diode(i) => catalog::diodes()[i].kind.clone(),
            PartKind::Bjt(i) => catalog::bjts()[i].kind.clone(),
            PartKind::Mosfet(i) => catalog::mosfets()[i].kind.clone(),
            PartKind::OpAmp(i) => catalog::opamps()[i].kind.clone(),
            PartKind::Regulator(i) => catalog::regulators()[i].kind.clone(),
            PartKind::Logic(i) => catalog::logic_outputs()[i].kind.clone(),
            PartKind::Driver(i) => catalog::gate_drivers()[i].kind.clone(),
            PartKind::Gate(i) => catalog::logic_gates()[i].kind.clone(),
            PartKind::FlipFlop(i) => catalog::flip_flops()[i].kind.clone(),
            PartKind::Timer(i) => catalog::timers()[i].kind.clone(),
            PartKind::Ground => ComponentKind::Ground,
            PartKind::Battery9V => ComponentKind::Battery {
                voltage: 9.0,
                internal_resistance: 1.5,
            },
            PartKind::BatteryAA => ComponentKind::Battery {
                voltage: 1.5,
                internal_resistance: 0.15,
            },
            PartKind::Switch => ComponentKind::Switch { closed: true },
            PartKind::Potentiometer => ComponentKind::Potentiometer {
                resistance: 10e3,
                position: 0.5,
            },
            PartKind::Lamp => ComponentKind::Lamp {
                voltage: 12.0,
                power: 5.0,
            },
            PartKind::Ammeter => ComponentKind::Ammeter,
            PartKind::Voltmeter => ComponentKind::Voltmeter,
        }
    }

    /// Le voci della tavolozza, raggruppate.
    pub fn groups() -> Vec<(&'static str, Vec<PartKind>)> {
        vec![
            (
                "Passivi",
                vec![
                    PartKind::Resistor,
                    PartKind::Potentiometer,
                    PartKind::Capacitor,
                    PartKind::Inductor,
                ],
            ),
            (
                "Interruttori e carichi",
                vec![PartKind::Switch, PartKind::Lamp],
            ),
            (
                "Strumenti di misura",
                vec![PartKind::Ammeter, PartKind::Voltmeter],
            ),
            (
                "Generatori",
                vec![
                    PartKind::Battery9V,
                    PartKind::BatteryAA,
                    PartKind::VoltageDc,
                    PartKind::VoltageSine,
                    PartKind::VoltageSquare,
                    PartKind::VoltageTriangle,
                    PartKind::CurrentDc,
                    PartKind::Ground,
                ],
            ),
            (
                "Diodi",
                (0..catalog::diodes().len()).map(PartKind::Diode).collect(),
            ),
            (
                "Transistor",
                (0..catalog::bjts().len()).map(PartKind::Bjt).collect(),
            ),
            (
                "MOSFET",
                (0..catalog::mosfets().len())
                    .map(PartKind::Mosfet)
                    .collect(),
            ),
            (
                "Amplificatori operazionali",
                (0..catalog::opamps().len()).map(PartKind::OpAmp).collect(),
            ),
            (
                "Regolatori di tensione",
                (0..catalog::regulators().len())
                    .map(PartKind::Regulator)
                    .collect(),
            ),
            (
                "Microcontrollori e USB-seriale",
                (0..catalog::logic_outputs().len())
                    .map(PartKind::Logic)
                    .collect(),
            ),
            (
                "Driver",
                (0..catalog::gate_drivers().len())
                    .map(PartKind::Driver)
                    .collect(),
            ),
            (
                "Logica digitale",
                (0..catalog::logic_gates().len())
                    .map(PartKind::Gate)
                    .chain((0..catalog::flip_flops().len()).map(PartKind::FlipFlop))
                    .collect(),
            ),
            (
                "Timer",
                (0..catalog::timers().len()).map(PartKind::Timer).collect(),
            ),
        ]
    }
}

/// Nome breve della funzione di una porta, per la tavolozza.
fn gate_short(f: electron_core::GateFunction) -> &'static str {
    use electron_core::GateFunction as F;
    match f {
        F::Not => "NOT",
        F::SchmittNot => "NOT Schmitt",
        F::And => "AND",
        F::Nand => "NAND",
        F::Or => "OR",
        F::Nor => "NOR",
        F::Xor => "XOR",
    }
}

/// I componenti del catalogo della stessa famiglia (diodi, transistor, MOSFET, op-amp).
pub fn family(kind: &ComponentKind) -> Vec<catalog::Part> {
    match kind {
        ComponentKind::Diode { .. } => catalog::diodes(),
        ComponentKind::Bjt { .. } => catalog::bjts(),
        ComponentKind::Mosfet { .. } => catalog::mosfets(),
        ComponentKind::OpAmp { .. } => catalog::opamps(),
        ComponentKind::Regulator { .. } => catalog::regulators(),
        ComponentKind::LogicOutput { .. } => catalog::logic_outputs(),
        ComponentKind::GateDriver { .. } => catalog::gate_drivers(),
        ComponentKind::LogicGate { .. } => catalog::logic_gates(),
        ComponentKind::FlipFlop { .. } => catalog::flip_flops(),
        ComponentKind::Timer { .. } => catalog::timers(),
        _ => Vec::new(),
    }
}

/// Un parametro numerico modificabile dal pannello delle proprietà.
pub struct Field {
    pub label: &'static str,
    pub unit: &'static str,
    pub value: f64,
}

/// I parametri numerici di un componente.
pub fn fields(kind: &ComponentKind) -> Vec<Field> {
    let f = |label, unit, value| Field { label, unit, value };
    match kind {
        ComponentKind::Ground => vec![],
        ComponentKind::Switch { .. } | ComponentKind::Ammeter | ComponentKind::Voltmeter => {
            vec![]
        }
        ComponentKind::Potentiometer {
            resistance,
            position,
        } => vec![
            f("Resistenza totale", "Ω", *resistance),
            f(
                "Posizione del cursore (0 = A, 100 = B)",
                "%",
                position * 100.0,
            ),
        ],
        ComponentKind::Lamp { voltage, power } => vec![
            f("Tensione nominale", "V", *voltage),
            f("Potenza nominale", "W", *power),
        ],
        ComponentKind::Battery {
            voltage,
            internal_resistance,
        } => vec![
            f("Tensione a vuoto", "V", *voltage),
            f("Resistenza interna", "Ω", *internal_resistance),
        ],
        ComponentKind::Diode { model } if model.is_zener() => vec![
            f("Tensione Zener", "V", model.breakdown_voltage),
            f("Corrente di prova Izt", "A", model.breakdown_current),
        ],
        ComponentKind::Diode { .. } => vec![],
        ComponentKind::Regulator { model } => vec![
            f(
                if model.adjustable {
                    "Tensione di riferimento"
                } else {
                    "Tensione d'uscita"
                },
                "V",
                model.output_voltage,
            ),
            f("Dropout", "V", model.dropout),
            f("Corrente di riposo", "A", model.quiescent_current),
            f("Resistenza d'uscita", "Ω", model.output_resistance),
        ],
        ComponentKind::LogicOutput {
            model,
            frequency,
            duty,
        } => vec![
            f("Duty cycle (100 = alto, 0 = basso)", "%", duty * 100.0),
            f("Frequenza PWM", "Hz", *frequency),
            f("Alimentazione", "V", model.supply),
            f("Resistenza d'uscita", "Ω", model.output_resistance),
        ],
        ComponentKind::GateDriver { model } => vec![
            f("Alimentazione", "V", model.supply),
            f("Soglia d'ingresso", "V", model.threshold),
            f("Resistenza d'uscita", "Ω", model.output_resistance),
        ],
        ComponentKind::LogicGate { model, function }
            if *function == electron_core::GateFunction::SchmittNot =>
        {
            vec![
                f("Alimentazione", "V", model.supply),
                f("Centro delle soglie", "V", model.threshold),
                f("Isteresi", "V", model.hysteresis),
                f("Resistenza d'uscita", "Ω", model.output_resistance),
            ]
        }
        ComponentKind::LogicGate { model, .. } | ComponentKind::FlipFlop { model } => vec![
            f("Alimentazione", "V", model.supply),
            f("Soglia d'ingresso", "V", model.threshold),
            f("Resistenza d'uscita", "Ω", model.output_resistance),
        ],
        ComponentKind::Timer { model } => vec![
            f("Caduta del livello alto", "V", model.high_drop),
            f("Resistenza d'uscita", "Ω", model.output_resistance),
            f("Resistenza di scarica", "Ω", model.discharge_resistance),
            f("Corrente di riposo", "A", model.quiescent_current),
        ],
        ComponentKind::Bjt { model } => vec![
            f("Guadagno β (BF)", "", model.beta_forward),
            f("Tensione di Early", "V", model.early_voltage),
        ],
        ComponentKind::Mosfet { model } => vec![
            f("Soglia |VTO|", "V", model.threshold),
            f("Transconduttanza β", "A/V²", model.transconductance),
        ],
        ComponentKind::OpAmp { model } => vec![
            f("Guadagno ad anello aperto", "", model.open_loop_gain),
            f("Prodotto guadagno-banda", "Hz", model.gain_bandwidth),
            f("Uscita massima", "V", model.v_out_max),
            f("Uscita minima", "V", model.v_out_min),
        ],
        ComponentKind::Resistor { resistance } => vec![f("Resistenza", "Ω", *resistance)],
        ComponentKind::Capacitor { capacitance } => vec![f("Capacità", "F", *capacitance)],
        ComponentKind::Inductor { inductance } => vec![f("Induttanza", "H", *inductance)],
        ComponentKind::VoltageSource { waveform } | ComponentKind::CurrentSource { waveform } => {
            let u = if matches!(kind, ComponentKind::VoltageSource { .. }) {
                "V"
            } else {
                "A"
            };
            match *waveform {
                Waveform::Dc(v) => vec![f("Valore", u, v)],
                Waveform::Sine {
                    offset,
                    amplitude,
                    frequency,
                    phase_deg,
                } => vec![
                    f("Ampiezza", u, amplitude),
                    f("Frequenza", "Hz", frequency),
                    f("Offset", u, offset),
                    f("Fase", "°", phase_deg),
                ],
                Waveform::Square {
                    low,
                    high,
                    frequency,
                    duty,
                } => vec![
                    f("Livello basso", u, low),
                    f("Livello alto", u, high),
                    f("Frequenza", "Hz", frequency),
                    f("Duty cycle", "%", duty * 100.0),
                ],
                Waveform::Triangle {
                    low,
                    high,
                    frequency,
                }
                | Waveform::Sawtooth {
                    low,
                    high,
                    frequency,
                } => vec![
                    f("Livello basso", u, low),
                    f("Livello alto", u, high),
                    f("Frequenza", "Hz", frequency),
                ],
            }
        }
    }
}

/// Imposta il parametro `index` di un componente.
pub fn set_field(kind: &mut ComponentKind, index: usize, value: f64) {
    match kind {
        ComponentKind::Ground
        | ComponentKind::Switch { .. }
        | ComponentKind::Ammeter
        | ComponentKind::Voltmeter => {}
        ComponentKind::Potentiometer {
            resistance,
            position,
        } => match index {
            0 => *resistance = value,
            _ => *position = (value / 100.0).clamp(0.0, 1.0),
        },
        ComponentKind::Lamp { voltage, power } => match index {
            0 => *voltage = value,
            _ => *power = value,
        },
        ComponentKind::Battery {
            voltage,
            internal_resistance,
        } => match index {
            0 => *voltage = value,
            _ => *internal_resistance = value,
        },
        ComponentKind::Diode { model } => match index {
            0 => model.breakdown_voltage = value,
            _ => model.breakdown_current = value,
        },
        ComponentKind::Regulator { model } => match index {
            0 => model.output_voltage = value,
            1 => model.dropout = value,
            2 => model.quiescent_current = value,
            _ => model.output_resistance = value,
        },
        ComponentKind::LogicOutput {
            model,
            frequency,
            duty,
        } => match index {
            0 => *duty = (value / 100.0).clamp(0.0, 1.0),
            1 => *frequency = value,
            2 => model.supply = value,
            _ => model.output_resistance = value,
        },
        ComponentKind::GateDriver { model } => match index {
            0 => model.supply = value,
            1 => model.threshold = value,
            _ => model.output_resistance = value,
        },
        ComponentKind::LogicGate { model, function }
            if *function == electron_core::GateFunction::SchmittNot =>
        {
            match index {
                0 => model.supply = value,
                1 => model.threshold = value,
                2 => model.hysteresis = value,
                _ => model.output_resistance = value,
            }
        }
        ComponentKind::LogicGate { model, .. } | ComponentKind::FlipFlop { model } => match index {
            0 => model.supply = value,
            1 => model.threshold = value,
            _ => model.output_resistance = value,
        },
        ComponentKind::Timer { model } => match index {
            0 => model.high_drop = value,
            1 => model.output_resistance = value,
            2 => model.discharge_resistance = value,
            _ => model.quiescent_current = value,
        },
        ComponentKind::Bjt { model } => match index {
            0 => model.beta_forward = value,
            _ => model.early_voltage = value,
        },
        ComponentKind::Mosfet { model } => match index {
            0 => model.threshold = value,
            _ => model.transconductance = value,
        },
        ComponentKind::OpAmp { model } => match index {
            0 => model.open_loop_gain = value,
            1 => model.gain_bandwidth = value,
            2 => model.v_out_max = value,
            _ => model.v_out_min = value,
        },
        ComponentKind::Resistor { resistance } => *resistance = value,
        ComponentKind::Capacitor { capacitance } => *capacitance = value,
        ComponentKind::Inductor { inductance } => *inductance = value,
        ComponentKind::VoltageSource { waveform } | ComponentKind::CurrentSource { waveform } => {
            match waveform {
                Waveform::Dc(v) => *v = value,
                Waveform::Sine {
                    offset,
                    amplitude,
                    frequency,
                    phase_deg,
                } => match index {
                    0 => *amplitude = value,
                    1 => *frequency = value,
                    2 => *offset = value,
                    _ => *phase_deg = value,
                },
                Waveform::Square {
                    low,
                    high,
                    frequency,
                    duty,
                } => match index {
                    0 => *low = value,
                    1 => *high = value,
                    2 => *frequency = value,
                    _ => *duty = (value / 100.0).clamp(0.0, 1.0),
                },
                Waveform::Triangle {
                    low,
                    high,
                    frequency,
                }
                | Waveform::Sawtooth {
                    low,
                    high,
                    frequency,
                } => match index {
                    0 => *low = value,
                    1 => *high = value,
                    _ => *frequency = value,
                },
            }
        }
    }
}

/// Testo breve del valore principale, mostrato sullo schema.
pub fn short_value(kind: &ComponentKind) -> String {
    match kind {
        ComponentKind::Ground | ComponentKind::Ammeter | ComponentKind::Voltmeter => String::new(),
        ComponentKind::Switch { closed } => if *closed { "chiuso" } else { "aperto" }.into(),
        ComponentKind::Potentiometer {
            resistance,
            position,
        } => format!("{} · {:.0}%", format_si(*resistance, "Ω"), position * 100.0),
        ComponentKind::Lamp { voltage, power } => {
            format!("{} {}", format_si(*voltage, "V"), format_si(*power, "W"))
        }
        ComponentKind::Battery { voltage, .. } => format_si(*voltage, "V"),
        ComponentKind::Resistor { resistance } => format_si(*resistance, "Ω"),
        ComponentKind::Capacitor { capacitance } => format_si(*capacitance, "F"),
        ComponentKind::Inductor { inductance } => format_si(*inductance, "H"),
        ComponentKind::LogicOutput {
            frequency, duty, ..
        } => {
            let code = catalog::code_of(kind).unwrap_or("GPIO");
            if *duty >= 1.0 {
                format!("{code} · alto")
            } else if *duty <= 0.0 {
                format!("{code} · basso")
            } else {
                format!(
                    "{code} · PWM {} {:.0}%",
                    format_si(*frequency, "Hz"),
                    duty * 100.0
                )
            }
        }
        ComponentKind::Diode { .. }
        | ComponentKind::Bjt { .. }
        | ComponentKind::Mosfet { .. }
        | ComponentKind::OpAmp { .. }
        | ComponentKind::Regulator { .. }
        | ComponentKind::GateDriver { .. }
        | ComponentKind::LogicGate { .. }
        | ComponentKind::FlipFlop { .. }
        | ComponentKind::Timer { .. } => catalog::code_of(kind)
            .map(|c| if c == "Ideale" { "ideale" } else { c })
            .unwrap_or("personalizzato")
            .to_string(),
        ComponentKind::VoltageSource { waveform } | ComponentKind::CurrentSource { waveform } => {
            let u = if matches!(kind, ComponentKind::VoltageSource { .. }) {
                "V"
            } else {
                "A"
            };
            match *waveform {
                Waveform::Dc(v) => format_si(v, u),
                Waveform::Sine {
                    amplitude,
                    frequency,
                    ..
                } => format!("{} {}", format_si(amplitude, u), format_si(frequency, "Hz")),
                Waveform::Square {
                    high, frequency, ..
                }
                | Waveform::Triangle {
                    high, frequency, ..
                }
                | Waveform::Sawtooth {
                    high, frequency, ..
                } => format!("{} {}", format_si(high, u), format_si(frequency, "Hz")),
            }
        }
    }
}

/// Scheda di teoria collegata a un tipo di componente.
pub fn sheet_for(kind: &ComponentKind) -> &'static str {
    match kind {
        ComponentKind::Resistor { .. } => "resistore",
        ComponentKind::Potentiometer { .. }
        | ComponentKind::Lamp { .. }
        | ComponentKind::Switch { .. }
        | ComponentKind::Battery { .. } => "comandi",
        ComponentKind::Ammeter | ComponentKind::Voltmeter => "multimetro",
        ComponentKind::Capacitor { .. } => "condensatore",
        ComponentKind::Inductor { .. } => "induttore",
        ComponentKind::Diode { model } if model.is_zener() => "zener",
        ComponentKind::Diode { .. } => "diodo",
        ComponentKind::Bjt { model } if model.darlington.is_some() => "darlington",
        ComponentKind::Bjt { .. } => "transistor",
        ComponentKind::Regulator { .. } => "regolatore",
        ComponentKind::LogicOutput { .. } => "gpio",
        ComponentKind::GateDriver { .. } => "driver",
        ComponentKind::LogicGate { .. } => "porte",
        ComponentKind::FlipFlop { .. } => "flipflop",
        ComponentKind::Timer { .. } => "timer555",
        ComponentKind::Mosfet { .. } => "mosfet",
        ComponentKind::OpAmp { .. } => "opamp",
        _ => "generatori",
    }
}
