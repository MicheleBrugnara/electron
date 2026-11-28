//! Catalogo di componenti reali che si trovano in commercio.
//!
//! Per ora contiene le serie di valori standard per resistori e condensatori e i diodi più
//! comuni. Transistor, op-amp e integrati da catalogo arriveranno insieme ai loro modelli.
//! I parametri dei diodi sono approssimati dai modelli SPICE pubblicati per ciascuna sigla.

use crate::component::{ComponentKind, DiodeModel};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valori_standard() {
        assert!((nearest_standard(4600.0, &E12) - 4700.0).abs() < 1e-9);
        assert!((nearest_standard(9.6, &E12) - 10.0).abs() < 1e-9);
        assert!((nearest_standard(5.0e-9, &E24) - 5.1e-9).abs() < 1e-18);
    }
}
