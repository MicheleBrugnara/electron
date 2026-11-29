//! IIR dai prototipi analogici: Butterworth, Chebyshev I e II, ellittici (Cauer).
//!
//! Il percorso classico: il prototipo passa basso analogico con taglio a 1 rad/s, la
//! trasformazione in frequenza (passa basso, alto, banda, elimina banda) sulle frequenze
//! *precompresse* (prewarping) e infine la trasformazione bilineare
//! s = 2 (z − 1)/(z + 1), con periodo di campionamento unitario.

use std::f64::consts::PI;

use crate::cplx::{acos, cos, sin};
use crate::filter::Zpk;
use crate::fir::Response;
use crate::Complex;

/// La famiglia del prototipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Butterworth,
    Chebyshev1,
    Chebyshev2,
    Elliptic,
}

impl Family {
    pub const ALL: [Family; 4] = [
        Family::Butterworth,
        Family::Chebyshev1,
        Family::Chebyshev2,
        Family::Elliptic,
    ];
}

impl std::fmt::Display for Family {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Family::Butterworth => "Butterworth",
            Family::Chebyshev1 => "Chebyshev I",
            Family::Chebyshev2 => "Chebyshev II",
            Family::Elliptic => "Ellittico (Cauer)",
        })
    }
}

/// Le specifiche in frequenza normalizzata: bordi della banda passante e di quella oscura.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub response: Response,
    /// Bordi della banda passante (per le bande, `pass.1` è il secondo bordo).
    pub pass: (f64, f64),
    /// Bordi della banda oscura.
    pub stop: (f64, f64),
    /// Ondulazione massima in banda passante (dB).
    pub ripple: f64,
    /// Attenuazione minima in banda oscura (dB).
    pub atten: f64,
}

/// Le frequenze analogiche equivalenti dopo la precompressione: Ω = 2 tan(π f).
pub fn prewarp(f: f64) -> f64 {
    2.0 * (PI * f).tan()
}

/// Il rapporto di selettività del prototipo passa basso (Ωs/Ωp ≥ 1) e i parametri della
/// trasformazione in frequenza (Ω0, B).
fn mapping(spec: &Spec) -> (f64, f64, f64) {
    let p1 = prewarp(spec.pass.0);
    let p2 = prewarp(spec.pass.1);
    let s1 = prewarp(spec.stop.0);
    let s2 = prewarp(spec.stop.1);
    match spec.response {
        Response::LowPass => (s1 / p1, p1, 0.0),
        Response::HighPass => (p1 / s1, p1, 0.0),
        Response::BandPass => {
            let w0sq = p1 * p2;
            let b = p2 - p1;
            let r = |s: f64| (s * s - w0sq).abs() / (b * s);
            (r(s1).min(r(s2)), w0sq.sqrt(), b)
        }
        Response::BandStop => {
            let w0sq = p1 * p2;
            let b = p2 - p1;
            let r = |s: f64| b * s / (w0sq - s * s).abs();
            (r(s1).min(r(s2)), w0sq.sqrt(), b)
        }
    }
}

fn eps(db: f64) -> f64 {
    (10f64.powf(db / 10.0) - 1.0).sqrt()
}

/// L'ordine minimo che rispetta le specifiche.
pub fn min_order(family: Family, spec: &Spec) -> usize {
    let (r, _, _) = mapping(spec);
    let (ep, es) = (eps(spec.ripple), eps(spec.atten));
    if r <= 1.0 || es <= ep {
        return 1;
    }
    let n = match family {
        Family::Butterworth => (es / ep).ln() / r.ln(),
        Family::Chebyshev1 | Family::Chebyshev2 => (es / ep).acosh() / r.acosh(),
        Family::Elliptic => {
            let k = 1.0 / r;
            let k1 = ep / es;
            let kp = (1.0 - k * k).sqrt();
            let k1p = (1.0 - k1 * k1).sqrt();
            ellipk(k) * ellipk(k1p) / (ellipk(kp) * ellipk(k1))
        }
    };
    (n - 1e-9).ceil().max(1.0) as usize
}

