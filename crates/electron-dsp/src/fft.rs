//! La trasformata di Fourier discreta: FFT radix-2 e, per lunghezze qualsiasi,
//! l'algoritmo di Bluestein (la DFT come convoluzione con un "chirp").

use std::f64::consts::PI;

use crate::cplx::cis;
use crate::Complex;

/// La potenza di due più piccola non minore di `n`.
pub fn next_pow2(n: usize) -> usize {
    n.max(1).next_power_of_two()
}

/// FFT sul posto; `x.len()` deve essere una potenza di due. `inverse` calcola la
/// trasformata inversa senza dividere per N.
fn fft_pow2(x: &mut [Complex], inverse: bool) {
    let n = x.len();
    if n <= 1 {
        return;
    }
    // Permutazione bit-reversal.
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            x.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let w = cis(sign * 2.0 * PI / len as f64);
        for start in (0..n).step_by(len) {
            let mut wk = Complex::ONE;
            for k in 0..len / 2 {
                let a = x[start + k];
                let b = x[start + k + len / 2] * wk;
                x[start + k] = a + b;
                x[start + k + len / 2] = a - b;
                wk = wk * w;
            }
        }
        len <<= 1;
    }
}

/// La DFT di una sequenza di lunghezza qualsiasi: X[k] = Σ x[n] e^{−j2πkn/N}.
pub fn dft(x: &[Complex]) -> Vec<Complex> {
    let n = x.len();
    if n == 0 {
        return Vec::new();
    }
    if n.is_power_of_two() {
        let mut v = x.to_vec();
        fft_pow2(&mut v, false);
        return v;
    }
    // Bluestein: kn = (k² + n² − (k−n)²)/2.
    let m = next_pow2(2 * n - 1);
    let chirp: Vec<Complex> = (0..n)
        .map(|k| {
            let kk = (k as u128 * k as u128) % (2 * n as u128);
            cis(-PI * kk as f64 / n as f64)
        })
        .collect();
    let mut a = vec![Complex::ZERO; m];
    for k in 0..n {
        a[k] = x[k] * chirp[k];
    }
    let mut b = vec![Complex::ZERO; m];
    b[0] = chirp[0].conj();
    for k in 1..n {
        b[k] = chirp[k].conj();
        b[m - k] = chirp[k].conj();
    }
    fft_pow2(&mut a, false);
    fft_pow2(&mut b, false);
    for k in 0..m {
        a[k] = a[k] * b[k];
    }
    fft_pow2(&mut a, true);
    (0..n)
        .map(|k| a[k].scale(1.0 / m as f64) * chirp[k])
        .collect()
}

/// La DFT di un segnale reale.
pub fn dft_real(x: &[f64]) -> Vec<Complex> {
    let v: Vec<Complex> = x.iter().map(|v| Complex::new(*v, 0.0)).collect();
    dft(&v)
}

/// L'inversa: x[n] = (1/N) Σ X[k] e^{+j2πkn/N}.
pub fn idft(x: &[Complex]) -> Vec<Complex> {
    let n = x.len();
    let conj: Vec<Complex> = x.iter().map(|v| v.conj()).collect();
    dft(&conj)
        .into_iter()
        .map(|v| v.conj().scale(1.0 / n as f64))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive(x: &[Complex]) -> Vec<Complex> {
        let n = x.len();
        (0..n)
            .map(|k| {
                x.iter().enumerate().fold(Complex::ZERO, |a, (i, v)| {
                    a + *v * cis(-2.0 * PI * (k * i) as f64 / n as f64)
                })
            })
            .collect()
    }

    #[test]
    fn come_la_dft_diretta() {
        for n in [1, 2, 7, 16, 100, 127] {
            let x: Vec<Complex> = (0..n)
                .map(|i| Complex::new((i as f64 * 0.7).sin(), (i as f64 * 0.3).cos()))
                .collect();
            let a = dft(&x);
            let b = naive(&x);
            for (p, q) in a.iter().zip(&b) {
                assert!((*p - *q).abs() < 1e-8 * n as f64, "n = {n}");
            }
            let back = idft(&a);
            for (p, q) in back.iter().zip(&x) {
                assert!((*p - *q).abs() < 1e-9 * n as f64);
            }
        }
    }
}
