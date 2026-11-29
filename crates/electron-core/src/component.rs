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
    /// Onda triangolare tra `low` e `high`: parte dal livello basso, sale per metà periodo
    /// e scende per l'altra metà.
    Triangle { low: f64, high: f64, frequency: f64 },
    /// Dente di sega: sale da `low` a `high` in un periodo, poi torna subito a `low`.
    Sawtooth { low: f64, high: f64, frequency: f64 },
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
            Waveform::Triangle {
                low,
                high,
                frequency,
            } => {
                if t <= 0.0 || frequency <= 0.0 {
                    return low;
                }
                let phase = (t * frequency).fract();
                let up = if phase < 0.5 {
                    2.0 * phase
                } else {
                    2.0 - 2.0 * phase
                };
                low + (high - low) * up
            }
            Waveform::Sawtooth {
                low,
                high,
                frequency,
            } => {
                if t <= 0.0 || frequency <= 0.0 {
                    return low;
                }
                low + (high - low) * (t * frequency).fract()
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
            // Gli spigoli: i vertici del triangolo e il ritorno del dente di sega.
            Waveform::Triangle { frequency, .. } | Waveform::Sawtooth { frequency, .. }
                if frequency > 0.0 =>
            {
                let step = match self {
                    Waveform::Triangle { .. } => 0.5,
                    _ => 1.0,
                } / frequency;
                let mut out = Vec::new();
                let mut k = 1.0;
                while k * step <= t_stop {
                    out.push(k * step);
                    k += 1.0;
                }
                out
            }
            _ => Vec::new(),
        }
    }
}

/// Parametri del modello di diodo (equazione di Shockley con resistenza serie trascurata,
/// più la conduzione inversa per effetto Zener).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DiodeModel {
    /// Corrente di saturazione inversa Is (A).
    pub saturation_current: f64,
    /// Coefficiente di emissione n (adimensionale).
    pub emission_coefficient: f64,
    /// Tensione di breakdown (Zener) Vz in modulo (V); 0 significa nessun breakdown.
    #[serde(default)]
    pub breakdown_voltage: f64,
    /// Corrente di prova Izt alla quale la tensione inversa vale Vz (A).
    #[serde(default)]
    pub breakdown_current: f64,
    /// Coefficiente di emissione della zona di breakdown: fissa la resistenza dinamica
    /// `Zz = nz·Vt/Izt`.
    #[serde(default)]
    pub breakdown_emission: f64,
}

impl DiodeModel {
    /// Diodo al silicio di uso generale (tipo 1N4148).
    pub const SILICON: DiodeModel = DiodeModel {
        saturation_current: 2.52e-9,
        emission_coefficient: 1.752,
        breakdown_voltage: 0.0,
        breakdown_current: 0.0,
        breakdown_emission: 0.0,
    };
    /// LED rosso: tensione di soglia intorno a 1,8 V.
    pub const RED_LED: DiodeModel = DiodeModel {
        saturation_current: 1e-18,
        emission_coefficient: 2.0,
        ..DiodeModel::SILICON
    };

    /// Diodo normale con i parametri di Shockley e nessun breakdown.
    pub const fn shockley(saturation_current: f64, emission_coefficient: f64) -> Self {
        DiodeModel {
            saturation_current,
            emission_coefficient,
            ..DiodeModel::SILICON
        }
    }

    /// Vero se il modello ha la zona di breakdown (diodo Zener).
    pub fn is_zener(&self) -> bool {
        self.breakdown_voltage > 0.0 && self.breakdown_current > 0.0
    }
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
    /// Se presente, il componente è una coppia Darlington: due transistor uguali con
    /// l'emettitore del primo sulla base del secondo.
    #[serde(default)]
    pub darlington: Option<Darlington>,
}

/// Le resistenze interne di una coppia Darlington (0 significa assente).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Darlington {
    /// Resistenza in serie alla base (Ω), come negli array di driver tipo ULN2003.
    pub input_resistance: f64,
    /// Resistenza tra base ed emettitore del primo transistor (Ω).
    pub r_be1: f64,
    /// Resistenza tra base ed emettitore del secondo transistor (Ω).
    pub r_be2: f64,
}

/// Regolatore di tensione lineare (anche LDO), modello comportamentale.
///
/// L'uscita vale `Vout` rispetto al terminale di riferimento (GND, o ADJ per i regolabili),
/// finché l'ingresso supera l'uscita di almeno la tensione di dropout; sotto, l'uscita
/// segue l'ingresso meno il dropout. La corrente di riposo esce dal terminale di riferimento.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RegulatorModel {
    /// Tensione d'uscita rispetto al riferimento (V); per i regolabili è la tensione di
    /// riferimento tra OUT e ADJ (1,25 V per l'LM317).
    pub output_voltage: f64,
    /// Minima differenza tra ingresso e uscita per regolare (V).
    pub dropout: f64,
    /// Corrente di riposo, o corrente del piedino ADJ (A).
    pub quiescent_current: f64,
    /// Resistenza d'uscita, cioè la regolazione sul carico (Ω).
    pub output_resistance: f64,
    /// Vero per i regolabili: il terminale di riferimento si chiama ADJ.
    pub adjustable: bool,
}

