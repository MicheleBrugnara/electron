//! Catalogo di componenti reali che si trovano in commercio.
//!
//! Contiene le serie di valori standard per resistori e condensatori, i diodi, i transistor
//! e gli amplificatori operazionali più comuni. I parametri sono approssimati dai modelli
//! SPICE pubblicati dai produttori e dai valori tipici dei datasheet: bastano per progettare
//! e capire, non per una verifica di precisione.

use crate::component::{
    BjtModel, BjtPolarity, ComponentKind, Darlington, DiodeModel, DriverModel, GateFunction,
    LogicFamily, LogicModel, MosChannel, MosfetModel, OpAmpModel, RegulatorModel, TimerModel,
};

/// Serie E12 (tolleranza 10%): mantisse per una decade.
pub const E12: [f64; 12] = [1.0, 1.2, 1.5, 1.8, 2.2, 2.7, 3.3, 3.9, 4.7, 5.6, 6.8, 8.2];

/// Serie E24 (tolleranza 5%): mantisse per una decade.
pub const E24: [f64; 24] = [
    1.0, 1.1, 1.2, 1.3, 1.5, 1.6, 1.8, 2.0, 2.2, 2.4, 2.7, 3.0, 3.3, 3.6, 3.9, 4.3, 4.7, 5.1, 5.6,
    6.2, 6.8, 7.5, 8.2, 9.1,
];

/// Il valore della serie più vicino a `value` (in senso logaritmico).
pub fn nearest_standard(value: f64, series: &[f64]) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return value;
    }
    let decade = 10f64.powf(value.log10().floor());
    let mantissa = value / decade;
    let candidates = series
        .iter()
        .map(|&m| m * decade)
        .chain(std::iter::once(10.0 * decade));
    candidates
        .min_by(|a, b| {
            let da = (a.ln() - value.ln()).abs();
            let db = (b.ln() - value.ln()).abs();
            da.total_cmp(&db)
        })
        .unwrap_or(mantissa * decade)
}

/// Un componente del catalogo, con la sua sigla commerciale.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Sigla commerciale, ad esempio "1N4148".
    pub code: &'static str,
    /// Descrizione breve in italiano.
    pub description: &'static str,
    pub kind: ComponentKind,
}

/// I diodi disponibili nel catalogo.
pub fn diodes() -> Vec<Part> {
    vec![
        Part {
            code: "1N4148",
            description: "Diodo di segnale veloce al silicio, 100 V, 200 mA",
            kind: ComponentKind::Diode {
                model: DiodeModel::SILICON,
            },
        },
        Part {
            code: "1N4007",
            description: "Diodo raddrizzatore, 1000 V, 1 A",
            kind: ComponentKind::Diode {
                model: DiodeModel::shockley(7.03e-9, 1.81),
            },
        },
        Part {
            code: "1N5819",
            description: "Diodo Schottky, 40 V, 1 A, bassa caduta di tensione",
            kind: ComponentKind::Diode {
                model: DiodeModel::shockley(3.17e-5, 1.37),
            },
        },
        diode(
            "1N5408",
            "Diodo raddrizzatore di potenza, 1000 V, 3 A",
            DiodeModel::shockley(1.4e-8, 1.8),
        ),
        diode(
            "SS34",
            "Diodo Schottky SMD, 40 V, 3 A, circa 0,5 V a 3 A",
            DiodeModel::shockley(1e-5, 1.5),
        ),
        zener(
            "BZX55C3V3",
            "Zener 3,3 V, 0,5 W (Izt = 5 mA, Zz = 85 Ω)",
            3.3,
            5e-3,
            85.0,
        ),
        zener(
            "1N4733A",
            "Zener 5,1 V, 1 W (Izt = 49 mA, Zz = 7 Ω)",
            5.1,
            49e-3,
            7.0,
        ),
        zener(
            "1N4742A",
            "Zener 12 V, 1 W (Izt = 21 mA, Zz = 9 Ω)",
            12.0,
            21e-3,
            9.0,
        ),
        Part {
            code: "LED rosso 5 mm",
            description: "LED rosso standard, circa 1,9 V a 10 mA",
            kind: ComponentKind::Diode {
                model: DiodeModel::RED_LED,
            },
        },
    ]
}

fn diode(code: &'static str, description: &'static str, model: DiodeModel) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::Diode { model },
    }
}

