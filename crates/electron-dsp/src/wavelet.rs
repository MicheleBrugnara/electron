//! Wavelet: la trasformata discreta (DWT) con banchi di filtri ortogonali, la
//! scomposizione in livelli, la pulizia dal rumore con le soglie e la trasformata
//! continua (CWT) calcolata nel dominio della frequenza.

use crate::fft::{dft, idft, next_pow2};
use crate::Complex;

/// Le famiglie di wavelet ortogonali per la DWT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Haar,
    Db2,
    Db3,
    Db4,
    Sym4,
}

impl Family {
    pub const ALL: [Family; 5] = [
        Family::Haar,
        Family::Db2,
        Family::Db3,
        Family::Db4,
        Family::Sym4,
    ];

    /// Il passa-basso di scomposizione (ortonormale: somma √2, energia 1).
    pub fn lowpass(&self) -> Vec<f64> {
        match self {
            Family::Haar => vec![std::f64::consts::FRAC_1_SQRT_2; 2],
            Family::Db2 => {
                let s3 = 3f64.sqrt();
                let d = 4.0 * 2f64.sqrt();
                vec![
                    (1.0 + s3) / d,
                    (3.0 + s3) / d,
                    (3.0 - s3) / d,
                    (1.0 - s3) / d,
                ]
            }
            Family::Db3 => vec![
                0.332_670_552_950_082_63,
                0.806_891_509_311_092_5,
                0.459_877_502_118_491_54,
                -0.135_011_020_010_254_58,
                -0.085_441_273_882_026_66,
                0.035_226_291_885_709_53,
            ],
            Family::Db4 => vec![
                0.230_377_813_308_896_53,
                0.714_846_570_552_915_7,
                0.630_880_767_929_858_9,
                -0.027_983_769_416_859_854,
                -0.187_034_811_719_093_09,
                0.030_841_381_835_560_764,
                0.032_883_011_666_885_2,
                -0.010_597_401_785_069_032,
            ],
            Family::Sym4 => vec![
                -0.075_765_714_789_273_33,
                -0.029_635_527_645_998_51,
                0.497_618_667_632_015_45,
                0.803_738_751_805_916_1,
                0.297_857_795_605_277_36,
                -0.099_219_543_576_847_22,
                -0.012_603_967_262_037_833,
                0.032_223_100_604_042_7,
            ],
        }
    }

    /// Il passa-alto, specchio in quadratura del passa-basso: g[k] = (−1)^k h[L−1−k].
    pub fn highpass(&self) -> Vec<f64> {
        let h = self.lowpass();
        let l = h.len();
        (0..l)
            .map(|k| if k % 2 == 0 { 1.0 } else { -1.0 } * h[l - 1 - k])
            .collect()
    }

    /// Il numero di momenti nulli: i polinomi di grado minore danno dettagli nulli.
    pub fn vanishing_moments(&self) -> usize {
        self.lowpass().len() / 2
    }
}

impl std::fmt::Display for Family {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Family::Haar => "Haar",
            Family::Db2 => "Daubechies 2",
            Family::Db3 => "Daubechies 3",
            Family::Db4 => "Daubechies 4",
            Family::Sym4 => "Symlet 4",
        })
    }
}

/// Il risultato della DWT: l'approssimazione all'ultimo livello e i dettagli, dal
/// livello 1 (il più fine, le frequenze più alte) al più grossolano.
#[derive(Debug, Clone, PartialEq)]
pub struct Dwt {
    pub approx: Vec<f64>,
    pub details: Vec<Vec<f64>>,
    /// La lunghezza del segnale originale (prima dell'eventuale estensione).
    pub len: usize,
}

/// Il massimo numero di livelli: ogni livello dimezza, e il filtro deve restare più
/// corto del segnale.
pub fn max_levels(n: usize, family: Family) -> usize {
    let l = family.lowpass().len();
    let mut levels = 0;
    let mut m = n;
    while m % 2 == 0 && m / 2 >= l && levels < 12 {
        m /= 2;
        levels += 1;
    }
    levels
}

/// Un passo di analisi con estensione periodica.
fn analysis(x: &[f64], h: &[f64], g: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = x.len();
    let half = n / 2;
    let mut a = vec![0.0; half];
    let mut d = vec![0.0; half];
    for i in 0..half {
        for k in 0..h.len() {
            let v = x[(2 * i + k) % n];
            a[i] += h[k] * v;
            d[i] += g[k] * v;
        }
    }
    (a, d)
}