/// Il prototipo passa basso analogico di ordine `n` (taglio della banda passante a 1 rad/s;
/// per Chebyshev II la banda oscura comincia a `r`, il rapporto di selettività).
pub fn prototype(family: Family, n: usize, ripple: f64, atten: f64, r: f64) -> Zpk {
    let n = n.max(1);
    let nf = n as f64;
    match family {
        Family::Butterworth => {
            // −ripple dB a Ω = 1: poli sul cerchio di raggio ε^(−1/n).
            let rad = eps(ripple).powf(-1.0 / nf);
            let poles: Vec<Complex> = (1..=n)
                .map(|k| Complex::polar(rad, PI * (2 * k + n - 1) as f64 / (2.0 * nf)))
                .collect();
            let gain = real_prod(&poles, |p| -p);
            Zpk {
                zeros: Vec::new(),
                poles,
                gain,
            }
        }
        Family::Chebyshev1 => {
            let e = eps(ripple);
            let mu = (1.0 / e).asinh() / nf;
            let poles: Vec<Complex> = (1..=n)
                .map(|k| {
                    let th = PI * (2 * k - 1) as f64 / (2.0 * nf);
                    Complex::new(-mu.sinh() * th.sin(), mu.cosh() * th.cos())
                })
                .collect();
            let mut gain = real_prod(&poles, |p| -p);
            if n % 2 == 0 {
                gain /= (1.0 + e * e).sqrt();
            }
            Zpk {
                zeros: Vec::new(),
                poles,
                gain,
            }
        }
        Family::Chebyshev2 => {
            let e = 1.0 / eps(atten);
            let mu = (1.0 / e).asinh() / nf;
            let mut zeros = Vec::new();
            let mut poles = Vec::new();
            for k in 1..=n {
                let th = PI * (2 * k - 1) as f64 / (2.0 * nf);
                if (2 * k - 1) != n {
                    zeros.push(Complex::new(0.0, r / th.cos()));
                }
                let q = Complex::new(-mu.sinh() * th.sin(), mu.cosh() * th.cos());
                poles.push(q.inv() * r);
            }
            let gain = real_prod(&poles, |p| -p) / real_prod(&zeros, |z| -z);
            Zpk { zeros, poles, gain }
        }
        Family::Elliptic => elliptic(n, ripple, atten),
    }
}

fn real_prod(v: &[Complex], f: impl Fn(Complex) -> Complex) -> f64 {
    v.iter().fold(Complex::ONE, |a, x| a * f(*x)).re
}

// ---- Funzioni ellittiche di Jacobi con le trasformazioni di Landen (Orfanidis) ----

/// I moduli della successione di Landen, fino a che sono trascurabili.
fn landen(k: f64) -> Vec<f64> {
    let mut v = Vec::new();
    let mut k = k;
    if k <= 0.0 || k >= 1.0 {
        return v;
    }
    while k > 1e-15 && v.len() < 20 {
        k = (k / (1.0 + (1.0 - k * k).sqrt())).powi(2);
        v.push(k);
    }
    v
}

/// L'integrale ellittico completo di prima specie K(k).
pub fn ellipk(k: f64) -> f64 {
    if k >= 1.0 {
        return f64::INFINITY;
    }
    PI / 2.0 * landen(k).iter().map(|v| 1.0 + v).product::<f64>()
}

/// cd(uK, k) con u complesso (in unità di K).
fn cde(u: Complex, k: f64) -> Complex {
    let mut w = cos(u * (PI / 2.0));
    for v in landen(k).iter().rev() {
        w = (w * (1.0 + v)) / (Complex::ONE + w * w * *v);
    }
    w
}

/// sn(uK, k) con u complesso.
fn sne(u: Complex, k: f64) -> Complex {
    let mut w = sin(u * (PI / 2.0));
    for v in landen(k).iter().rev() {
        w = (w * (1.0 + v)) / (Complex::ONE + w * w * *v);
    }
    w
}

/// L'inversa di cd: u tale che cd(uK, k) = w.
fn acde(w: Complex, k: f64) -> Complex {
    let v = landen(k);
    let mut w = w;
    let mut prev = k;
    for vn in &v {
        let s = (Complex::ONE - w * w * (prev * prev)).sqrt();
        w = w / (Complex::ONE + s) * (2.0 / (1.0 + vn));
        prev = *vn;
    }
    acos(w) * (2.0 / PI)
}

/// L'inversa di sn.
fn asne(w: Complex, k: f64) -> Complex {
    Complex::ONE - acde(w, k)
}

/// L'equazione del grado: il modulo k di un ellittico di ordine `n` con k₁ = εp/εs.
fn ellipdeg(n: usize, k1: f64) -> f64 {
    let l = n / 2;
    let k1p = (1.0 - k1 * k1).sqrt();
    let mut prod = 1.0;
    for i in 1..=l {
        let ui = (2 * i - 1) as f64 / n as f64;
        prod *= sne(Complex::new(ui, 0.0), k1p).re;
    }
    let kp = k1p.powi(n as i32) * prod.powi(4);
    (1.0 - kp * kp).max(0.0).sqrt()
}