/// Diodo Zener: tensione Vz alla corrente di prova Izt, con resistenza dinamica Zz.
fn zener(code: &'static str, description: &'static str, vz: f64, izt: f64, zz: f64) -> Part {
    diode(
        code,
        description,
        DiodeModel {
            saturation_current: 1e-14,
            emission_coefficient: 1.0,
            breakdown_voltage: vz,
            breakdown_current: izt,
            // Zz = nz·Vt/Izt, con Vt = 25,865 mV.
            breakdown_emission: zz * izt / 0.025_865,
        },
    )
}

fn bjt(
    code: &'static str,
    description: &'static str,
    polarity: BjtPolarity,
    is: f64,
    bf: f64,
    br: f64,
    vaf: f64,
) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::Bjt {
            model: BjtModel {
                polarity,
                saturation_current: is,
                beta_forward: bf,
                beta_reverse: br,
                early_voltage: vaf,
                darlington: None,
            },
        },
    }
}

/// I transistor bipolari disponibili nel catalogo.
pub fn bjts() -> Vec<Part> {
    use BjtPolarity::*;
    vec![
        bjt(
            "BC547B",
            "NPN di segnale, 45 V, 100 mA, β ≈ 290",
            Npn,
            1.8e-14,
            290.0,
            7.5,
            63.0,
        ),
        bjt(
            "BC557B",
            "PNP di segnale, complementare del BC547, β ≈ 250",
            Pnp,
            1.0e-14,
            250.0,
            3.0,
            40.0,
        ),
        bjt(
            "2N2222A",
            "NPN di commutazione, 40 V, 600 mA, β ≈ 250",
            Npn,
            1.43e-14,
            256.0,
            6.1,
            74.0,
        ),
        bjt(
            "2N3904",
            "NPN di segnale, 40 V, 200 mA, β ≈ 400",
            Npn,
            6.7e-15,
            416.0,
            0.74,
            74.0,
        ),
        bjt(
            "2N3906",
            "PNP di segnale, complementare del 2N3904, β ≈ 180",
            Pnp,
            1.4e-15,
            181.0,
            5.0,
            18.7,
        ),
        bjt(
            "BD139",
            "NPN di media potenza, 80 V, 1,5 A, β ≈ 100",
            Npn,
            1e-13,
            100.0,
            3.0,
            100.0,
        ),
        bjt(
            "BD140",
            "PNP di media potenza, complementare del BD139, β ≈ 100",
            Pnp,
            1e-13,
            100.0,
            3.0,
            100.0,
        ),
        bjt(
            "TIP31C",
            "NPN di potenza, 100 V, 3 A, β ≈ 50",
            Npn,
            1e-12,
            50.0,
            3.0,
            100.0,
        ),
        darlington(
            "TIP120",
            "Darlington NPN di potenza, 60 V, 5 A, β > 1000",
            1e-12,
            40.0,
            Darlington {
                input_resistance: 0.0,
                r_be1: 8e3,
                r_be2: 120.0,
            },
        ),
        darlington(
            "ULN2003 (1 canale)",
            "Un canale del driver ULN2003: Darlington con 2,7 kΩ in ingresso, 50 V, 500 mA. \
             Il diodo di ricircolo verso COM va aggiunto a parte.",
            1e-14,
            30.0,
            Darlington {
                input_resistance: 2.7e3,
                r_be1: 7.2e3,
                r_be2: 3e3,
            },
        ),
    ]
}

/// Coppia Darlington NPN con due transistor uguali.
fn darlington(
    code: &'static str,
    description: &'static str,
    is: f64,
    bf: f64,
    resistors: Darlington,
) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::Bjt {
            model: BjtModel {
                polarity: BjtPolarity::Npn,
                saturation_current: is,
                beta_forward: bf,
                beta_reverse: 1.0,
                early_voltage: 100.0,
                darlington: Some(resistors),
            },
        },
    }
}

fn mosfet(
    code: &'static str,
    description: &'static str,
    channel: MosChannel,
    vto: f64,
    beta: f64,
) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::Mosfet {
            model: MosfetModel {
                channel,
                threshold: vto,
                transconductance: beta,
                lambda: 0.01,
            },
        },
    }
}