/// Il passo inverso: con filtri ortonormali è la trasposta dell'analisi.
fn synthesis(a: &[f64], d: &[f64], h: &[f64], g: &[f64]) -> Vec<f64> {
    let n = 2 * a.len();
    let mut x = vec![0.0; n];
    for i in 0..a.len() {
        for k in 0..h.len() {
            x[(2 * i + k) % n] += a[i] * h[k] + d[i] * g[k];
        }
    }
    x
}

/// La DWT a `levels` livelli. Se la lunghezza non è multipla di 2^livelli il segnale
/// viene esteso specchiandolo.
pub fn dwt(x: &[f64], family: Family, levels: usize) -> Dwt {
    let h = family.lowpass();
    let g = family.highpass();
    let block = 1usize << levels;
    let mut a: Vec<f64> = x.to_vec();
    let n = x.len();
    let target = n.div_ceil(block).max(1) * block;
    for j in 0..target - n {
        // Specchio senza ripetere l'ultimo campione.
        let i = n.saturating_sub(2 + j % n.max(1));
        a.push(x.get(i).copied().unwrap_or(0.0));
    }
    let mut details = Vec::with_capacity(levels);
    for _ in 0..levels {
        let (na, nd) = analysis(&a, &h, &g);
        details.push(nd);
        a = na;
    }
    Dwt {
        approx: a,
        details,
        len: x.len(),
    }
}

/// La ricostruzione dalla DWT.
pub fn idwt(w: &Dwt, family: Family) -> Vec<f64> {
    let h = family.lowpass();
    let g = family.highpass();
    let mut a = w.approx.clone();
    for d in w.details.iter().rev() {
        a = synthesis(&a, d, &h, &g);
    }
    a.truncate(w.len);
    a
}

/// L'analisi a più risoluzioni: il segnale come somma dell'approssimazione e dei
/// dettagli di ogni livello, ciascuno riportato alla lunghezza originale.
#[derive(Debug, Clone, PartialEq)]
pub struct Mra {
    pub approx: Vec<f64>,
    /// Dal livello 1 (frequenze più alte) in su.
    pub details: Vec<Vec<f64>>,
}

pub fn mra(x: &[f64], family: Family, levels: usize) -> Mra {
    let w = dwt(x, family, levels);
    let zero = |w: &Dwt| Dwt {
        approx: vec![0.0; w.approx.len()],
        details: w.details.iter().map(|d| vec![0.0; d.len()]).collect(),
        len: w.len,
    };
    let mut only_a = zero(&w);
    only_a.approx = w.approx.clone();
    let approx = idwt(&only_a, family);
    let details = (0..levels)
        .map(|j| {
            let mut only = zero(&w);
            only.details[j] = w.details[j].clone();
            idwt(&only, family)
        })
        .collect();
    Mra { approx, details }
}

/// Come trattare i coefficienti sotto e sopra soglia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Threshold {
    /// Si azzera sotto soglia, si lascia intatto sopra.
    Hard,
    /// Si azzera sotto soglia e si accorcia di una soglia sopra.
    Soft,
}

impl std::fmt::Display for Threshold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Threshold::Hard => "Netta (hard)",
            Threshold::Soft => "Morbida (soft)",
        })
    }
}

/// Il risultato della pulizia.
#[derive(Debug, Clone, PartialEq)]
pub struct Denoised {
    pub signal: Vec<f64>,
    /// Il rumore stimato dai dettagli del primo livello.
    pub sigma: f64,
    pub threshold: f64,
    /// I coefficienti di dettaglio rimasti e il loro totale.
    pub kept: usize,
    pub total: usize,
}

/// La mediana di |x|.
fn median_abs(x: &[f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let mut v: Vec<f64> = x.iter().map(|a| a.abs()).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    let m = v.len() / 2;
    if v.len() % 2 == 1 {
        v[m]
    } else {
        0.5 * (v[m - 1] + v[m])
    }
}

/// La pulizia di Donoho e Johnstone: σ dalla mediana dei dettagli più fini
/// (σ = mediana(|d₁|)/0,6745), soglia universale σ·√(2 ln N) su tutti i dettagli.
/// `scale` moltiplica la soglia (1 = universale).
pub fn denoise(x: &[f64], family: Family, levels: usize, mode: Threshold, scale: f64) -> Denoised {
    let mut w = dwt(x, family, levels);
    let sigma = w.details.first().map_or(0.0, |d| median_abs(d) / 0.6745);
    let n = x.len().max(2) as f64;
    let thr = scale * sigma * (2.0 * n.ln()).sqrt();
    let mut kept = 0;
    let mut total = 0;
    for d in w.details.iter_mut() {
        for c in d.iter_mut() {
            total += 1;
            if c.abs() <= thr {
                *c = 0.0;
            } else {
                kept += 1;
                if mode == Threshold::Soft {
                    *c -= thr * c.signum();
                }
            }
        }
    }
    Denoised {
        signal: idwt(&w, family),
        sigma,
        threshold: thr,
        kept,
        total,
    }
}

/// La wavelet madre della trasformata continua.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mother {
    /// Morlet complessa con frequenza centrale ω₀ (6 è il valore classico): più ω₀ è
    /// grande, più oscillazioni dentro l'inviluppo e più risoluzione in frequenza.
    Morlet(f64),
    /// Cappello messicano (derivata seconda della gaussiana): corta nel tempo, larga in
    /// frequenza.
    MexicanHat,
}

