//! Lo spettro di un tratto di segnale: finestra, zero-padding, ampiezze corrette per il
//! guadagno della finestra, ricerca delle righe e parametri delle finestre (ENBW,
//! scalloping, lobi laterali). Più lo spettrogramma (STFT).

use crate::fft::{dft_real, next_pow2};
use crate::filter::db;
use crate::window::Window;

/// Lo spettro a un lato: per ogni frequenza normalizzata (0 – 0,5) l'ampiezza di picco
/// della sinusoide che ci cadrebbe esattamente sopra.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrum {
    pub freqs: Vec<f64>,
    pub amp: Vec<f64>,
    /// La lunghezza della FFT (campioni più zeri).
    pub nfft: usize,
    /// I campioni veri.
    pub n: usize,
}

/// La lunghezza della FFT con zero-padding: N × fattore, arrotondato a potenza di due
/// se `pow2`.
pub fn fft_len(n: usize, pad: usize, pow2: bool) -> usize {
    let m = n * pad.max(1);
    if pow2 {
        next_pow2(m)
    } else {
        m
    }
}

/// Calcola lo spettro con la finestra data e una FFT di `nfft` punti (≥ N).
pub fn spectrum(x: &[f64], window: Window, nfft: usize) -> Spectrum {
    let n = x.len();
    let nfft = nfft.max(n).max(1);
    let w = window.periodic(n);
    let sum: f64 = w.iter().sum::<f64>().max(1e-300);
    let mut buf = vec![0.0; nfft];
    for i in 0..n {
        buf[i] = x[i] * w[i];
    }
    let xf = dft_real(&buf);
    let half = nfft / 2;
    let (freqs, amp) = (0..=half)
        .map(|k| {
            let f = k as f64 / nfft as f64;
            let a = xf[k].abs() / sum * if k == 0 || 2 * k == nfft { 1.0 } else { 2.0 };
            (f, a)
        })
        .unzip();
    Spectrum {
        freqs,
        amp,
        nfft,
        n,
    }
}

/// Una riga trovata nello spettro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    /// Frequenza normalizzata, interpolata tra i bin.
    pub freq: f64,
    /// Ampiezza di picco (lineare), interpolata.
    pub amp: f64,
}

/// Le `count` righe più alte (massimi locali), con interpolazione parabolica sui dB.
pub fn peaks(s: &Spectrum, count: usize, floor_db: f64) -> Vec<Peak> {
    let a = &s.amp;
    let mut out: Vec<Peak> = Vec::new();
    for k in 1..a.len().saturating_sub(1) {
        if a[k] > a[k - 1] && a[k] >= a[k + 1] && db(a[k]) > floor_db {
            let (l, c, r) = (db(a[k - 1]), db(a[k]), db(a[k + 1]));
            let den = l - 2.0 * c + r;
            let p = if den.abs() > 1e-12 {
                (0.5 * (l - r) / den).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let peak_db = c - 0.25 * (l - r) * p;
            out.push(Peak {
                freq: (k as f64 + p) / s.nfft as f64,
                amp: 10f64.powf(peak_db / 20.0),
            });
        }
    }
    // Anche la continua, se è alta.
    if a.len() > 1 && a[0] > a[1] && db(a[0]) > floor_db {
        out.push(Peak {
            freq: 0.0,
            amp: a[0],
        });
    }
    out.sort_by(|p, q| q.amp.total_cmp(&p.amp));
    out.truncate(count);
    out
}

/// Il pavimento di rumore: la mediana delle ampiezze, in dB.
pub fn noise_floor_db(s: &Spectrum) -> f64 {
    let mut v: Vec<f64> = s.amp.iter().map(|a| db(*a)).collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(-300.0)
}

/// I parametri di una finestra di `n` punti, misurati sul suo spettro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowInfo {
    /// Guadagno coerente: media dei pesi (1 per la rettangolare).
    pub coherent_gain: f64,
    /// Banda equivalente di rumore, in bin.
    pub enbw: f64,
    /// Perdita a metà tra due bin (scalloping), in dB (positiva).
    pub scallop_db: f64,
    /// Il lobo laterale più alto, in dB rispetto al principale (negativo).
    pub sidelobe_db: f64,
    /// Larghezza del lobo principale a −3 dB, in bin.
    pub width_3db: f64,
}

