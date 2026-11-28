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
    Ground,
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
            PartKind::Ground => "Massa".into(),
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
            PartKind::Ground => ComponentKind::Ground,
        }
    }

    /// Le voci della tavolozza, raggruppate.
    pub fn groups() -> Vec<(&'static str, Vec<PartKind>)> {
        vec![
            (
                "Passivi",
                vec![PartKind::Resistor, PartKind::Capacitor, PartKind::Inductor],
            ),
            (
                "Generatori",
                vec![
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
        ]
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
        ComponentKind::Ground => {}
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
        ComponentKind::Ground => String::new(),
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
        | ComponentKind::GateDriver { .. } => catalog::code_of(kind)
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
        ComponentKind::Capacitor { .. } => "condensatore",
        ComponentKind::Inductor { .. } => "induttore",
        ComponentKind::Diode { model } if model.is_zener() => "zener",
        ComponentKind::Diode { .. } => "diodo",
        ComponentKind::Bjt { model } if model.darlington.is_some() => "darlington",
        ComponentKind::Bjt { .. } => "transistor",
        ComponentKind::Regulator { .. } => "regolatore",
        ComponentKind::LogicOutput { .. } => "gpio",
        ComponentKind::GateDriver { .. } => "driver",
        ComponentKind::Mosfet { .. } => "mosfet",
        ComponentKind::OpAmp { .. } => "opamp",
        _ => "generatori",
    }
}
