//! Catalogo di componenti reali che si trovano in commercio.
//!
//! Contiene le serie di valori standard per resistori e condensatori, i diodi, i transistor
//! e gli amplificatori operazionali più comuni. I parametri sono approssimati dai modelli
//! SPICE pubblicati dai produttori e dai valori tipici dei datasheet: bastano per progettare
//! e capire, non per una verifica di precisione.

use crate::component::{
    BjtModel, BjtPolarity, ComponentKind, DiodeModel, MosChannel, MosfetModel, OpAmpModel,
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
                model: DiodeModel {
                    saturation_current: 7.03e-9,
                    emission_coefficient: 1.81,
                },
            },
        },
        Part {
            code: "1N5819",
            description: "Diodo Schottky, 40 V, 1 A, bassa caduta di tensione",
            kind: ComponentKind::Diode {
                model: DiodeModel {
                    saturation_current: 3.17e-5,
                    emission_coefficient: 1.37,
                },
            },
        },
        Part {
            code: "LED rosso 5 mm",
            description: "LED rosso standard, circa 1,9 V a 10 mA",
            kind: ComponentKind::Diode {
                model: DiodeModel::RED_LED,
            },
        },
    ]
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
    ]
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

/// Cerca nel catalogo la sigla di un componente, confrontandone i parametri.
pub fn code_of(kind: &ComponentKind) -> Option<&'static str> {
    let list = match kind {
        ComponentKind::Diode { .. } => diodes(),
        ComponentKind::Bjt { .. } => bjts(),
        ComponentKind::Mosfet { .. } => mosfets(),
        ComponentKind::OpAmp { .. } => opamps(),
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