/// Il prototipo ellittico: ondulazione uguale in entrambe le bande.
fn elliptic(n: usize, ripple: f64, atten: f64) -> Zpk {
    let ep = eps(ripple);
    let es = eps(atten);
    let k1 = ep / es;
    let k = ellipdeg(n, k1);
    let l = n / 2;
    let mut zeros = Vec::new();
    let mut poles = Vec::new();
    let v0 = (asne(Complex::new(0.0, 1.0 / ep), k1) * Complex::new(0.0, -1.0 / n as f64)).re;
    for i in 1..=l {
        let ui = (2 * i - 1) as f64 / n as f64;
        let zeta = cde(Complex::new(ui, 0.0), k).re;
        let z = Complex::new(0.0, 1.0 / (k * zeta));
        zeros.push(z);
        zeros.push(z.conj());
        let p = Complex::J * cde(Complex::new(ui, -v0), k);
        let p = Complex::new(-p.re.abs(), p.im);
        poles.push(p);
        poles.push(p.conj());
    }
    if n % 2 == 1 {
        let p0 = Complex::J * sne(Complex::new(0.0, v0), k);
        poles.push(Complex::new(-p0.re.abs(), 0.0));
    }
    let h0 = if n % 2 == 0 {
        1.0 / (1.0 + ep * ep).sqrt()
    } else {
        1.0
    };
    let gain = h0 * real_prod(&poles, |p| -p) / real_prod(&zeros, |z| -z);
    Zpk { zeros, poles, gain }
}

// ---- Trasformazioni in frequenza e bilineare ----

fn lp2lp(z: Zpk, w0: f64) -> Zpk {
    let d = z.poles.len() as i32 - z.zeros.len() as i32;
    Zpk {
        zeros: z.zeros.iter().map(|q| *q * w0).collect(),
        poles: z.poles.iter().map(|p| *p * w0).collect(),
        gain: z.gain * w0.powi(d),
    }
}

fn lp2hp(z: Zpk, w0: f64) -> Zpk {
    let d = z.poles.len() - z.zeros.len();
    let w = Complex::new(w0, 0.0);
    let mut zeros: Vec<Complex> = z.zeros.iter().map(|q| w / *q).collect();
    zeros.extend(std::iter::repeat_n(Complex::ZERO, d));
    let gain = z.gain * real_prod(&z.zeros, |q| -q) / real_prod(&z.poles, |p| -p);
    Zpk {
        zeros,
        poles: z.poles.iter().map(|p| w / *p).collect(),
        gain,
    }
}

fn lp2bp(z: Zpk, w0: f64, bw: f64) -> Zpk {
    let d = z.poles.len() - z.zeros.len();
    let split = |r: &Complex| {
        let a = *r * (bw / 2.0);
        let s = (a * a - Complex::new(w0 * w0, 0.0)).sqrt();
        [a + s, a - s]
    };
    let mut zeros: Vec<Complex> = z.zeros.iter().flat_map(split).collect();
    zeros.extend(std::iter::repeat_n(Complex::ZERO, d));
    Zpk {
        zeros,
        poles: z.poles.iter().flat_map(split).collect(),
        gain: z.gain * bw.powi(d as i32),
    }
}

fn lp2bs(z: Zpk, w0: f64, bw: f64) -> Zpk {
    let d = z.poles.len() - z.zeros.len();
    let split = |r: &Complex| {
        let a = Complex::new(bw / 2.0, 0.0) / *r;
        let s = (a * a - Complex::new(w0 * w0, 0.0)).sqrt();
        [a + s, a - s]
    };
    let mut zeros: Vec<Complex> = z.zeros.iter().flat_map(split).collect();
    for _ in 0..d {
        zeros.push(Complex::new(0.0, w0));
        zeros.push(Complex::new(0.0, -w0));
    }
    let gain = z.gain * real_prod(&z.zeros, |q| -q) / real_prod(&z.poles, |p| -p);
    Zpk {
        zeros,
        poles: z.poles.iter().flat_map(split).collect(),
        gain,
    }
}

/// La trasformazione bilineare con T = 1: z = (2 + s)/(2 − s). Gli zeri all'infinito
/// finiscono in z = −1 (Nyquist).
pub fn bilinear(z: Zpk) -> Zpk {
    let two = Complex::new(2.0, 0.0);
    let map = |s: &Complex| (two + *s) / (two - *s);
    let d = z.poles.len().saturating_sub(z.zeros.len());
    let mut zeros: Vec<Complex> = z.zeros.iter().map(map).collect();
    zeros.extend(std::iter::repeat_n(Complex::new(-1.0, 0.0), d));
    let gain = z.gain * real_prod(&z.zeros, |q| two - q) / real_prod(&z.poles, |p| two - p);
    Zpk {
        zeros,
        poles: z.poles.iter().map(map).collect(),
        gain,
    }
}

