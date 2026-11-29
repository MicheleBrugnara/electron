//! Un filtro numerico (FIR o IIR) e le sue risposte: in frequenza, ritardo di gruppo,
//! all'impulso e al gradino.

use std::f64::consts::PI;

use crate::cplx::cis;
use crate::roots::poly_roots;
use crate::Complex;

/// Zeri, poli e guadagno: H(z) = k · Π(z − zᵢ) / Π(z − pᵢ).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Zpk {
    pub zeros: Vec<Complex>,
    pub poles: Vec<Complex>,
    pub gain: f64,
}

impl Zpk {
    /// H(e^{j2πf}) alla frequenza normalizzata `f` (cicli per campione).
    pub fn response(&self, f: f64) -> Complex {
        let z = cis(2.0 * PI * f);
        self.eval(z)
    }

    /// H(z) in un punto qualsiasi del piano.
    pub fn eval(&self, z: Complex) -> Complex {
        let mut h = Complex::new(self.gain, 0.0);
        for q in &self.zeros {
            h = h * (z - *q);
        }
        for p in &self.poles {
            h = h / (z - *p);
        }
        h
    }

    /// Il ritardo di gruppo in campioni: τ = Σₚ Re(z/(z−p)) − Σ_z Re(z/(z−q)), su |z| = 1.
    pub fn group_delay(&self, f: f64) -> f64 {
        let z = cis(2.0 * PI * f);
        let term = |r: &Complex| {
            let d = z - *r;
            if d.abs() < 1e-9 {
                0.0
            } else {
                (z / d).re
            }
        };
        self.poles.iter().map(term).sum::<f64>() - self.zeros.iter().map(term).sum::<f64>()
    }

    /// Il raggio del polo più lontano dall'origine: sotto 1 il filtro è stabile.
    pub fn max_pole_radius(&self) -> f64 {
        self.poles.iter().map(|p| p.abs()).fold(0.0, f64::max)
    }

    pub fn is_stable(&self) -> bool {
        self.max_pole_radius() < 1.0 - 1e-12
    }

    /// Aggiunge poli nell'origine finché i poli sono almeno quanti gli zeri: così il
    /// filtro è causale (in z⁻¹ non servono potenze positive di z).
    pub fn causal(mut self) -> Zpk {
        while self.poles.len() < self.zeros.len() {
            self.poles.push(Complex::ZERO);
        }
        self
    }

    /// Divide il guadagno perché il modulo massimo (o quello alla frequenza `f`) valga 1.
    pub fn normalized_peak(mut self) -> Zpk {
        let peak = (0..=512)
            .map(|k| self.response(0.5 * k as f64 / 512.0).abs())
            .fold(0.0, f64::max);
        if peak > 0.0 && peak.is_finite() {
            self.gain /= peak;
        }
        self
    }

    /// Le sezioni del secondo ordine (biquad) in cascata. Ogni coppia di poli coniugati
    /// prende gli zeri più vicini; il guadagno è diviso tra le sezioni.
    pub fn to_sos(&self) -> Vec<Biquad> {
        let pole_groups = groups(&self.poles);
        let mut zero_groups = groups(&self.zeros);
        // I poli più vicini alla circonferenza vanno per ultimi (meno rischio di
        // saturare le sezioni intermedie).
        let mut pole_groups = pole_groups;
        pole_groups.sort_by(|a, b| radius(a).total_cmp(&radius(b)));
        let mut sections = Vec::new();
        for pg in pole_groups.iter().rev() {
            // Lo zero più vicino al polo.
            let zg = if zero_groups.is_empty() {
                Vec::new()
            } else {
                let (i, _) = zero_groups
                    .iter()
                    .enumerate()
                    .map(|(i, zg)| (i, (zg[0] - pg[0]).abs()))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap_or((0, 0.0));
                zero_groups.remove(i)
            };
            sections.push(Biquad {
                b: quad(&zg),
                a: quad(pg),
            });
        }
        sections.reverse();
        // Zeri avanzati (più zeri che poli): sezioni FIR.
        for zg in zero_groups {
            sections.push(Biquad {
                b: quad(&zg),
                a: [1.0, 0.0, 0.0],
            });
        }
        if sections.is_empty() {
            sections.push(Biquad {
                b: [1.0, 0.0, 0.0],
                a: [1.0, 0.0, 0.0],
            });
        }
        // Il guadagno diviso in parti uguali tra le sezioni (il segno nella prima): così
        // nessuna sezione ha coefficienti minuscoli o enormi.
        let n = sections.len() as f64;
        let share = self.gain.abs().powf(1.0 / n);
        for (i, s) in sections.iter_mut().enumerate() {
            let k = if i == 0 {
                share * self.gain.signum()
            } else {
                share
            };
            for c in s.b.iter_mut() {
                *c *= k;
            }
        }
        sections
    }
}