pub fn window_info(window: Window, n: usize) -> WindowInfo {
    let w = window.periodic(n);
    let s: f64 = w.iter().sum();
    let s2: f64 = w.iter().map(|v| v * v).sum();
    let pad = 64;
    let mut buf = vec![0.0; n * pad];
    buf[..n].copy_from_slice(&w);
    let xf = dft_real(&buf);
    let mag: Vec<f64> = xf[..n * pad / 2].iter().map(|c| c.abs() / s).collect();
    // Scalloping: a mezzo bin.
    let scallop = -db(mag[pad / 2]);
    // −3 dB.
    let k3 = mag.iter().position(|m| *m < 1.0 / 2f64.sqrt()).unwrap_or(0);
    // Fine del lobo principale: il primo minimo.
    let mut k = 1;
    while k + 1 < mag.len() && mag[k + 1] < mag[k] {
        k += 1;
    }
    let side = mag[k..].iter().fold(0.0f64, |m, v| m.max(*v));
    WindowInfo {
        coherent_gain: s / n as f64,
        enbw: n as f64 * s2 / (s * s),
        scallop_db: scallop,
        sidelobe_db: db(side),
        width_3db: 2.0 * k3 as f64 / pad as f64,
    }
}

/// Lo spettrogramma: spettri di tratti successivi (STFT), in dB.
#[derive(Debug, Clone, PartialEq)]
pub struct Stft {
    /// Una colonna per tratto, dalla continua a fs/2, in dB (ampiezza di picco).
    pub frames: Vec<Vec<f64>>,
    /// L'istante centrale di ogni tratto, in campioni.
    pub centers: Vec<f64>,
    pub nfft: usize,
}

/// Tratti di `len` campioni ogni `hop`, con la finestra data e zero-padding a `nfft`.
pub fn stft(x: &[f64], window: Window, len: usize, hop: usize, nfft: usize) -> Stft {
    let len = len.clamp(2, x.len().max(2));
    let hop = hop.max(1);
    let mut frames = Vec::new();
    let mut centers = Vec::new();
    let mut start = 0;
    while start + len <= x.len() {
        let s = spectrum(&x[start..start + len], window, nfft);
        frames.push(s.amp.iter().map(|a| db(*a)).collect());
        centers.push(start as f64 + len as f64 / 2.0);
        start += hop;
    }
    Stft {
        frames,
        centers,
        nfft: nfft.max(len),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{generate, Component, Shape};

    #[test]
    fn ampiezza_giusta_sul_bin() {
        // 1000 campioni a 1 kHz, 50 Hz: esattamente sul bin 50.
        let x = generate(&[Component::sine(50.0, 2.0)], 0.0, 0.0, 1000.0, 1000);
        for w in [Window::Rectangular, Window::Hann, Window::FlatTop] {
            let s = spectrum(&x, w, 1000);
            assert!((s.amp[50] - 2.0).abs() < 1e-6, "{w:?}: {}", s.amp[50]);
        }
    }

    #[test]
    fn flat_top_misura_anche_tra_due_bin() {
        let x = generate(&[Component::sine(50.5, 1.0)], 0.0, 0.0, 1000.0, 1000);
        let max = |s: &Spectrum| s.amp.iter().fold(0.0f64, |m, v| m.max(*v));
        // Rettangolare: −3,9 dB di scalloping; flat-top: meno di 0,02 dB.
        let r = spectrum(&x, Window::Rectangular, 1000);
        let f = spectrum(&x, Window::FlatTop, 1000);
        assert!((db(max(&r)) + 3.92).abs() < 0.05, "{}", max(&r));
        assert!(db(max(&f)).abs() < 0.02, "{}", max(&f));
        // L'interpolazione ritrova la frequenza tra i due bin.
        let p = peaks(&spectrum(&x, Window::Hann, 1000), 1, -100.0)[0];
        assert!((p.freq * 1000.0 - 50.5).abs() < 0.05, "{}", p.freq * 1000.0);
    }

    #[test]
    fn parametri_delle_finestre() {
        let r = window_info(Window::Rectangular, 256);
        assert!((r.enbw - 1.0).abs() < 1e-9);
        assert!((r.scallop_db - 3.92).abs() < 0.05);
        assert!((r.sidelobe_db + 13.3).abs() < 0.3);
        let h = window_info(Window::Hann, 256);
        assert!((h.enbw - 1.5).abs() < 1e-6);
        assert!((h.coherent_gain - 0.5).abs() < 1e-9);
        assert!((h.sidelobe_db + 31.5).abs() < 0.5);
        assert!((h.scallop_db - 1.42).abs() < 0.05);
    }

    #[test]
    fn spettrogramma_del_chirp() {
        let fs = 1000.0;
        let x = generate(
            &[Component {
                shape: Shape::Chirp { to: 400.0 },
                freq: 50.0,
                amp: 1.0,
                phase: 0.0,
            }],
            0.0,
            0.0,
            fs,
            4000,
        );
        let s = stft(&x, Window::Hann, 256, 128, 256);
        let peak = |col: &Vec<f64>| {
            col.iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, _)| k as f64 * fs / 256.0)
                .unwrap()
        };
        let first = peak(&s.frames[0]);
        let last = peak(s.frames.last().unwrap());
        assert!(first < 80.0 && last > 360.0, "{first} {last}");
    }
}
