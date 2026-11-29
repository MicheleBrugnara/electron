//! Le finestre: pesi che smorzano i bordi di un tratto di segnale.
//!
//! Servono in due posti: nel progetto dei FIR (la finestra tronca dolcemente la risposta
//! ideale, infinita) e nell'analisi spettrale (riduce la dispersione, il *leakage*).

use std::f64::consts::PI;

/// Una finestra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Window {
    Rectangular,
    Hann,
    Hamming,
    Blackman,
    /// Blackman-Harris a 4 termini.
    BlackmanHarris,
    /// Flat-top (per misurare l'ampiezza delle righe).
    FlatTop,
    /// Kaiser con il parametro β (0 = rettangolare, 5 ≈ Hamming, 8,6 ≈ Blackman).
    Kaiser(f64),
}

impl Window {
    /// Le finestre fisse, senza Kaiser.
    pub const FIXED: [Window; 6] = [
        Window::Rectangular,
        Window::Hann,
        Window::Hamming,
        Window::Blackman,
        Window::BlackmanHarris,
        Window::FlatTop,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Window::Rectangular => "Rettangolare",
            Window::Hann => "Hann",
            Window::Hamming => "Hamming",
            Window::Blackman => "Blackman",
            Window::BlackmanHarris => "Blackman-Harris",
            Window::FlatTop => "Flat-top",
            Window::Kaiser(_) => "Kaiser",
        }
    }

    /// I coefficienti dei coseni: w = a0 − a1 cos x + a2 cos 2x − a3 cos 3x + a4 cos 4x.
    fn cosine_terms(&self) -> Option<[f64; 5]> {
        Some(match self {
            Window::Rectangular => [1.0, 0.0, 0.0, 0.0, 0.0],
            Window::Hann => [0.5, 0.5, 0.0, 0.0, 0.0],
            Window::Hamming => [0.54, 0.46, 0.0, 0.0, 0.0],
            Window::Blackman => [0.42, 0.5, 0.08, 0.0, 0.0],
            Window::BlackmanHarris => [0.35875, 0.48829, 0.14128, 0.01168, 0.0],
            Window::FlatTop => [
                0.21557895,
                0.41663158,
                0.277263158,
                0.083578947,
                0.006947368,
            ],
            Window::Kaiser(_) => return None,
        })
    }

    /// `n` pesi simmetrici (il primo e l'ultimo agli estremi), come serve ai FIR.
    pub fn symmetric(&self, n: usize) -> Vec<f64> {
        self.weights(n, n.saturating_sub(1).max(1))
    }

    /// `n` pesi periodici (come se la finestra continuasse), come serve alla FFT.
    pub fn periodic(&self, n: usize) -> Vec<f64> {
        self.weights(n, n.max(1))
    }

    fn weights(&self, n: usize, period: usize) -> Vec<f64> {
        if n == 1 {
            return vec![1.0];
        }
        let m = period as f64;
        match self {
            Window::Kaiser(beta) => {
                let den = bessel_i0(*beta);
                (0..n)
                    .map(|k| {
                        let r = 2.0 * k as f64 / m - 1.0;
                        bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / den
                    })
                    .collect()
            }
            _ => {
                let a = self.cosine_terms().unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0]);
                (0..n)
                    .map(|k| {
                        let x = 2.0 * PI * k as f64 / m;
                        a[0] - a[1] * x.cos() + a[2] * (2.0 * x).cos() - a[3] * (3.0 * x).cos()
                            + a[4] * (4.0 * x).cos()
                    })
                    .collect()
            }
        }
    }

    /// L'attenuazione tipica in banda oscura di un FIR progettato con questa finestra (dB).
    pub fn fir_attenuation(&self) -> f64 {
        match self {
            Window::Rectangular => 21.0,
            Window::Hann => 44.0,
            Window::Hamming => 53.0,
            Window::Blackman => 74.0,
            Window::BlackmanHarris => 92.0,
            Window::FlatTop => 90.0,
            Window::Kaiser(beta) => kaiser_attenuation(*beta),
        }
    }

    /// La larghezza della transizione di un FIR di `n` coefficienti, in frazioni di fs:
    /// Δf ≈ D / n.
    pub fn transition_factor(&self) -> f64 {
        match self {
            Window::Rectangular => 0.92,
            Window::Hann => 3.1,
            Window::Hamming => 3.3,
            Window::Blackman => 5.5,
            Window::BlackmanHarris => 6.5,
            Window::FlatTop => 9.0,
            Window::Kaiser(beta) => (kaiser_attenuation(*beta) - 7.95) / 14.36,
        }
    }
}

/// La funzione di Bessel modificata di prima specie, ordine zero (serie di potenze).
pub fn bessel_i0(x: f64) -> f64 {
    let y = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..200 {
        term *= y / (k * k) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// Il β di Kaiser che dà l'attenuazione `a` (dB) in banda oscura.
pub fn kaiser_beta(a: f64) -> f64 {
    if a > 50.0 {
        0.1102 * (a - 8.7)
    } else if a >= 21.0 {
        0.5842 * (a - 21.0).powf(0.4) + 0.07886 * (a - 21.0)
    } else {
        0.0
    }
}

/// L'inverso di [`kaiser_beta`], per mostrare l'attenuazione di un β scelto a mano.
pub fn kaiser_attenuation(beta: f64) -> f64 {
    if beta <= 0.0 {
        return 21.0;
    }
    let (mut lo, mut hi) = (21.0, 300.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if kaiser_beta(mid) < beta {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Il numero di coefficienti di un FIR di Kaiser con attenuazione `a` (dB) e transizione
/// `df` (frazione di fs): N ≈ (A − 7,95) / (14,36 Δf) + 1.
pub fn kaiser_length(a: f64, df: f64) -> usize {
    (((a - 7.95) / (14.36 * df)).ceil() as isize + 1).max(3) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_simmetrica_e_nulla_ai_bordi() {
        let w = Window::Hann.symmetric(11);
        assert!(w[0].abs() < 1e-12 && w[10].abs() < 1e-12);
        assert!((w[5] - 1.0).abs() < 1e-12);
        for k in 0..11 {
            assert!((w[k] - w[10 - k]).abs() < 1e-12);
        }
    }

    #[test]
    fn kaiser_zero_e_rettangolare() {
        assert!(Window::Kaiser(0.0)
            .symmetric(8)
            .iter()
            .all(|v| (v - 1.0).abs() < 1e-12));
    }

    #[test]
    fn beta_e_attenuazione_inverse() {
        for a in [30.0, 50.0, 60.0, 90.0] {
            assert!((kaiser_attenuation(kaiser_beta(a)) - a).abs() < 1e-6);
        }
    }

    #[test]
    fn i0_valori_noti() {
        assert!((bessel_i0(0.0) - 1.0).abs() < 1e-15);
        assert!((bessel_i0(1.0) - 1.2660658777520082).abs() < 1e-12);
        assert!((bessel_i0(5.0) - 27.239871823604442).abs() < 1e-9);
    }
}
