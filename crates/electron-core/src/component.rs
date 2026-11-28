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

/// Polarità di un transistor bipolare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BjtPolarity {
    Npn,
    Pnp,
}

/// Parametri del transistor bipolare (modello di Ebers-Moll con effetto Early, come il
/// modello di Gummel-Poon di SPICE senza gli effetti di alta iniezione).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BjtModel {
    pub polarity: BjtPolarity,
    /// Corrente di saturazione IS (A).
    pub saturation_current: f64,
    /// Guadagno di corrente diretto BF (β).
    pub beta_forward: f64,
    /// Guadagno di corrente inverso BR.
    pub beta_reverse: f64,
    /// Tensione di Early VAF (V); 0 significa nessun effetto Early.
    pub early_voltage: f64,
}

/// Tipo di canale di un MOSFET.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MosChannel {
    N,
    P,
}

/// Parametri del MOSFET ad arricchimento (modello di Shichman-Hodges, il "livello 1" di
/// SPICE). Il substrato è collegato al source, come nei MOSFET discreti.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MosfetModel {
    pub channel: MosChannel,
    /// Tensione di soglia in modulo |VTO| (V).
    pub threshold: f64,
    /// Transconduttanza β = KP·W/L (A/V²).
    pub transconductance: f64,
    /// Modulazione della lunghezza di canale λ (1/V).
    pub lambda: f64,
}

/// Parametri dell'amplificatore operazionale (macromodello semplificato).
///
/// Uscita = guadagno ad anello aperto con un polo dominante, limitata in modo graduale tra
/// le tensioni di saturazione, con una resistenza d'uscita in serie. Le alimentazioni sono
/// parametri del componente, non terminali.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OpAmpModel {
    /// Guadagno ad anello aperto in continua A0 (V/V).
    pub open_loop_gain: f64,
    /// Prodotto guadagno-banda (Hz); 0 significa banda infinita.
    pub gain_bandwidth: f64,
    /// Resistenza d'uscita (Ω).
    pub output_resistance: f64,
    /// Massima tensione d'uscita (V).
    pub v_out_max: f64,
    /// Minima tensione d'uscita (V).
    pub v_out_min: f64,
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
    /// Transistor bipolare: terminali collettore, base, emettitore.
    Bjt { model: BjtModel },
    /// MOSFET: terminali drain, gate, source.
    Mosfet { model: MosfetModel },
    /// Amplificatore operazionale: terminali ingresso non invertente (+), ingresso
    /// invertente (−), uscita.
    OpAmp { model: OpAmpModel },
}

impl ComponentKind {
    /// Numero di terminali del componente.
    pub fn pin_count(&self) -> usize {
        match self {
            ComponentKind::Ground => 1,
            ComponentKind::Bjt { .. }
            | ComponentKind::Mosfet { .. }
            | ComponentKind::OpAmp { .. } => 3,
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
            ComponentKind::Bjt { .. } | ComponentKind::Mosfet { .. } => "Q",
            ComponentKind::OpAmp { .. } => "U",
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
            ComponentKind::Bjt { model } => match model.polarity {
                BjtPolarity::Npn => "Transistor NPN",
                BjtPolarity::Pnp => "Transistor PNP",
            },
            ComponentKind::Mosfet { model } => match model.channel {
                MosChannel::N => "MOSFET a canale N",
                MosChannel::P => "MOSFET a canale P",
            },
            ComponentKind::OpAmp { .. } => "Amplificatore operazionale",
        }
    }

    /// Nomi dei terminali, nell'ordine dei nodi.
    pub fn pin_names(&self) -> &'static [&'static str] {
        match self {
            ComponentKind::Ground => &["massa"],
            ComponentKind::Diode { .. } => &["anodo", "catodo"],
            ComponentKind::VoltageSource { .. } | ComponentKind::CurrentSource { .. } => {
                &["+", "−"]
            }
            ComponentKind::Bjt { .. } => &["collettore", "base", "emettitore"],
            ComponentKind::Mosfet { .. } => &["drain", "gate", "source"],
            ComponentKind::OpAmp { .. } => &["ingresso +", "ingresso −", "uscita"],
            _ => &["1", "2"],
        }
    }
}