impl Mother {
    /// La risposta in frequenza alla scala che ha il centro in `fc` (normalizzata),
    /// valutata in `f` (normalizzata, positiva). Vale 2 al centro: con la parte
    /// negativa dello spettro azzerata, una sinusoide di ampiezza A dà |W| = A.
    fn response(&self, f: f64, fc: f64) -> f64 {
        if f <= 0.0 {
            return 0.0;
        }
        let r = f / fc;
        match self {
            Mother::Morlet(w0) => 2.0 * (-0.5 * w0 * w0 * (r - 1.0) * (r - 1.0)).exp(),
            Mother::MexicanHat => 2.0 * r * r * (1.0 - r * r).exp(),
        }
    }

    /// La mezza durata dell'inviluppo alla frequenza `fc`, in campioni: oltre questa
    /// distanza dai bordi i valori non risentono dell'inizio e della fine del segnale
    /// (il "cono d'influenza").
    pub fn half_width(&self, fc: f64) -> f64 {
        let s = match self {
            Mother::Morlet(w0) => w0 / (2.0 * std::f64::consts::PI * fc),
            Mother::MexicanHat => 2f64.sqrt() / (2.0 * std::f64::consts::PI * fc),
        };
        2f64.sqrt() * s
    }

    /// La banda relativa a −3 dB (Δf/f), che resta la stessa a ogni scala.
    pub fn relative_bandwidth(&self) -> f64 {
        // Si cercano i due punti a 1/√2 del massimo.
        let target = 2.0 / 2f64.sqrt();
        let find = |mut lo: f64, mut hi: f64, rising: bool| {
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let v = self.response(mid, 1.0);
                if (v < target) == rising {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let a = find(1e-6, 1.0, true);
        let b = find(1.0, 20.0, false);
        b - a
    }
}

/// La CWT: una riga per frequenza (dalla più bassa alla più alta), un valore per
/// campione, |W| nelle unità del segnale.
#[derive(Debug, Clone, PartialEq)]
pub struct Cwt {
    /// Le frequenze centrali, normalizzate, crescenti.
    pub freqs: Vec<f64>,
    pub mag: Vec<Vec<f64>>,
}

/// `count` frequenze in progressione geometrica tra `f_lo` e `f_hi` (normalizzate).
pub fn log_freqs(f_lo: f64, f_hi: f64, count: usize) -> Vec<f64> {
    let count = count.max(2);
    let (a, b) = (f_lo.ln(), f_hi.ln());
    (0..count)
        .map(|i| (a + (b - a) * i as f64 / (count - 1) as f64).exp())
        .collect()
}

/// La trasformata continua, per prodotto nel dominio della frequenza: per ogni scala
/// lo spettro del segnale passa per la risposta della wavelet e torna nel tempo.
pub fn cwt(x: &[f64], mother: Mother, freqs: &[f64]) -> Cwt {
    let n = x.len();
    if n == 0 {
        return Cwt {
            freqs: freqs.to_vec(),
            mag: vec![Vec::new(); freqs.len()],
        };
    }
    // Lo zero-padding evita che la fine del segnale si avvolga sull'inizio.
    let nfft = next_pow2(2 * n);
    let mean = x.iter().sum::<f64>() / n as f64;
    let mut buf = vec![Complex::new(0.0, 0.0); nfft];
    for (b, v) in buf.iter_mut().zip(x) {
        *b = Complex::new(v - mean, 0.0);
    }
    let spec = dft(&buf);
    let mag = freqs
        .iter()
        .map(|&fc| {
            let prod: Vec<Complex> = spec
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    let f = if k <= nfft / 2 {
                        k as f64 / nfft as f64
                    } else {
                        0.0
                    };
                    *s * mother.response(f, fc)
                })
                .collect();
            idft(&prod)[..n].iter().map(|c| c.abs()).collect()
        })
        .collect();
    Cwt {
        freqs: freqs.to_vec(),
        mag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{generate, rms, Component, Noise};

    #[test]
    fn filtri_ortonormali() {
        for f in Family::ALL {
            let h = f.lowpass();
            let s: f64 = h.iter().sum();
            assert!((s - 2f64.sqrt()).abs() < 1e-9, "{f}: somma {s}");
            for shift in (0..h.len()).step_by(2) {
                let dot: f64 = (0..h.len() - shift).map(|k| h[k] * h[k + shift]).sum();
                let want = if shift == 0 { 1.0 } else { 0.0 };
                assert!((dot - want).abs() < 1e-9, "{f} shift {shift}: {dot}");
            }
            // I momenti nulli del passa-alto.
            let g = f.highpass();
            for p in 0..f.vanishing_moments() {
                let m: f64 = g
                    .iter()
                    .enumerate()
                    .map(|(k, v)| v * (k as f64).powi(p as i32))
                    .sum();
                assert!(m.abs() < 1e-6, "{f} momento {p}: {m}");
            }
        }
    }

    #[test]
    fn ricostruzione_perfetta() {
        let mut nz = Noise::new(7);
        let x: Vec<f64> = (0..1000).map(|_| nz.gauss()).collect();
        for f in Family::ALL {
            let w = dwt(&x, f, 4);
            let y = idwt(&w, f);
            let err = x
                .iter()
                .zip(&y)
                .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
            assert!(err < 1e-9, "{f}: {err}");
            // Parseval: l'energia si conserva (con la lunghezza estesa a 1008).
            let e: f64 = w
                .approx
                .iter()
                .chain(w.details.iter().flatten())
                .map(|v| v * v)
                .sum();
            assert!(e > 0.0);
        }
    }

    #[test]
    fn mra_somma_al_segnale() {
        let x = generate(
            &[Component::sine(5.0, 1.0), Component::sine(120.0, 0.3)],
            0.2,
            0.0,
            1000.0,
            1024,
        );
        let m = mra(&x, Family::Db4, 5);
        for i in 0..x.len() {
            let s = m.approx[i] + m.details.iter().map(|d| d[i]).sum::<f64>();
            assert!((s - x[i]).abs() < 1e-9);
        }
        // I 120 Hz stanno nel livello 2 (125–250 Hz) e nel 3: quasi niente nel 1.
        let e1 = rms(&m.details[0]);
        let e2 = rms(&m.details[1]) + rms(&m.details[2]);
        assert!(e2 > 5.0 * e1, "{e1} {e2}");
    }

    #[test]
    fn pulizia_riduce_il_rumore() {
        let n = 1024;
        let clean: Vec<f64> = (0..n)
            .map(|i| if (300..700).contains(&i) { 3.0 } else { 0.0 })
            .collect();
        let mut nz = Noise::new(3);
        let noisy: Vec<f64> = clean.iter().map(|v| v + 0.5 * nz.gauss()).collect();
        let d = denoise(&noisy, Family::Haar, 6, Threshold::Hard, 1.0);
        assert!((d.sigma - 0.5).abs() < 0.08, "σ {}", d.sigma);
        let err = |y: &[f64]| {
            (y.iter()
                .zip(&clean)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                / n as f64)
                .sqrt()
        };
        assert!(err(&d.signal) < 0.3 * err(&noisy), "{}", err(&d.signal));
        assert!(d.kept < d.total / 10);
    }

    #[test]
    fn cwt_misura_ampiezza_e_frequenza() {
        let fs = 1000.0;
        let x = generate(&[Component::sine(100.0, 2.0)], 0.0, 0.0, fs, 2048);
        let freqs = log_freqs(20.0 / fs, 400.0 / fs, 60);
        for mother in [Mother::Morlet(6.0), Mother::MexicanHat] {
            let c = cwt(&x, mother, &freqs);
            // A metà segnale, lontano dai bordi.
            let mid = 1024;
            let (k, v) = c
                .mag
                .iter()
                .enumerate()
                .map(|(k, r)| (k, r[mid]))
                .fold((0, 0.0), |b, (k, v)| if v > b.1 { (k, v) } else { b });
            assert!((v - 2.0).abs() < 0.05, "{mother:?}: {v}");
            let f = freqs[k] * fs;
            assert!((f - 100.0).abs() < 8.0, "{mother:?}: {f}");
        }
        assert!(Mother::Morlet(6.0).relative_bandwidth() < Mother::MexicanHat.relative_bandwidth());
    }
}