/// I MOSFET disponibili nel catalogo.
pub fn mosfets() -> Vec<Part> {
    vec![
        mosfet(
            "2N7000",
            "Canale N di segnale, 60 V, 200 mA, soglia ≈ 2,1 V",
            MosChannel::N,
            2.1,
            0.07,
        ),
        mosfet(
            "IRLZ44N",
            "Canale N di potenza a livello logico, 55 V, 47 A, si pilota a 5 V",
            MosChannel::N,
            1.8,
            14.0,
        ),
        mosfet(
            "IRF9540N",
            "Canale P di potenza, −100 V, −23 A, soglia ≈ −3 V",
            MosChannel::P,
            3.0,
            1.2,
        ),
        mosfet(
            "IRF540N",
            "Canale N di potenza, 100 V, 33 A, 44 mΩ a 10 V, soglia ≈ 3 V",
            MosChannel::N,
            3.0,
            3.2,
        ),
        mosfet(
            "IRF3205",
            "Canale N di potenza, 55 V, 110 A, 8 mΩ a 10 V, soglia ≈ 3 V",
            MosChannel::N,
            3.0,
            18.0,
        ),
        mosfet(
            "AO3400",
            "Canale N SMD (SOT-23) a livello logico, 30 V, 5,7 A, si pilota a 3,3 V",
            MosChannel::N,
            1.05,
            9.0,
        ),
        mosfet(
            "Si2301",
            "Canale P SMD (SOT-23), −20 V, −2,3 A, per interruttori lato alto",
            MosChannel::P,
            0.7,
            2.0,
        ),
    ]
}

fn opamp(
    code: &'static str,
    description: &'static str,
    a0: f64,
    gbw: f64,
    rout: f64,
    swing: f64,
) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::OpAmp {
            model: OpAmpModel {
                open_loop_gain: a0,
                gain_bandwidth: gbw,
                output_resistance: rout,
                v_out_max: swing,
                v_out_min: -swing,
            },
        },
    }
}

/// Gli amplificatori operazionali disponibili nel catalogo. L'escursione d'uscita è quella
/// tipica con alimentazione ±15 V; si può modificare per altre alimentazioni.
pub fn opamps() -> Vec<Part> {
    vec![
        opamp(
            "Ideale",
            "Op-amp ideale: guadagno 10⁶, banda infinita, uscita ±15 V",
            1e6,
            0.0,
            0.0,
            15.0,
        ),
        opamp(
            "LM358",
            "Doppio op-amp di uso generale, anche a singola alimentazione, 1 MHz",
            1e5,
            1e6,
            50.0,
            13.5,
        ),
        opamp(
            "TL072",
            "Doppio op-amp a ingresso JFET, basso rumore, 3 MHz",
            2e5,
            3e6,
            50.0,
            13.5,
        ),
        opamp(
            "NE5532",
            "Doppio op-amp audio a basso rumore, 10 MHz",
            1e5,
            10e6,
            30.0,
            13.0,
        ),
    ]
}

fn regulator(
    code: &'static str,
    description: &'static str,
    vout: f64,
    dropout: f64,
    iq: f64,
    rout: f64,
    adjustable: bool,
) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::Regulator {
            model: RegulatorModel {
                output_voltage: vout,
                dropout,
                quiescent_current: iq,
                output_resistance: rout,
                adjustable,
            },
        },
    }
}

/// I regolatori di tensione lineari e LDO disponibili nel catalogo.
pub fn regulators() -> Vec<Part> {
    vec![
        regulator(
            "AMS1117-3.3",
            "LDO 3,3 V, 1 A, dropout ≈ 1,1 V: il classico delle schede con MCU",
            3.3,
            1.1,
            5e-3,
            0.015,
            false,
        ),
        regulator(
            "MCP1700-3.3",
            "LDO 3,3 V, 250 mA, dropout 178 mV, corrente di riposo 1,6 µA (per batterie)",
            3.3,
            0.178,
            1.6e-6,
            0.05,
            false,
        ),
        regulator(
            "LM7805",
            "Regolatore lineare 5 V, 1,5 A, dropout ≈ 2 V",
            5.0,
            2.0,
            5e-3,
            0.01,
            false,
        ),
        regulator(
            "LM317",
            "Regolatore regolabile 1,25–37 V, 1,5 A: Vout = 1,25 V·(1 + R2/R1)",
            1.25,
            1.7,
            50e-6,
            0.01,
            true,
        ),
    ]
}

fn gpio(
    code: &'static str,
    description: &'static str,
    supply: f64,
    rout: f64,
    max_current: f64,
) -> Part {
    Part {
        code,
        description,
        kind: ComponentKind::LogicOutput {
            model: LogicModel {
                supply,
                output_resistance: rout,
                max_current,
            },
            frequency: 1e3,
            duty: 1.0,
        },
    }
}