/// Pin d'uscita digitale (GPIO di un microcontrollore, TX di un convertitore USB-seriale):
/// commuta tra 0 V e la tensione di alimentazione, con una resistenza d'uscita.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LogicModel {
    /// Tensione del livello alto (V).
    pub supply: f64,
    /// Resistenza d'uscita (Ω), ricavata dalle curve VOH/VOL del datasheet.
    pub output_resistance: f64,
    /// Corrente alla quale il datasheet garantisce ancora i livelli logici (A); oltre,
    /// il multimetro avvisa. 0 significa nessun limite.
    #[serde(default)]
    pub max_current: f64,
}

impl LogicModel {
    /// La forma d'onda del pin: sempre alto con `duty` ≥ 1, sempre basso con `duty` ≤ 0,
    /// altrimenti un PWM tra 0 V e l'alimentazione.
    pub fn waveform(&self, frequency: f64, duty: f64) -> Waveform {
        if duty >= 1.0 || (frequency <= 0.0 && duty > 0.0) {
            Waveform::Dc(self.supply)
        } else if duty <= 0.0 {
            Waveform::Dc(0.0)
        } else {
            Waveform::Square {
                low: 0.0,
                high: self.supply,
                frequency,
                duty,
            }
        }
    }
}

/// Driver di gate per MOSFET (tipo TC4420): l'uscita va a 0 V o alla sua alimentazione
/// secondo l'ingresso logico, con una resistenza d'uscita bassa.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DriverModel {
    /// Tensione d'alimentazione, cioè il livello alto d'uscita (V).
    pub supply: f64,
    /// Soglia logica dell'ingresso (V).
    pub threshold: f64,
    /// Resistenza d'uscita (Ω).
    pub output_resistance: f64,
    /// Vero se l'uscita è invertita rispetto all'ingresso.
    pub inverting: bool,
}

/// Famiglia logica di porte e flip-flop (74HC, 74LVC...). L'alimentazione è un parametro
/// e non un terminale, come per gli op-amp: le uscite sono riferite alla massa.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LogicFamily {
    /// Tensione d'alimentazione, cioè il livello alto (V).
    pub supply: f64,
    /// Soglia d'ingresso (V): sopra è 1, sotto è 0. Nei trigger di Schmitt è il centro
    /// tra le due soglie.
    pub threshold: f64,
    /// Isteresi dei trigger di Schmitt (V): le soglie sono `threshold ± hysteresis/2`.
    #[serde(default)]
    pub hysteresis: f64,
    /// Resistenza d'uscita (Ω), dalle curve VOH/VOL del datasheet.
    pub output_resistance: f64,
}

/// La funzione logica di una porta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateFunction {
    Not,
    /// Invertitore con trigger di Schmitt (74HC14).
    SchmittNot,
    And,
    Nand,
    Or,
    Nor,
    Xor,
}

impl GateFunction {
    /// Numero di ingressi.
    pub fn inputs(self) -> usize {
        match self {
            GateFunction::Not | GateFunction::SchmittNot => 1,
            _ => 2,
        }
    }

    /// Uscita (0..1) per ingressi a e b tra 0 e 1. Con valori intermedi dà una
    /// versione "sfumata" della funzione, usata per il punto di lavoro.
    pub fn eval(self, a: f64, b: f64) -> f64 {
        match self {
            GateFunction::Not | GateFunction::SchmittNot => 1.0 - a,
            GateFunction::And => a * b,
            GateFunction::Nand => 1.0 - a * b,
            GateFunction::Or => a + b - a * b,
            GateFunction::Nor => 1.0 - (a + b - a * b),
            GateFunction::Xor => a + b - 2.0 * a * b,
        }
    }

    /// Nome in italiano.
    pub fn name(self) -> &'static str {
        match self {
            GateFunction::Not => "Porta NOT",
            GateFunction::SchmittNot => "NOT con trigger di Schmitt",
            GateFunction::And => "Porta AND",
            GateFunction::Nand => "Porta NAND",
            GateFunction::Or => "Porta OR",
            GateFunction::Nor => "Porta NOR",
            GateFunction::Xor => "Porta XOR",
        }
    }
}