/// Raggruppa le radici in coppie coniugate e in coppie di radici reali.
fn groups(roots: &[Complex]) -> Vec<Vec<Complex>> {
    let mut complex: Vec<Complex> = roots.iter().copied().filter(|r| r.im > 1e-9).collect();
    complex.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
    let mut real: Vec<f64> = roots
        .iter()
        .filter(|r| r.im.abs() <= 1e-9)
        .map(|r| r.re)
        .collect();
    real.sort_by(f64::total_cmp);
    let mut out: Vec<Vec<Complex>> = complex.into_iter().map(|c| vec![c, c.conj()]).collect();
    for pair in real.chunks(2) {
        out.push(pair.iter().map(|r| Complex::new(*r, 0.0)).collect());
    }
    out
}

fn radius(g: &[Complex]) -> f64 {
    g.iter().map(|r| r.abs()).fold(0.0, f64::max)
}

/// (1 − r₁z⁻¹)(1 − r₂z⁻¹) → [1, −(r₁+r₂), r₁r₂].
fn quad(g: &[Complex]) -> [f64; 3] {
    match g {
        [] => [1.0, 0.0, 0.0],
        [r] => [1.0, -r.re, 0.0],
        [r1, r2, ..] => [1.0, -(*r1 + *r2).re, (*r1 * *r2).re],
    }
}

/// Una sezione del secondo ordine: (b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biquad {
    pub b: [f64; 3],
    /// `a[0]` vale sempre 1.
    pub a: [f64; 3],
}

impl Biquad {
    /// Filtra un segnale con la forma diretta II trasposta.
    pub fn run(&self, x: &[f64]) -> Vec<f64> {
        let (mut s1, mut s2) = (0.0, 0.0);
        x.iter()
            .map(|&v| {
                let y = self.b[0] * v + s1;
                s1 = self.b[1] * v - self.a[1] * y + s2;
                s2 = self.b[2] * v - self.a[2] * y;
                y
            })
            .collect()
    }
}

/// Un filtro numerico.
#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    /// I coefficienti h[0..N] di un FIR.
    Fir(Vec<f64>),
    /// Un IIR come zeri, poli e guadagno, con le sezioni biquad già calcolate.
    Iir { zpk: Zpk, sos: Vec<Biquad> },
}

impl Filter {
    pub fn iir(zpk: Zpk) -> Filter {
        let sos = zpk.to_sos();
        Filter::Iir { zpk, sos }
    }

    pub fn is_fir(&self) -> bool {
        matches!(self, Filter::Fir(_))
    }

    /// L'ordine: N − 1 per un FIR di N coefficienti, il numero di poli per un IIR.
    pub fn order(&self) -> usize {
        match self {
            Filter::Fir(h) => h.len().saturating_sub(1),
            Filter::Iir { zpk, .. } => zpk.poles.len().max(zpk.zeros.len()),
        }
    }

    /// Le moltiplicazioni per campione in una realizzazione diretta.
    pub fn multiplies(&self) -> usize {
        match self {
            // Con la simmetria dei coefficienti si potrebbe dimezzare: qui il conto pieno.
            Filter::Fir(h) => h.len(),
            Filter::Iir { sos, .. } => sos.len() * 5,
        }
    }

    pub fn response(&self, f: f64) -> Complex {
        match self {
            Filter::Fir(h) => {
                let w = -2.0 * PI * f;
                h.iter()
                    .enumerate()
                    .fold(Complex::ZERO, |acc, (n, c)| acc + cis(w * n as f64) * *c)
            }
            Filter::Iir { zpk, .. } => zpk.response(f),
        }
    }