/// Progetta un IIR digitale: il prototipo di ordine `order` (il minimo se `None`), la
/// trasformazione in frequenza e la bilineare. Restituisce anche l'ordine del prototipo.
pub fn design(family: Family, spec: &Spec, order: Option<usize>) -> (Zpk, usize) {
    let n = order
        .unwrap_or_else(|| min_order(family, spec))
        .clamp(1, 40);
    let (r, w0, bw) = mapping(spec);
    let proto = prototype(family, n, spec.ripple, spec.atten, r.max(1.0001));
    let analog = match spec.response {
        Response::LowPass => lp2lp(proto, w0),
        Response::HighPass => lp2hp(proto, w0),
        Response::BandPass => lp2bp(proto, w0, bw),
        Response::BandStop => lp2bs(proto, w0, bw),
    };
    let mut digital = bilinear(analog);
    // Pulisce le parti immaginarie minime delle radici reali.
    for r in digital.zeros.iter_mut().chain(digital.poles.iter_mut()) {
        if r.im.abs() < 1e-12 {
            r.im = 0.0;
        }
    }
    (digital, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::db;

    fn lp() -> Spec {
        Spec {
            response: Response::LowPass,
            pass: (0.1, 0.0),
            stop: (0.15, 0.0),
            ripple: 1.0,
            atten: 60.0,
        }
    }

    fn check(family: Family, spec: &Spec) -> usize {
        let (z, n) = design(family, spec, None);
        assert!(z.is_stable(), "{family}: instabile");
        let a = |f: f64| -db(z.response(f).abs());
        let pass: Vec<f64> = match spec.response {
            Response::LowPass => vec![0.0, spec.pass.0 * 0.5, spec.pass.0],
            Response::HighPass => vec![spec.pass.0, 0.4, 0.5],
            Response::BandPass => vec![spec.pass.0, (spec.pass.0 + spec.pass.1) / 2.0, spec.pass.1],
            Response::BandStop => vec![0.0, spec.pass.0, spec.pass.1, 0.5],
        };
        for f in pass {
            assert!(a(f) <= spec.ripple + 0.02, "{family}: {f} attenua {}", a(f));
            assert!(a(f) >= -0.02, "{family}: guadagno {} a {f}", -a(f));
        }
        let stop: Vec<f64> = match spec.response {
            Response::LowPass => vec![spec.stop.0, 0.3, 0.49],
            Response::HighPass => vec![0.01, spec.stop.0],
            Response::BandPass => vec![0.01, spec.stop.0, spec.stop.1, 0.49],
            Response::BandStop => vec![spec.stop.0, (spec.stop.0 + spec.stop.1) / 2.0, spec.stop.1],
        };
        for f in stop {
            assert!(
                a(f) >= spec.atten - 0.05,
                "{family}: {f} attenua solo {}",
                a(f)
            );
        }
        n
    }

    #[test]
    fn ordini_crescenti_con_la_famiglia() {
        let s = lp();
        let b = check(Family::Butterworth, &s);
        let c1 = check(Family::Chebyshev1, &s);
        let c2 = check(Family::Chebyshev2, &s);
        let e = check(Family::Elliptic, &s);
        assert!(b > c1 && c1 > e, "{b} {c1} {e}");
        assert_eq!(c1, c2);
    }

    #[test]
    fn tutte_le_risposte() {
        let specs = [
            Spec {
                response: Response::HighPass,
                pass: (0.2, 0.0),
                stop: (0.12, 0.0),
                ripple: 0.5,
                atten: 50.0,
            },
            Spec {
                response: Response::BandPass,
                pass: (0.1, 0.2),
                stop: (0.06, 0.26),
                ripple: 1.0,
                atten: 40.0,
            },
            Spec {
                response: Response::BandStop,
                pass: (0.1, 0.3),
                stop: (0.15, 0.25),
                ripple: 1.0,
                atten: 40.0,
            },
        ];
        for s in &specs {
            for f in Family::ALL {
                check(f, s);
            }
        }
    }

    #[test]
    fn ellittico_valori_noti() {
        // K(0,5) = 1,685750354812596.
        assert!((ellipk(0.5) - 1.685750354812596).abs() < 1e-12);
        let z = prototype(Family::Elliptic, 4, 1.0, 40.0, 1.5);
        assert_eq!(z.poles.len(), 4);
        assert_eq!(z.zeros.len(), 4);
    }
}