/// Pin d'uscita di microcontrollori e convertitori USB-seriale.
pub fn logic_outputs() -> Vec<Part> {
    vec![
        gpio(
            "ATmega328P",
            "GPIO dell'ATmega328P (Arduino Uno) a 5 V: VOH ≈ 4,2 V a 20 mA",
            5.0,
            40.0,
            20e-3,
        ),
        gpio(
            "ESP32",
            "GPIO dell'ESP32 a 3,3 V, forza di pilotaggio predefinita (20 mA)",
            3.3,
            25.0,
            20e-3,
        ),
        gpio(
            "RP2040",
            "GPIO dell'RP2040 (Raspberry Pi Pico) a 3,3 V, pilotaggio predefinito 4 mA",
            3.3,
            170.0,
            4e-3,
        ),
        gpio(
            "STM32F103",
            "GPIO dell'STM32F103 (Blue Pill) a 3,3 V: VOH ≥ VDD − 0,4 V a 8 mA",
            3.3,
            50.0,
            8e-3,
        ),
        gpio(
            "FT232RL (TXD)",
            "Pin TXD del convertitore USB-seriale FT232RL con VCCIO a 3,3 V",
            3.3,
            500.0,
            2e-3,
        ),
    ]
}

/// I driver di gate per MOSFET disponibili nel catalogo.
pub fn gate_drivers() -> Vec<Part> {
    let driver = |code, description, inverting| Part {
        code,
        description,
        kind: ComponentKind::GateDriver {
            model: DriverModel {
                supply: 12.0,
                threshold: 1.6,
                output_resistance: 2.5,
                inverting,
            },
        },
    };
    vec![
        driver(
            "TC4420",
            "Driver di gate da 6 A, non invertente, ingresso compatibile 3,3/5 V, alimentato a 12 V",
            false,
        ),
        driver(
            "TC4429",
            "Come il TC4420, ma con l'uscita invertita",
            true,
        ),
    ]
}

/// Famiglia 74HC a 5 V: soglia a metà alimentazione, circa 50 Ω d'uscita (4 mA con
/// 0,2 V di caduta).
pub const HC_5V: LogicFamily = LogicFamily {
    supply: 5.0,
    threshold: 2.5,
    hysteresis: 0.0,
    output_resistance: 50.0,
};

/// Famiglia 74LVC a 3,3 V: uscite robuste (24 mA), circa 15 Ω.
pub const LVC_3V3: LogicFamily = LogicFamily {
    supply: 3.3,
    threshold: 1.65,
    hysteresis: 0.0,
    output_resistance: 15.0,
};

/// Le porte logiche disponibili nel catalogo.
pub fn logic_gates() -> Vec<Part> {
    let gate = |code, description, model: LogicFamily, function| Part {
        code,
        description,
        kind: ComponentKind::LogicGate { model, function },
    };
    let schmitt = |base: LogicFamily, center, hysteresis| LogicFamily {
        threshold: center,
        hysteresis,
        ..base
    };
    use GateFunction::*;
    vec![
        gate(
            "74HC00",
            "Quattro porte NAND a 2 ingressi, CMOS a 5 V",
            HC_5V,
            Nand,
        ),
        gate(
            "74HC02",
            "Quattro porte NOR a 2 ingressi, CMOS a 5 V",
            HC_5V,
            Nor,
        ),
        gate("74HC04", "Sei invertitori, CMOS a 5 V", HC_5V, Not),
        gate(
            "74HC08",
            "Quattro porte AND a 2 ingressi, CMOS a 5 V",
            HC_5V,
            And,
        ),
        gate(
            "74HC32",
            "Quattro porte OR a 2 ingressi, CMOS a 5 V",
            HC_5V,
            Or,
        ),
        gate(
            "74HC86",
            "Quattro porte XOR a 2 ingressi, CMOS a 5 V",
            HC_5V,
            Xor,
        ),
        gate(
            "74HC14",
            "Sei invertitori con trigger di Schmitt, CMOS a 5 V (soglie tipiche 2,6 V e 1,6 V)",
            schmitt(HC_5V, 2.1, 1.0),
            SchmittNot,
        ),
        gate(
            "74LVC1G00",
            "Porta NAND singola a 3,3 V, 24 mA d'uscita",
            LVC_3V3,
            Nand,
        ),
        gate(
            "74LVC1G04",
            "Invertitore singolo a 3,3 V, 24 mA d'uscita",
            LVC_3V3,
            Not,
        ),
        gate(
            "74LVC1G08",
            "Porta AND singola a 3,3 V, 24 mA d'uscita",
            LVC_3V3,
            And,
        ),
        gate(
            "74LVC1G32",
            "Porta OR singola a 3,3 V, 24 mA d'uscita",
            LVC_3V3,
            Or,
        ),
        gate(
            "74LVC1G14",
            "Invertitore singolo con trigger di Schmitt a 3,3 V (soglie tipiche 1,8 V e 1,1 V)",
            schmitt(LVC_3V3, 1.45, 0.7),
            SchmittNot,
        ),
    ]
}