    /// Il ritardo di gruppo in campioni.
    pub fn group_delay(&self, f: f64) -> f64 {
        match self {
            Filter::Fir(h) => {
                // τ = Re(Σ n h[n] e^{−jωn} / Σ h[n] e^{−jωn}).
                let w = -2.0 * PI * f;
                let (mut num, mut den) = (Complex::ZERO, Complex::ZERO);
                for (n, c) in h.iter().enumerate() {
                    let e = cis(w * n as f64) * *c;
                    num = num + e * n as f64;
                    den = den + e;
                }
                if den.abs() < 1e-12 {
                    f64::NAN
                } else {
                    (num / den).re
                }
            }
            Filter::Iir { zpk, .. } => zpk.group_delay(f),
        }
    }

    /// Filtra un segnale.
    pub fn run(&self, x: &[f64]) -> Vec<f64> {
        match self {
            Filter::Fir(h) => (0..x.len())
                .map(|n| {
                    h.iter()
                        .enumerate()
                        .take(n + 1)
                        .map(|(k, c)| c * x[n - k])
                        .sum()
                })
                .collect(),
            Filter::Iir { sos, .. } => sos.iter().fold(x.to_vec(), |s, q| q.run(&s)),
        }
    }

    /// I primi `n` campioni della risposta all'impulso.
    pub fn impulse(&self, n: usize) -> Vec<f64> {
        let mut x = vec![0.0; n];
        if n > 0 {
            x[0] = 1.0;
        }
        self.run(&x)
    }

    /// I primi `n` campioni della risposta al gradino.
    pub fn step(&self, n: usize) -> Vec<f64> {
        self.run(&vec![1.0; n])
    }

    /// Zeri e poli nel piano z. Per un FIR gli zeri sono le radici del polinomio dei
    /// coefficienti e i poli stanno tutti nell'origine.
    pub fn zpk(&self) -> Zpk {
        match self {
            Filter::Fir(h) => {
                let zeros = poly_roots(h);
                Zpk {
                    poles: vec![Complex::ZERO; h.len().saturating_sub(1)],
                    gain: h.iter().copied().find(|c| c.abs() > 0.0).unwrap_or(0.0),
                    zeros,
                }
            }
            Filter::Iir { zpk, .. } => zpk.clone(),
        }
    }

    /// Il modulo in dB su `n` + 1 frequenze tra 0 e 0,5.
    pub fn magnitude_db(&self, n: usize) -> Vec<(f64, f64)> {
        (0..=n)
            .map(|k| {
                let f = 0.5 * k as f64 / n as f64;
                (f, db(self.response(f).abs()))
            })
            .collect()
    }
}

/// 20 log₁₀ |h|, con un pavimento a −300 dB.
pub fn db(v: f64) -> f64 {
    20.0 * v.max(1e-15).log10()
}

/// Il polinomio con le radici date, a potenze decrescenti: Π(z − rᵢ).
pub fn poly_from_roots(roots: &[Complex]) -> Vec<Complex> {
    let mut c = vec![Complex::ONE];
    for r in roots {
        let mut next = vec![Complex::ZERO; c.len() + 1];
        for (i, v) in c.iter().enumerate() {
            next[i] = next[i] + *v;
            next[i + 1] = next[i + 1] - *v * *r;
        }
        c = next;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biquad_come_zpk() {
        let zpk = Zpk {
            zeros: vec![Complex::new(-1.0, 0.0), Complex::new(-1.0, 0.0)],
            poles: vec![Complex::polar(0.9, 0.6), Complex::polar(0.9, -0.6)],
            gain: 0.05,
        };
        let f = Filter::iir(zpk.clone());
        // La risposta all'impulso, trasformata, deve dare la stessa H a una frequenza.
        let h = f.impulse(400);
        let fr = 0.07;
        let dft = h.iter().enumerate().fold(Complex::ZERO, |a, (n, v)| {
            a + cis(-2.0 * PI * fr * n as f64) * *v
        });
        assert!((dft - zpk.response(fr)).abs() < 1e-9);
    }

    #[test]
    fn ritardo_di_gruppo_fir_simmetrico() {
        let f = Filter::Fir(vec![0.1, 0.2, 0.4, 0.2, 0.1]);
        assert!((f.group_delay(0.05) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn polinomio_da_radici() {
        let p = poly_from_roots(&[Complex::new(1.0, 0.0), Complex::new(2.0, 0.0)]);
        let re: Vec<f64> = p.iter().map(|c| c.re).collect();
        assert_eq!(re, vec![1.0, -3.0, 2.0]);
    }
}
