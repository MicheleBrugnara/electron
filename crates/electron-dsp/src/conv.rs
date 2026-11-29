//! Convoluzione e correlazione: l'uscita di un sistema lineare dalla sua risposta
//! all'impulso, e la somiglianza tra due segnali al variare del ritardo.

use crate::fft::{dft, idft, next_pow2};
use crate::Complex;

/// La convoluzione lineare: y[n] = Σ x[k]·h[n−k], lunga len(x) + len(h) − 1.
/// Diretta per sequenze corte, con la FFT per quelle lunghe.
pub fn convolve(x: &[f64], h: &[f64]) -> Vec<f64> {
    if x.is_empty() || h.is_empty() {
        return Vec::new();
    }
    let n = x.len() + h.len() - 1;
    if x.len().min(h.len()) <= 64 {
        let mut y = vec![0.0; n];
        for (i, a) in x.iter().enumerate() {
            for (j, b) in h.iter().enumerate() {
                y[i + j] += a * b;
            }
        }
        return y;
    }
    let m = next_pow2(n);
    let pad = |v: &[f64]| {
        let mut out = vec![Complex::new(0.0, 0.0); m];
        for (o, a) in out.iter_mut().zip(v) {
            *o = Complex::new(*a, 0.0);
        }
        out
    };
    let a = dft(&pad(x));
    let b = dft(&pad(h));
    let p: Vec<Complex> = a.iter().zip(&b).map(|(u, v)| *u * *v).collect();
    idft(&p)[..n].iter().map(|c| c.re).collect()
}

/// La convoluzione circolare di due sequenze lunghe N: quella che fa la DFT.
pub fn circular_convolve(x: &[f64], h: &[f64]) -> Vec<f64> {
    let n = x.len().max(h.len());
    (0..n)
        .map(|i| {
            (0..n)
                .map(|j| {
                    let a = x.get(j).copied().unwrap_or(0.0);
                    let b = h.get((i + n - j) % n).copied().unwrap_or(0.0);
                    a * b
                })
                .sum()
        })
        .collect()
}

/// La correlazione incrociata r[ℓ] = Σ x[k+ℓ]·y[k] per ℓ da −(len(y)−1) a len(x)−1.
/// Un picco a ℓ = d dice che x contiene y ritardato di d campioni.
#[derive(Debug, Clone, PartialEq)]
pub struct Xcorr {
    /// I ritardi, in campioni.
    pub lags: Vec<i64>,
    pub values: Vec<f64>,
}

impl Xcorr {
    /// Il ritardo del picco più alto (in valore assoluto) e il suo valore.
    pub fn peak(&self) -> Option<(i64, f64)> {
        self.lags
            .iter()
            .zip(&self.values)
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map(|(l, v)| (*l, *v))
    }
}

/// La correlazione, normalizzata in modo che due segnali uguali diano 1 a ritardo zero
/// (divisa per √(Ex·Ey)).
pub fn xcorr(x: &[f64], y: &[f64]) -> Xcorr {
    let rev: Vec<f64> = y.iter().rev().copied().collect();
    let c = convolve(x, &rev);
    let ex: f64 = x.iter().map(|v| v * v).sum();
    let ey: f64 = y.iter().map(|v| v * v).sum();
    let norm = (ex * ey).sqrt().max(1e-300);
    let first = -(y.len() as i64 - 1);
    Xcorr {
        lags: (0..c.len()).map(|i| first + i as i64).collect(),
        values: c.iter().map(|v| v / norm).collect(),
    }
}

/// Il codice di Barker di 13 elementi: la sua autocorrelazione ha lobi laterali alti
/// solo 1/13. Si usa nei radar e nel Wi-Fi a 1 e 2 Mbit/s.
pub const BARKER13: [f64; 13] = [
    1.0, 1.0, 1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, 1.0,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diretta_e_con_fft_coincidono() {
        let x: Vec<f64> = (0..300).map(|i| ((i * 37) % 11) as f64 - 5.0).collect();
        let h: Vec<f64> = (0..100).map(|i| ((i * 13) % 7) as f64 - 3.0).collect();
        let fast = convolve(&x, &h);
        let mut slow = vec![0.0; x.len() + h.len() - 1];
        for (i, a) in x.iter().enumerate() {
            for (j, b) in h.iter().enumerate() {
                slow[i + j] += a * b;
            }
        }
        let err = fast
            .iter()
            .zip(&slow)
            .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
        assert!(err < 1e-8, "{err}");
    }

    #[test]
    fn media_mobile() {
        let y = convolve(&[1.0, 1.0, 1.0, 1.0], &[0.5, 0.5]);
        assert_eq!(y, vec![0.5, 1.0, 1.0, 1.0, 0.5]);
        // Circolare: la coda rientra all'inizio.
        let c = circular_convolve(&[1.0, 2.0, 3.0, 4.0], &[1.0, 1.0, 0.0, 0.0]);
        assert_eq!(c, vec![5.0, 3.0, 5.0, 7.0]);
    }

    #[test]
    fn la_correlazione_trova_il_ritardo() {
        let mut x = vec![0.0; 200];
        for (k, b) in BARKER13.iter().enumerate() {
            x[57 + k] = *b;
        }
        let r = xcorr(&x, &BARKER13);
        let (lag, v) = r.peak().unwrap();
        assert_eq!(lag, 57);
        assert!((v - 1.0).abs() < 1e-9);
        // I lobi laterali dell'autocorrelazione di Barker: al più 1/13.
        let a = xcorr(&BARKER13, &BARKER13);
        for (l, v) in a.lags.iter().zip(&a.values) {
            if *l != 0 {
                assert!(v.abs() <= 1.0 / 13.0 + 1e-9);
            }
        }
    }
}
