//! Rifasamento: quanta potenza reattiva capacitiva serve per portare il fattore di
//! potenza al valore voluto, e con quali condensatori in commercio.
//!
//! Il distributore fa pagare l'energia reattiva quando il cos φ medio scende sotto 0,95
//! (in Italia sotto 0,9 si paga di più): si rifasa con condensatori in parallelo al
//! carico, che forniscono localmente la reattiva che il carico induttivo chiede.

use crate::omega;

/// La potenza reattiva capacitiva Qc (var, positiva) che porta il carico P + jQ al
/// fattore di potenza `target`, induttivo. Zero se il carico è già a posto.
pub fn reactive_to_compensate(p: f64, q: f64, target: f64) -> f64 {
    let target = target.clamp(1e-6, 1.0);
    let q_target = p.abs() * (1.0 - target * target).sqrt() / target;
    (q - q_target).max(0.0)
}

/// Capacità di un condensatore monofase che fornisce `qc` var alla tensione `v`:
/// Qc = ωCV².
pub fn capacitance(qc: f64, v: f64, f: f64) -> f64 {
    qc / (omega(f) * v * v)
}

/// Capacità per fase di una batteria trifase a stella che fornisce `qc` var in tutto
/// con la tensione concatenata `v_line`. Ogni condensatore vede la tensione di fase.
pub fn capacitance_star(qc: f64, v_line: f64, f: f64) -> f64 {
    let e = v_line / 3f64.sqrt();
    qc / 3.0 / (omega(f) * e * e)
}

/// Capacità per lato di una batteria trifase a triangolo: ogni condensatore vede la
/// tensione concatenata, quindi basta un terzo della capacità della stella.
pub fn capacitance_delta(qc: f64, v_line: f64, f: f64) -> f64 {
    qc / 3.0 / (omega(f) * v_line * v_line)
}

/// Condensatori monofase per rifasamento e marcia motori, 450 V~ (valori tipici dei
/// cataloghi Ducati Energia, ICAR, Comar), in µF.
pub const SINGLE_PHASE_UF: [f64; 26] = [
    1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.5, 14.0, 16.0, 18.0, 20.0, 25.0, 30.0,
    35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0,
];

/// Condensatori trifase di rifasamento a 400 V, 50 Hz, collegati a triangolo, in kvar
/// (serie tipica, per esempio Schneider VarPlus Can o ICAR MultiCap).
pub const THREE_PHASE_KVAR: [f64; 15] = [
    1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.25, 7.5, 10.0, 12.5, 15.0, 20.0, 25.0, 30.0,
];

/// Tensione e frequenza nominali dei condensatori trifase in elenco.
pub const BANK_VOLTAGE: f64 = 400.0;
pub const BANK_FREQUENCY: f64 = 50.0;

/// La scelta dai valori in commercio: i pezzi da mettere in parallelo e il totale.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub parts: Vec<f64>,
    pub total: f64,
}

/// I pezzi da mettere in parallelo per arrivare almeno a `need`, dalla serie `series`
/// (in ordine crescente): tanti del valore più grande quanti servono, poi il più
/// piccolo che basta per il resto.
pub fn choose(need: f64, series: &[f64]) -> Choice {
    let mut parts = Vec::new();
    if need <= 0.0 || series.is_empty() {
        return Choice { parts, total: 0.0 };
    }
    let max = series[series.len() - 1];
    let mut rest = need;
    // Una piccola tolleranza: 4,999 kvar diventa un pezzo da 5.
    while rest > max * 1.0001 {
        parts.push(max);
        rest -= max;
    }
    if rest > 1e-9 {
        let v = series
            .iter()
            .copied()
            .find(|v| *v >= rest * 0.9999)
            .unwrap_or(max);
        parts.push(v);
    }
    let total = parts.iter().sum();
    Choice { parts, total }
}

/// La potenza reattiva che fornisce davvero un condensatore trifase da `kvar` nominali
/// alla tensione `v_line` e frequenza `f`: Q cresce con il quadrato della tensione e con
/// la frequenza.
pub fn bank_reactive(kvar: f64, v_line: f64, f: f64) -> f64 {
    kvar * 1e3 * (v_line / BANK_VOLTAGE).powi(2) * (f / BANK_FREQUENCY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rifasare_10_kw_da_0_7_a_0_95() {
        let p: f64 = 10_000.0;
        let q = p * 0.7f64.acos().tan();
        let qc = reactive_to_compensate(p, q, 0.95);
        // Dalla tabella dei coefficienti: 0,692 kvar per kW.
        assert!((qc / p - 0.692).abs() < 0.001, "{}", qc / p);
    }

    #[test]
    fn gia_rifasato_non_serve_niente() {
        assert_eq!(reactive_to_compensate(1000.0, 100.0, 0.9), 0.0);
        assert_eq!(reactive_to_compensate(1000.0, -200.0, 0.9), 0.0);
    }

    #[test]
    fn il_triangolo_vuole_un_terzo_della_capacita() {
        let y = capacitance_star(10e3, 400.0, 50.0);
        let d = capacitance_delta(10e3, 400.0, 50.0);
        assert!((y / d - 3.0).abs() < 1e-9);
        // 10 kvar a 400 V: circa 66 µF per lato a triangolo.
        assert!((d * 1e6 - 66.3).abs() < 0.1, "{}", d * 1e6);
    }

    #[test]
    fn la_scelta_arriva_almeno_al_valore() {
        let c = choose(37.0, &THREE_PHASE_KVAR);
        assert_eq!(c.parts, vec![30.0, 7.5]);
        assert_eq!(choose(5.0, &THREE_PHASE_KVAR).parts, vec![5.0]);
        assert!(choose(0.0, &THREE_PHASE_KVAR).parts.is_empty());
        let m = choose(23.0, &SINGLE_PHASE_UF);
        assert_eq!(m.total, 25.0);
    }

    #[test]
    fn a_230_v_un_condensatore_da_400_v_rende_un_terzo() {
        let q = bank_reactive(10.0, 230.0, 50.0);
        assert!((q - 3306.25).abs() < 0.01);
    }
}