/// Timer 555 (NE555 bipolare, TLC555 CMOS). Il reset è collegato all'alimentazione e il
/// piedino CTRL è lasciato libero, con il partitore interno a 1/3 e 2/3.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TimerModel {
    /// Caduta del livello alto d'uscita rispetto all'alimentazione (V).
    pub high_drop: f64,
    /// Resistenza d'uscita (Ω).
    pub output_resistance: f64,
    /// Resistenza del transistor di scarica quando conduce (Ω).
    pub discharge_resistance: f64,
    /// Corrente assorbita dal circuito interno (A).
    pub quiescent_current: f64,
    /// Resistenza totale del partitore interno (Ω): 15 kΩ nell'NE555.
    pub divider_resistance: f64,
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
    /// Regolatore di tensione: terminali ingresso, riferimento (GND o ADJ), uscita.
    Regulator { model: RegulatorModel },
    /// Uscita digitale: terminali uscita e massa. Con `duty` 1 è sempre alta, con 0 sempre
    /// bassa, altrimenti è un PWM alla frequenza `frequency`.
    LogicOutput {
        model: LogicModel,
        frequency: f64,
        duty: f64,
    },
    /// Driver di gate: terminali ingresso, uscita, massa.
    GateDriver { model: DriverModel },
    /// Porta logica: terminali ingresso A, (ingresso B), uscita. Alimentazione e massa
    /// sono implicite.
    LogicGate {
        model: LogicFamily,
        function: GateFunction,
    },
    /// Flip-flop D sul fronte di salita: terminali D, CLK, Q, Q̄.
    FlipFlop { model: LogicFamily },
    /// Timer 555: terminali VCC, GND, TRIG, THR, DIS, OUT.
    Timer { model: TimerModel },
    /// Interruttore (deviatore a una via): chiuso è una resistenza di contatto di
    /// [`SWITCH_ON_RESISTANCE`], aperto una di [`SWITCH_OFF_RESISTANCE`].
    Switch { closed: bool },
    /// Potenziometro: terminali estremo A, cursore, estremo B. `position` va da 0 (cursore
    /// su A) a 1 (cursore su B).
    Potentiometer { resistance: f64, position: f64 },
    /// Lampadina a incandescenza con i dati di targa (tensione e potenza nominali). Il
    /// filamento è modellato come una resistenza costante `V²/P` (a caldo).
    Lamp { voltage: f64, power: f64 },
    /// Batteria: generatore di tensione con resistenza interna. Terminale 0 = positivo.
    Battery {
        voltage: f64,
        internal_resistance: f64,
    },
    /// Amperometro ideale da banco: una resistenza di [`AMMETER_RESISTANCE`] in serie.
    Ammeter,
    /// Voltmetro: la resistenza d'ingresso di un multimetro digitale,
    /// [`VOLTMETER_RESISTANCE`]. Terminale 0 = puntale rosso.
    Voltmeter,
}

/// Resistenza di un interruttore chiuso (Ω).
pub const SWITCH_ON_RESISTANCE: f64 = 0.01;
/// Resistenza di un interruttore aperto (Ω).
pub const SWITCH_OFF_RESISTANCE: f64 = 1e9;
/// Resistenza interna dell'amperometro (Ω).
pub const AMMETER_RESISTANCE: f64 = 1e-3;
/// Resistenza d'ingresso del voltmetro (Ω), come un multimetro digitale.
pub const VOLTMETER_RESISTANCE: f64 = 10e6;
/// Resistenza minima di un tratto di potenziometro, per non dividere per zero (Ω).
pub const POT_MIN_RESISTANCE: f64 = 1e-3;

impl ComponentKind {
    /// Le due resistenze di un potenziometro: da A al cursore e dal cursore a B.
    pub fn pot_halves(resistance: f64, position: f64) -> (f64, f64) {
        let p = position.clamp(0.0, 1.0);
        (
            (resistance * p).max(POT_MIN_RESISTANCE),
            (resistance * (1.0 - p)).max(POT_MIN_RESISTANCE),
        )
    }

    /// La resistenza equivalente dei componenti a due terminali che si comportano come
    /// resistori (interruttore, lampadina, strumenti di misura).
    pub fn equivalent_resistance(&self) -> Option<f64> {
        match *self {
            ComponentKind::Resistor { resistance } => Some(resistance),
            ComponentKind::Switch { closed } => Some(if closed {
                SWITCH_ON_RESISTANCE
            } else {
                SWITCH_OFF_RESISTANCE
            }),
            ComponentKind::Lamp { voltage, power } => Some(voltage * voltage / power),
            ComponentKind::Ammeter => Some(AMMETER_RESISTANCE),
            ComponentKind::Voltmeter => Some(VOLTMETER_RESISTANCE),
            _ => None,
        }
    }
}

