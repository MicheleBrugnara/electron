//! Tipi di componente e forme d'onda delle sorgenti.

use serde::{Deserialize, Serialize};

/// Forma d'onda di un generatore di tensione o di corrente.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Waveform {
    /// Valore costante.
    Dc(f64),
    /// `offset + ampiezza · sin(2π f t + fase)`, con la fase in gradi.
    Sine {
        offset: f64,
        amplitude: f64,
        frequency: f64,
        phase_deg: f64,
    },
    /// Onda quadra tra `low` e `high`; `duty` è la frazione del periodo a livello alto (0..1).
    /// Come l'impulso di SPICE, parte dal livello basso: a t = 0 (e quindi nel punto di
    /// lavoro DC) vale `low`, e subito dopo sale a `high`.
    Square {
        low: f64,
        high: f64,
        frequency: f64,
        duty: f64,
    },
}

impl Waveform {
    /// Valore della forma d'onda all'istante `t` (secondi).
    pub fn value_at(&self, t: f64) -> f64 {
        match *self {
            Waveform::Dc(v) => v,
            Waveform::Sine {
                offset,
                amplitude,
                frequency,
                phase_deg,
            } => {
                offset
                    + amplitude
                        * (2.0 * std::f64::consts::PI * frequency * t + phase_deg.to_radians())
                            .sin()
            }
            Waveform::Square {
                low,
                high,
                frequency,
                duty,
            } => {
                if t <= 0.0 {
                    return low;
                }
                if frequency <= 0.0 {
                    return high;
                }
                let phase = (t * frequency).fract();
                if phase < duty.clamp(0.0, 1.0) {
                    high
                } else {
                    low
                }
            }
        }
    }

    /// Valore usato per il punto di lavoro DC (la forma d'onda a t = 0).
    pub fn dc_value(&self) -> f64 {
        self.value_at(0.0)
    }

    /// Istanti in cui la forma d'onda cambia bruscamente, entro `t_stop`.
    /// Il simulatore li usa per non "scavalcare" i fronti dell'onda quadra.
    pub fn breakpoints(&self, t_stop: f64) -> Vec<f64> {
        match *self {
            Waveform::Square {
                frequency, duty, ..
            } if frequency > 0.0 => {
                let period = 1.0 / frequency;
                let mut out = Vec::new();
                let mut k = 0.0;
                while k * period <= t_stop {
                    out.push(k * period);
                    out.push((k + duty.clamp(0.0, 1.0)) * period);
                    k += 1.0;
                }
                out.retain(|&t| t > 0.0 && t <= t_stop);
                out
            }
            _ => Vec::new(),
        }
    }
}

/// Parametri del modello di diodo (equazione di Shockley con resistenza serie trascurata).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DiodeModel {
    /// Corrente di saturazione inversa Is (A).
    pub saturation_current: f64,
    /// Coefficiente di emissione n (adimensionale).
    pub emission_coefficient: f64,
}

impl DiodeModel {
    /// Diodo al silicio di uso generale (tipo 1N4148).
    pub const SILICON: DiodeModel = DiodeModel {
        saturation_current: 2.52e-9,
        emission_coefficient: 1.752,
    };
    /// LED rosso: tensione di soglia intorno a 1,8 V.
    pub const RED_LED: DiodeModel = DiodeModel {
        saturation_current: 1e-18,
        emission_coefficient: 2.0,
    };
}

impl Default for DiodeModel {
    fn default() -> Self {
        DiodeModel::SILICON
    }
}

/// Tipo di componente con i suoi parametri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ComponentKind {
    /// Massa: il suo unico terminale è il nodo di riferimento (0 V).
    Ground,
    /// Resistore, in ohm.
    Resistor { resistance: f64 },
    /// Condensatore, in farad.
    Capacitor { capacitance: f64 },
    /// Induttore, in henry.
    Inductor { inductance: f64 },
    /// Generatore di tensione: terminale 0 = positivo, terminale 1 = negativo.
    VoltageSource { waveform: Waveform },
    /// Generatore di corrente: la corrente esce dal terminale 0 verso il circuito
    /// e rientra dal terminale 1.
    CurrentSource { waveform: Waveform },
    /// Diodo: terminale 0 = anodo, terminale 1 = catodo.
    Diode { model: DiodeModel },
}

impl ComponentKind {
    /// Numero di terminali del componente.
    pub fn pin_count(&self) -> usize {
        match self {
            ComponentKind::Ground => 1,
            _ => 2,
        }
    }

    /// Prefisso usato per il nome automatico (R1, C2, V1, ...).
    pub fn name_prefix(&self) -> &'static str {
        match self {
            ComponentKind::Ground => "GND",
            ComponentKind::Resistor { .. } => "R",
            ComponentKind::Capacitor { .. } => "C",
            ComponentKind::Inductor { .. } => "L",
            ComponentKind::VoltageSource { .. } => "V",
            ComponentKind::CurrentSource { .. } => "I",
            ComponentKind::Diode { .. } => "D",
        }
    }

    /// Nome del tipo di componente, in italiano.
    pub fn display_name(&self) -> &'static str {
        match self {
            ComponentKind::Ground => "Massa",
            ComponentKind::Resistor { .. } => "Resistore",
            ComponentKind::Capacitor { .. } => "Condensatore",
            ComponentKind::Inductor { .. } => "Induttore",
            ComponentKind::VoltageSource { .. } => "Generatore di tensione",
            ComponentKind::CurrentSource { .. } => "Generatore di corrente",
            ComponentKind::Diode { .. } => "Diodo",
        }
    }
}
