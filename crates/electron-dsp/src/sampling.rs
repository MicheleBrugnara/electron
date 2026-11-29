//! Campionamento e quantizzazione: dove finisce una frequenza sopra Nyquist, come si
//! ricostruisce il segnale dai campioni, quanto rumore aggiunge un convertitore a N bit.

use crate::signal::Noise;

/// La frequenza apparente di un tono a `f` hertz campionato a `fs`: lo spettro si
/// ripiega attorno ai multipli di fs/2 e ricade tra 0 e fs/2.
pub fn alias(f: f64, fs: f64) -> f64 {
    let r = f.abs().rem_euclid(fs);
    if r > fs / 2.0 {
        fs - r
    } else {
        r
    }
}

/// La "zona di Nyquist" di una frequenza: 1 tra 0 e fs/2, 2 tra fs/2 e fs, e così
/// via. Nelle zone pari lo spettro arriva rovesciato.
pub fn nyquist_zone(f: f64, fs: f64) -> usize {
    (f.abs() / (fs / 2.0)).floor() as usize + 1
}

/// La ricostruzione dai campioni `x` (presi a intervalli di 1/fs a partire da t = 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reconstruction {
    /// Ogni campione resta fermo fino al successivo, come un DAC senza filtro.
    ZeroOrderHold,
    /// Segmenti tra un campione e l'altro.
    Linear,
    /// La somma di sinc di Whittaker-Shannon: esatta per un segnale a banda limitata.
    Sinc,
}

/// Il valore ricostruito all'istante `t` (in campioni, non in secondi).
pub fn reconstruct(x: &[f64], t: f64, how: Reconstruction) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let last = x.len() - 1;
    match how {
        Reconstruction::ZeroOrderHold => x[(t.floor().max(0.0) as usize).min(last)],
        Reconstruction::Linear => {
            let i = (t.floor().max(0.0) as usize).min(last);
            let j = (i + 1).min(last);
            let a = (t - i as f64).clamp(0.0, 1.0);
            x[i] * (1.0 - a) + x[j] * a
        }
        Reconstruction::Sinc => x
            .iter()
            .enumerate()
            .map(|(k, v)| {
                let u = t - k as f64;
                if u.abs() < 1e-12 {
                    *v
                } else {
                    let p = std::f64::consts::PI * u;
                    v * p.sin() / p
                }
            })
            .sum(),
    }
}

/// Un convertitore a `bits` bit con fondo scala ±`full_scale`, a gradino centrato
/// sullo zero (mid-tread).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quantizer {
    pub bits: u32,
    pub full_scale: f64,
    /// Il dither triangolare (TPDF) di ±1 LSB, aggiunto prima di arrotondare.
    pub dither: bool,
}

impl Quantizer {
    /// Il passo, il "bit meno significativo".
    pub fn lsb(&self) -> f64 {
        2.0 * self.full_scale / 2f64.powi(self.bits as i32)
    }

    /// Il rapporto segnale/rumore di quantizzazione ideale con una sinusoide a fondo
    /// scala: 6,02·N + 1,76 dB.
    pub fn ideal_sqnr_db(&self) -> f64 {
        6.02 * self.bits as f64 + 1.76
    }

    /// I campioni quantizzati.
    pub fn quantize(&self, x: &[f64]) -> Vec<f64> {
        let q = self.lsb();
        let top = self.full_scale - q;
        let bottom = -self.full_scale;
        let mut nz = Noise::new(4242);
        x.iter()
            .map(|v| {
                let d = if self.dither {
                    (nz.uniform() - nz.uniform()) * q
                } else {
                    0.0
                };
                (((v + d) / q).round() * q).clamp(bottom, top)
            })
            .collect()
    }
}

/// Il rapporto segnale/rumore misurato tra un segnale e la sua versione degradata, in dB.
pub fn sqnr_db(x: &[f64], y: &[f64]) -> f64 {
    let ps: f64 = x.iter().map(|v| v * v).sum();
    let pe: f64 = x.iter().zip(y).map(|(a, b)| (a - b) * (a - b)).sum();
    if pe <= 0.0 {
        f64::INFINITY
    } else {
        10.0 * (ps / pe).log10()
    }
}

/// I bit effettivi da un rapporto segnale/rumore misurato con una sinusoide a fondo
/// scala: ENOB = (SINAD − 1,76) / 6,02.
pub fn enob(sinad_db: f64) -> f64 {
    (sinad_db - 1.76) / 6.02
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{generate, Component};

    #[test]
    fn ripiegamento() {
        assert!((alias(100.0, 1000.0) - 100.0).abs() < 1e-9);
        assert!((alias(900.0, 1000.0) - 100.0).abs() < 1e-9);
        assert!((alias(1100.0, 1000.0) - 100.0).abs() < 1e-9);
        assert!((alias(600.0, 1000.0) - 400.0).abs() < 1e-9);
        assert_eq!(nyquist_zone(600.0, 1000.0), 2);
        assert_eq!(nyquist_zone(1100.0, 1000.0), 3);
    }

    #[test]
    fn sinc_ricostruisce_tra_i_campioni() {
        // 0,1 cicli per campione, ben sotto Nyquist; lontano dai bordi l'errore è piccolo.
        let x: Vec<f64> = (0..400)
            .map(|k| (0.2 * std::f64::consts::PI * k as f64).sin())
            .collect();
        for t in [180.3, 200.5, 210.77] {
            let want = (0.2 * std::f64::consts::PI * t).sin();
            let got = reconstruct(&x, t, Reconstruction::Sinc);
            assert!((got - want).abs() < 0.01, "{t}: {got} vs {want}");
        }
    }

    #[test]
    fn rumore_di_quantizzazione() {
        // Sinusoide quasi a fondo scala, frequenza non commensurata.
        let x = generate(
            &[Component::sine(1234.567, 0.999)],
            0.0,
            0.0,
            48000.0,
            16384,
        );
        for bits in [8, 12, 16] {
            let q = Quantizer {
                bits,
                full_scale: 1.0,
                dither: false,
            };
            let s = sqnr_db(&x, &q.quantize(&x));
            assert!((s - q.ideal_sqnr_db()).abs() < 1.0, "{bits} bit: {s}");
            assert!((enob(s) - bits as f64).abs() < 0.2);
        }
        // Il dither costa circa 4,8 dB di rumore in più.
        let q = Quantizer {
            bits: 12,
            full_scale: 1.0,
            dither: true,
        };
        let s = sqnr_db(&x, &q.quantize(&x));
        assert!((q.ideal_sqnr_db() - s - 4.77).abs() < 1.0, "{s}");
    }
}
