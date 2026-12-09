//! La catena di blocchi di un ricevitore o di un trasmettitore: guadagno, cifra di rumore
//! (formula di Friis), punto d'intercetta del terz'ordine e compressione riportati
//! all'ingresso, livello del segnale dopo ogni blocco.

use crate::modulation::{db_to_lin, lin_to_db};

/// Un blocco a due porte, in dB e dBm.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    pub name: String,
    pub gain_db: f64,
    /// Cifra di rumore; per un blocco passivo è la sua perdita.
    pub nf_db: f64,
    /// Intercetta del terz'ordine all'ingresso (dBm); `None` per i passivi ideali.
    pub iip3_dbm: Option<f64>,
    /// Compressione di 1 dB all'uscita (dBm).
    pub op1db_dbm: Option<f64>,
}

impl Stage {
    /// Un blocco passivo (filtro, cavo, connettore): perdita = cifra di rumore.
    pub fn passive(name: impl Into<String>, loss_db: f64) -> Stage {
        Stage {
            name: name.into(),
            gain_db: -loss_db,
            nf_db: loss_db,
            iip3_dbm: None,
            op1db_dbm: None,
        }
    }

    pub fn active(
        name: impl Into<String>,
        gain_db: f64,
        nf_db: f64,
        iip3_dbm: Option<f64>,
        op1db_dbm: Option<f64>,
    ) -> Stage {
        Stage {
            name: name.into(),
            gain_db,
            nf_db,
            iip3_dbm,
            op1db_dbm,
        }
    }
}

/// Il risultato della catena.
#[derive(Debug, Clone, PartialEq)]
pub struct Cascade {
    pub gain_db: f64,
    pub nf_db: f64,
    /// IIP3 complessivo (dBm), se almeno un blocco ha l'IIP3.
    pub iip3_dbm: Option<f64>,
    /// La cifra di rumore cumulata dopo ciascun blocco: si vede quanto pesa ognuno.
    pub nf_after: Vec<f64>,
    /// Il contributo di ogni blocco al fattore di rumore (F_i − 1)/G_prima, in percento.
    pub share: Vec<f64>,
}

/// La formula di Friis: F = F1 + (F2 − 1)/G1 + (F3 − 1)/(G1·G2) + …, e per l'IIP3
/// 1/IIP3 = 1/IIP3_1 + G1/IIP3_2 + G1·G2/IIP3_3 + … (in potenze lineari).
pub fn cascade(stages: &[Stage]) -> Cascade {
    let mut g = 1.0; // guadagno lineare prima del blocco
    let mut f = 1.0;
    let mut inv_ip3 = 0.0;
    let mut has_ip3 = false;
    let mut nf_after = Vec::with_capacity(stages.len());
    let mut parts = Vec::with_capacity(stages.len());
    for (i, s) in stages.iter().enumerate() {
        let fi = db_to_lin(s.nf_db);
        let add = if i == 0 { fi } else { (fi - 1.0) / g };
        parts.push(if i == 0 { fi - 1.0 } else { add });
        f += if i == 0 { fi - 1.0 } else { add };
        if let Some(ip3) = s.iip3_dbm {
            has_ip3 = true;
            inv_ip3 += g / db_to_lin(ip3);
        }
        g *= db_to_lin(s.gain_db);
        nf_after.push(lin_to_db(f));
    }
    let total = (f - 1.0).max(1e-12);
    Cascade {
        gain_db: lin_to_db(g),
        nf_db: lin_to_db(f),
        iip3_dbm: (has_ip3 && inv_ip3 > 0.0).then(|| lin_to_db(1.0 / inv_ip3)),
        nf_after,
        share: parts.iter().map(|p| 100.0 * p / total).collect(),
    }
}

/// Il rumore termico (dBm) in una banda `b` Hz a 290 K: −174 dBm/Hz + 10·log10(B).
pub fn thermal_noise_dbm(b: f64) -> f64 {
    -173.975 + 10.0 * b.max(1.0).log10()
}

/// La sensibilità (dBm): rumore nella banda + cifra di rumore + SNR richiesto.
pub fn sensitivity_dbm(b: f64, nf_db: f64, snr_db: f64) -> f64 {
    thermal_noise_dbm(b) + nf_db + snr_db
}

/// La dinamica libera da spurie (dB): 2/3·(IIP3 − rumore in ingresso).
pub fn sfdr_db(iip3_dbm: f64, noise_floor_dbm: f64) -> f64 {
    2.0 / 3.0 * (iip3_dbm - noise_floor_dbm)
}

/// La perdita per disadattamento (dB) con un ROS (VSWR) dato: −10·log10(1 − |Γ|²).
pub fn mismatch_loss_db(vswr: f64) -> f64 {
    let v = vswr.max(1.0);
    let g = (v - 1.0) / (v + 1.0);
    -lin_to_db(1.0 - g * g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friis_esempio_classico() {
        // LNA 15 dB / 1 dB, poi mixer 10 dB di NF: 1,259 + 9/31,6 = 1,544 → 1,89 dB.
        let c = cascade(&[
            Stage::active("LNA", 15.0, 1.0, None, None),
            Stage::active("Mixer", 0.0, 10.0, None, None),
        ]);
        assert!((c.nf_db - 1.886).abs() < 0.01, "{}", c.nf_db);
        assert!((c.gain_db - 15.0).abs() < 1e-9);
    }

    #[test]
    fn il_filtro_davanti_si_somma() {
        let c = cascade(&[
            Stage::passive("Filtro", 2.0),
            Stage::active("LNA", 15.0, 1.0, None, None),
        ]);
        assert!((c.nf_db - 3.0).abs() < 1e-9);
        assert!((c.share.iter().sum::<f64>() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn iip3_peggiora_col_guadagno_davanti() {
        let c = cascade(&[
            Stage::active("LNA", 20.0, 1.0, Some(0.0), None),
            Stage::active("Rx", 0.0, 8.0, Some(-10.0), None),
        ]);
        // 1/IIP3 = 1/1 mW + 100/0,1 mW → circa −30 dBm.
        let ip3 = c.iip3_dbm.unwrap();
        assert!((ip3 + 30.0).abs() < 0.1, "{ip3}");
    }

    #[test]
    fn rumore_e_sensibilità() {
        assert!((thermal_noise_dbm(1e6) + 114.0).abs() < 0.03);
        assert!((sensitivity_dbm(125e3, 6.0, -20.0) + 137.0).abs() < 0.1);
        assert!((mismatch_loss_db(2.0) - 0.512).abs() < 0.01);
    }
}