impl ComponentKind {
    /// Numero di terminali del componente.
    pub fn pin_count(&self) -> usize {
        match self {
            ComponentKind::Ground => 1,
            ComponentKind::Bjt { .. }
            | ComponentKind::Mosfet { .. }
            | ComponentKind::OpAmp { .. }
            | ComponentKind::Regulator { .. }
            | ComponentKind::GateDriver { .. }
            | ComponentKind::Potentiometer { .. } => 3,
            ComponentKind::LogicGate { function, .. } => function.inputs() + 1,
            ComponentKind::FlipFlop { .. } => 4,
            ComponentKind::Timer { .. } => 6,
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
            ComponentKind::OpAmp { .. }
            | ComponentKind::Regulator { .. }
            | ComponentKind::GateDriver { .. }
            | ComponentKind::LogicGate { .. }
            | ComponentKind::FlipFlop { .. }
            | ComponentKind::Timer { .. } => "U",
            ComponentKind::LogicOutput { .. } => "IO",
            ComponentKind::Switch { .. } => "S",
            ComponentKind::Potentiometer { .. } => "RV",
            ComponentKind::Lamp { .. } => "LA",
            ComponentKind::Battery { .. } => "BT",
            ComponentKind::Ammeter => "A",
            ComponentKind::Voltmeter => "VM",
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
            ComponentKind::Diode { model } if model.is_zener() => "Diodo Zener",
            ComponentKind::Diode { .. } => "Diodo",
            ComponentKind::Bjt { model } => match (model.polarity, model.darlington.is_some()) {
                (BjtPolarity::Npn, false) => "Transistor NPN",
                (BjtPolarity::Pnp, false) => "Transistor PNP",
                (BjtPolarity::Npn, true) => "Darlington NPN",
                (BjtPolarity::Pnp, true) => "Darlington PNP",
            },
            ComponentKind::Mosfet { model } => match model.channel {
                MosChannel::N => "MOSFET a canale N",
                MosChannel::P => "MOSFET a canale P",
            },
            ComponentKind::OpAmp { .. } => "Amplificatore operazionale",
            ComponentKind::Regulator { .. } => "Regolatore di tensione",
            ComponentKind::LogicOutput { .. } => "Uscita digitale",
            ComponentKind::GateDriver { .. } => "Driver di gate",
            ComponentKind::LogicGate { function, .. } => function.name(),
            ComponentKind::FlipFlop { .. } => "Flip-flop D",
            ComponentKind::Timer { .. } => "Timer 555",
            ComponentKind::Switch { .. } => "Interruttore",
            ComponentKind::Potentiometer { .. } => "Potenziometro",
            ComponentKind::Lamp { .. } => "Lampadina",
            ComponentKind::Battery { .. } => "Batteria",
            ComponentKind::Ammeter => "Amperometro",
            ComponentKind::Voltmeter => "Voltmetro",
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
            ComponentKind::Regulator { model } if model.adjustable => &["IN", "ADJ", "OUT"],
            ComponentKind::Regulator { .. } => &["IN", "GND", "OUT"],
            ComponentKind::LogicOutput { .. } => &["uscita", "massa"],
            ComponentKind::GateDriver { .. } => &["ingresso", "uscita", "massa"],
            ComponentKind::LogicGate { function, .. } if function.inputs() == 1 => {
                &["ingresso", "uscita"]
            }
            ComponentKind::LogicGate { .. } => &["ingresso A", "ingresso B", "uscita"],
            ComponentKind::FlipFlop { .. } => &["D", "CLK", "Q", "Q̄"],
            ComponentKind::Timer { .. } => &["VCC", "GND", "TRIG", "THR", "DIS", "OUT"],
            ComponentKind::Potentiometer { .. } => &["estremo A", "cursore", "estremo B"],
            ComponentKind::Battery { .. } => &["+", "−"],
            ComponentKind::Ammeter | ComponentKind::Voltmeter => &["+", "−"],
            _ => &["1", "2"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Waveform;

    #[test]
    fn triangolo_e_dente_di_sega() {
        let tri = Waveform::Triangle {
            low: -1.0,
            high: 1.0,
            frequency: 1.0,
        };
        assert_eq!(tri.value_at(0.0), -1.0);
        assert!((tri.value_at(0.25) - 0.0).abs() < 1e-12);
        assert!((tri.value_at(0.5) - 1.0).abs() < 1e-12);
        assert!((tri.value_at(0.75) - 0.0).abs() < 1e-12);
        assert_eq!(tri.breakpoints(1.0), vec![0.5, 1.0]);
        let saw = Waveform::Sawtooth {
            low: 0.0,
            high: 10.0,
            frequency: 100.0,
        };
        assert!((saw.value_at(0.005) - 5.0).abs() < 1e-9);
        assert!(saw.value_at(0.01 + 1e-9) < 0.01);
        assert_eq!(saw.breakpoints(0.025).len(), 2);
    }
}