/// I flip-flop disponibili nel catalogo.
pub fn flip_flops() -> Vec<Part> {
    vec![
        Part {
            code: "74HC74",
            description: "Doppio flip-flop D sul fronte di salita, CMOS a 5 V",
            kind: ComponentKind::FlipFlop { model: HC_5V },
        },
        Part {
            code: "74LVC1G79",
            description: "Flip-flop D singolo sul fronte di salita a 3,3 V",
            kind: ComponentKind::FlipFlop { model: LVC_3V3 },
        },
    ]
}

/// I timer 555 disponibili nel catalogo.
pub fn timers() -> Vec<Part> {
    vec![
        Part {
            code: "NE555",
            description: "Il timer bipolare classico, da 4,5 a 16 V: uscita fino a 200 mA, \
                          livello alto circa 1,7 V sotto l'alimentazione, 3 mA di consumo",
            kind: ComponentKind::Timer {
                model: TimerModel {
                    high_drop: 1.7,
                    output_resistance: 10.0,
                    discharge_resistance: 15.0,
                    quiescent_current: 3e-3,
                    divider_resistance: 15e3,
                },
            },
        },
        Part {
            code: "TLC555",
            description: "Versione CMOS del 555, da 2 a 15 V: uscita quasi rail-to-rail e \
                          appena 170 µA di consumo, adatta alle batterie",
            kind: ComponentKind::Timer {
                model: TimerModel {
                    high_drop: 0.0,
                    output_resistance: 60.0,
                    discharge_resistance: 30.0,
                    quiescent_current: 170e-6,
                    divider_resistance: 300e3,
                },
            },
        },
    ]
}

/// Tutti i componenti del catalogo.
pub fn all() -> Vec<Part> {
    diodes()
        .into_iter()
        .chain(bjts())
        .chain(mosfets())
        .chain(opamps())
        .chain(regulators())
        .chain(logic_outputs())
        .chain(gate_drivers())
        .chain(logic_gates())
        .chain(flip_flops())
        .chain(timers())
        .collect()
}

/// Cerca nel catalogo la sigla di un componente, confrontandone i parametri.
pub fn code_of(kind: &ComponentKind) -> Option<&'static str> {
    let list = match kind {
        ComponentKind::Diode { .. } => diodes(),
        ComponentKind::Bjt { .. } => bjts(),
        ComponentKind::Mosfet { .. } => mosfets(),
        ComponentKind::OpAmp { .. } => opamps(),
        ComponentKind::Regulator { .. } => regulators(),
        ComponentKind::GateDriver { .. } => gate_drivers(),
        ComponentKind::LogicGate { .. } => logic_gates(),
        ComponentKind::FlipFlop { .. } => flip_flops(),
        ComponentKind::Timer { .. } => timers(),
        // Per le uscite digitali conta il modello, non la frequenza o il duty cycle.
        ComponentKind::LogicOutput { model, .. } => return logic_outputs()
            .into_iter()
            .find(|p| matches!(&p.kind, ComponentKind::LogicOutput { model: m, .. } if m == model))
            .map(|p| p.code),
        _ => return None,
    };
    list.into_iter().find(|p| p.kind == *kind).map(|p| p.code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sigle_ritrovate() {
        for p in bjts()
            .into_iter()
            .chain(mosfets())
            .chain(opamps())
            .chain(diodes())
            .chain(regulators())
            .chain(logic_outputs())
            .chain(gate_drivers())
            .chain(logic_gates())
            .chain(flip_flops())
            .chain(timers())
        {
            assert_eq!(code_of(&p.kind), Some(p.code));
        }
    }

    #[test]
    fn valori_standard() {
        assert!((nearest_standard(4600.0, &E12) - 4700.0).abs() < 1e-9);
        assert!((nearest_standard(9.6, &E12) - 10.0).abs() < 1e-9);
        assert!((nearest_standard(5.0e-9, &E24) - 5.1e-9).abs() < 1e-18);
    }
}
