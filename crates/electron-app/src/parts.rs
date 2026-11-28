//! La tavolozza dei componenti e i loro parametri modificabili.

use electron_core::catalog;
use electron_core::units::format_si;
use electron_core::{ComponentKind, DiodeModel, Waveform};

/// Un elemento della tavolozza.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Resistor,
    Capacitor,
    Inductor,
    VoltageDc,
    VoltageSine,
    VoltageSquare,
    CurrentDc,
    /// Diodo del catalogo, per indice in [`catalog::diodes`].
    Diode(usize),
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
            PartKind::CurrentDc => "Generatore di corrente".into(),
            PartKind::Diode(i) => catalog::diodes()[i].code.to_string(),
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
            PartKind::CurrentDc => ComponentKind::CurrentSource {
                waveform: Waveform::Dc(1e-3),
            },
            PartKind::Diode(i) => catalog::diodes()[i].kind.clone(),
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
                    PartKind::CurrentDc,
                    PartKind::Ground,
                ],
            ),
            (
                "Diodi",
                (0..catalog::diodes().len()).map(PartKind::Diode).collect(),
            ),
        ]
    }
}

/// Sigla commerciale del diodo, se il modello corrisponde a uno del catalogo.
pub fn diode_code(model: &DiodeModel) -> Option<&'static str> {
    catalog::diodes().into_iter().find_map(|p| match p.kind {
        ComponentKind::Diode { model: m } if m == *model => Some(p.code),
        _ => None,
    })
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
        ComponentKind::Ground | ComponentKind::Diode { .. } => vec![],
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
            }
        }
    }
}

/// Imposta il parametro `index` di un componente.
pub fn set_field(kind: &mut ComponentKind, index: usize, value: f64) {
    match kind {
        ComponentKind::Ground | ComponentKind::Diode { .. } => {}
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
        ComponentKind::Diode { model } => diode_code(model).unwrap_or("Diodo").to_string(),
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
        ComponentKind::Diode { .. } => "diodo",
        _ => "generatori",
    }
}
