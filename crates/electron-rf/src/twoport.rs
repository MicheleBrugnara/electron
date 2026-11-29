//! Un doppio bipolo descritto dai parametri S, come un transistor RF in un datasheet: la
//! stabilità, il guadagno, i cerchi da disegnare sulla carta di Smith e la cifra di rumore.
//!
//! Le formule sono quelle classiche dei libri di progetto di amplificatori a microonde
//! (Gonzalez, Pozar). I Γ sono riferiti alla stessa impedenza `Z0` dei parametri S.

use crate::Complex;

/// I quattro parametri S a una frequenza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SParams {
    pub s11: Complex,
    pub s12: Complex,
    pub s21: Complex,
    pub s22: Complex,
}

/// I parametri di rumore a una frequenza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Noise {
    /// Cifra di rumore minima, in dB.
    pub nf_min_db: f64,
    /// Il Γ della sorgente che dà il rumore minimo.
    pub gamma_opt: Complex,
    /// Resistenza equivalente di rumore normalizzata a Z0.
    pub rn: f64,
}

/// Un cerchio nel piano di Γ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub center: Complex,
    pub radius: f64,
}

impl Circle {
    pub fn contains(&self, g: Complex) -> bool {
        (g - self.center).abs() < self.radius
    }
}

/// Il cerchio di stabilità e da che parte sta la zona stabile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityCircle {
    pub circle: Circle,
    /// Vero se i punti stabili sono quelli *dentro* il cerchio.
    pub stable_inside: bool,
}

impl StabilityCircle {
    /// Vero se il Γ dato non fa oscillare l'amplificatore.
    pub fn is_stable(&self, g: Complex) -> bool {
        self.circle.contains(g) == self.stable_inside
    }
}

/// Decibel di un rapporto di potenze.
pub fn db(p: f64) -> f64 {
    10.0 * p.max(1e-30).log10()
}

fn sq(z: Complex) -> f64 {
    z.norm_sqr()
}

impl SParams {
    /// Δ = S11·S22 − S12·S21.
    pub fn delta(&self) -> Complex {
        self.s11 * self.s22 - self.s12 * self.s21
    }

    /// Il fattore di Rollett K. Con K > 1 e |Δ| < 1 l'amplificatore è stabile con
    /// qualsiasi sorgente e carico passivi.
    pub fn k(&self) -> f64 {
        let d = self.delta();
        (1.0 - sq(self.s11) - sq(self.s22) + sq(d)) / (2.0 * (self.s12 * self.s21).abs())
    }

    /// Il criterio μ di Edwards e Sinsky: μ > 1 basta da solo per la stabilità
    /// incondizionata, e più è grande più si è lontani dall'oscillazione.
    pub fn mu(&self) -> f64 {
        let d = self.delta();
        (1.0 - sq(self.s11))
            / ((self.s22 - d * self.s11.conj()).abs() + (self.s12 * self.s21).abs())
    }

    pub fn unconditionally_stable(&self) -> bool {
        self.mu() > 1.0
    }

    /// Γ d'ingresso con il carico ΓL.
    pub fn gamma_in(&self, gl: Complex) -> Complex {
        self.s11 + self.s12 * self.s21 * gl / (Complex::ONE - self.s22 * gl)
    }

    /// Γ d'uscita con la sorgente Γs.
    pub fn gamma_out(&self, gs: Complex) -> Complex {
        self.s22 + self.s12 * self.s21 * gs / (Complex::ONE - self.s11 * gs)
    }

    /// Guadagno di trasduttore (rapporto di potenze): quanta potenza arriva al carico
    /// rispetto a quella disponibile dalla sorgente.
    pub fn transducer_gain(&self, gs: Complex, gl: Complex) -> f64 {
        let num = sq(self.s21) * (1.0 - sq(gs)) * (1.0 - sq(gl));
        let den = (Complex::ONE - self.s11 * gs) * (Complex::ONE - self.s22 * gl)
            - self.s12 * self.s21 * gs * gl;
        num / sq(den)
    }

    /// Guadagno disponibile con la sorgente Γs (uscita adattata in modo coniugato).
    pub fn available_gain(&self, gs: Complex) -> f64 {
        sq(self.s21) * (1.0 - sq(gs))
            / (sq(Complex::ONE - self.s11 * gs) * (1.0 - sq(self.gamma_out(gs))))
    }

    /// Guadagno massimo disponibile (MAG) se K > 1, altrimenti il guadagno massimo stabile
    /// (MSG, |S21/S12|). Il secondo valore dice quale dei due è.
    pub fn max_gain(&self) -> (f64, bool) {
        let k = self.k();
        let msg = self.s21.abs() / self.s12.abs();
        if k > 1.0 {
            (msg * (k - (k * k - 1.0).sqrt()), true)
        } else {
            (msg, false)
        }
    }

    /// I Γs e ΓL dell'adattamento coniugato simultaneo, che danno il MAG. Esistono solo se
    /// l'amplificatore è incondizionatamente stabile.
    pub fn simultaneous_match(&self) -> Option<(Complex, Complex)> {
        if self.k() <= 1.0 {
            return None;
        }
        let d = self.delta();
        let solve = |b: f64, c: Complex| {
            let root = (b * b - 4.0 * sq(c)).max(0.0).sqrt();
            let g1 = Complex::from(b - root) / (c * 2.0);
            let g2 = Complex::from(b + root) / (c * 2.0);
            if g1.abs() < 1.0 {
                g1
            } else {
                g2
            }
        };
        let b1 = 1.0 + sq(self.s11) - sq(self.s22) - sq(d);
        let b2 = 1.0 + sq(self.s22) - sq(self.s11) - sq(d);
        let c1 = self.s11 - d * self.s22.conj();
        let c2 = self.s22 - d * self.s11.conj();
        Some((solve(b1, c1), solve(b2, c2)))
    }

    /// Il cerchio di stabilità nel piano della sorgente (Γs).
    pub fn input_stability(&self) -> StabilityCircle {
        let d = self.delta();
        let den = sq(self.s11) - sq(d);
        let center = (self.s11 - d * self.s22.conj()).conj() * (1.0 / den);
        let radius = ((self.s12 * self.s21).abs() / den).abs();
        let circle = Circle { center, radius };
        // Γs = 0 dà |Γout| = |S22|: se è < 1 il centro della carta è stabile.
        let origin_stable = self.s22.abs() < 1.0;
        StabilityCircle {
            circle,
            stable_inside: circle.contains(Complex::ZERO) == origin_stable,
        }
    }

    /// Il cerchio di stabilità nel piano del carico (ΓL).
    pub fn output_stability(&self) -> StabilityCircle {
        let d = self.delta();
        let den = sq(self.s22) - sq(d);
        let center = (self.s22 - d * self.s11.conj()).conj() * (1.0 / den);
        let radius = ((self.s12 * self.s21).abs() / den).abs();
        let circle = Circle { center, radius };
        let origin_stable = self.s11.abs() < 1.0;
        StabilityCircle {
            circle,
            stable_inside: circle.contains(Complex::ZERO) == origin_stable,
        }
    }

    /// I Γs con guadagno disponibile `ga` (rapporto di potenze). `None` se il guadagno
    /// non si può raggiungere.
    pub fn available_gain_circle(&self, ga: f64) -> Option<Circle> {
        let d = self.delta();
        let g = ga / sq(self.s21);
        let c1 = self.s11 - d * self.s22.conj();
        let den = 1.0 + g * (sq(self.s11) - sq(d));
        let p = (self.s12 * self.s21).abs();
        let rad2 = 1.0 - 2.0 * self.k() * p * g + p * p * g * g;
        (rad2 >= 0.0).then(|| Circle {
            center: c1.conj() * (g / den),
            radius: rad2.sqrt() / den.abs(),
        })
    }

    /// I ΓL con guadagno operativo `gp` (rapporto di potenze).
    pub fn power_gain_circle(&self, gp: f64) -> Option<Circle> {
        let d = self.delta();
        let g = gp / sq(self.s21);
        let c2 = self.s22 - d * self.s11.conj();
        let den = 1.0 + g * (sq(self.s22) - sq(d));
        let p = (self.s12 * self.s21).abs();
        let rad2 = 1.0 - 2.0 * self.k() * p * g + p * p * g * g;
        (rad2 >= 0.0).then(|| Circle {
            center: c2.conj() * (g / den),
            radius: rad2.sqrt() / den.abs(),
        })
    }
}

impl Noise {
    /// Cifra di rumore (dB) con la sorgente Γs.
    pub fn figure_db(&self, gs: Complex) -> f64 {
        let fmin = 10f64.powf(self.nf_min_db / 10.0);
        let f = fmin
            + 4.0 * self.rn * sq(gs - self.gamma_opt)
                / ((1.0 - sq(gs)) * sq(Complex::ONE + self.gamma_opt));
        db(f)
    }

    /// I Γs con cifra di rumore `nf_db`.
    pub fn circle(&self, nf_db: f64) -> Option<Circle> {
        if nf_db < self.nf_min_db {
            return None;
        }
        let f = 10f64.powf(nf_db / 10.0);
        let fmin = 10f64.powf(self.nf_min_db / 10.0);
        let n = (f - fmin) * sq(Complex::ONE + self.gamma_opt) / (4.0 * self.rn);
        Some(Circle {
            center: self.gamma_opt * (1.0 / (n + 1.0)),
            radius: (n * (n + 1.0 - sq(self.gamma_opt))).max(0.0).sqrt() / (n + 1.0),
        })
    }
}

/// Le misure di un doppio bipolo in frequenza, come in un file Touchstone .s2p.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TwoPortData {
    /// Frequenze (Hz) e parametri S, in ordine crescente.
    pub s: Vec<(f64, SParams)>,
    /// Frequenze (Hz) e parametri di rumore, se ci sono.
    pub noise: Vec<(f64, Noise)>,
    /// Impedenza di riferimento (Ω).
    pub z0: f64,
}

fn lerp(a: Complex, b: Complex, t: f64) -> Complex {
    a + (b - a) * t
}

/// Trova i due campioni attorno a `f` e la posizione tra loro.
fn bracket<T>(v: &[(f64, T)], f: f64) -> Option<(usize, usize, f64)> {
    match v.len() {
        0 => None,
        1 => Some((0, 0, 0.0)),
        n => {
            if f <= v[0].0 {
                return Some((0, 0, 0.0));
            }
            if f >= v[n - 1].0 {
                return Some((n - 1, n - 1, 0.0));
            }
            let i = v.iter().position(|(x, _)| *x > f)?;
            let (f0, f1) = (v[i - 1].0, v[i].0);
            Some((i - 1, i, (f - f0) / (f1 - f0)))
        }
    }
}

impl TwoPortData {
    /// I parametri S a `f`, interpolati linearmente (in parte reale e immaginaria) e
    /// tenuti costanti fuori dall'intervallo misurato.
    pub fn s_at(&self, f: f64) -> Option<SParams> {
        let (i, j, t) = bracket(&self.s, f)?;
        let (a, b) = (self.s[i].1, self.s[j].1);
        Some(SParams {
            s11: lerp(a.s11, b.s11, t),
            s12: lerp(a.s12, b.s12, t),
            s21: lerp(a.s21, b.s21, t),
            s22: lerp(a.s22, b.s22, t),
        })
    }

    /// I parametri di rumore a `f`, se il file li ha.
    pub fn noise_at(&self, f: f64) -> Option<Noise> {
        let (i, j, t) = bracket(&self.noise, f)?;
        let (a, b) = (self.noise[i].1, self.noise[j].1);
        Some(Noise {
            nf_min_db: a.nf_min_db + (b.nf_min_db - a.nf_min_db) * t,
            gamma_opt: lerp(a.gamma_opt, b.gamma_opt, t),
            rn: a.rn + (b.rn - a.rn) * t,
        })
    }

    /// L'intervallo di frequenze misurato.
    pub fn span(&self) -> Option<(f64, f64)> {
        Some((self.s.first()?.0, self.s.last()?.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polar_deg(m: f64, deg: f64) -> Complex {
        Complex::polar(m, deg.to_radians())
    }

    /// L'esempio 11.3 di Pozar (GaAs FET a 4 GHz): K = 1,056 (incondizionatamente stabile)
    /// e Γs = 0,872∠123°, ΓL = 0,876∠61° per il MAG di 16,7 dB.
    fn pozar() -> SParams {
        SParams {
            s11: polar_deg(0.72, -116.0),
            s21: polar_deg(2.60, 76.0),
            s12: polar_deg(0.03, 57.0),
            s22: polar_deg(0.73, -54.0),
        }
    }

    #[test]
    fn stabilita_e_adattamento_coniugato() {
        let s = pozar();
        assert!((s.k() - 1.195).abs() < 0.01, "K = {}", s.k());
        assert!(s.delta().abs() < 1.0);
        assert!(s.unconditionally_stable());
        let (gs, gl) = s.simultaneous_match().expect("K > 1");
        assert!((gs.abs() - 0.872).abs() < 0.005, "|Γs| = {}", gs.abs());
        assert!((gs.arg().to_degrees() - 123.0).abs() < 1.0);
        assert!((gl.abs() - 0.876).abs() < 0.005);
        assert!((gl.arg().to_degrees() - 61.0).abs() < 1.0);
        // Con l'adattamento coniugato il guadagno di trasduttore è il MAG.
        let (mag, is_mag) = s.max_gain();
        assert!(is_mag);
        assert!((db(s.transducer_gain(gs, gl)) - db(mag)).abs() < 1e-6);
        assert!((db(mag) - 16.7).abs() < 0.1, "MAG = {} dB", db(mag));
        // E le porte sono adattate: Γin = Γs*, Γout = ΓL*.
        assert!((s.gamma_in(gl) - gs.conj()).abs() < 1e-9);
        assert!((s.gamma_out(gs) - gl.conj()).abs() < 1e-9);
    }

    #[test]
    fn cerchi_di_guadagno_e_rumore() {
        let s = pozar();
        // Sul cerchio del guadagno disponibile G il guadagno disponibile vale G.
        let ga = 10f64.powf(14.0 / 10.0);
        let c = s.available_gain_circle(ga).expect("raggiungibile");
        for k in 0..8 {
            let g = c.center + Complex::polar(c.radius, k as f64 * 0.7);
            if g.abs() < 1.0 {
                assert!((db(s.available_gain(g)) - 14.0).abs() < 1e-6);
            }
        }
        let n = Noise {
            nf_min_db: 1.6,
            gamma_opt: polar_deg(0.62, 100.0),
            rn: 0.2,
        };
        assert!((n.figure_db(n.gamma_opt) - 1.6).abs() < 1e-12);
        let c = n.circle(2.0).unwrap();
        for k in 0..8 {
            let g = c.center + Complex::polar(c.radius, k as f64 * 0.8);
            assert!((n.figure_db(g) - 2.0).abs() < 1e-9);
        }
    }

    #[test]
    fn cerchi_di_stabilita() {
        // Un transistor potenzialmente instabile (Pozar, esempio 11.2): K < 1.
        let s = SParams {
            s11: polar_deg(0.869, -159.0),
            s21: polar_deg(4.250, 61.0),
            s12: polar_deg(0.031, -9.0),
            s22: polar_deg(0.507, -117.0),
        };
        assert!(s.k() < 1.0);
        let out = s.output_stability();
        let inp = s.input_stability();
        // Sul cerchio d'uscita |Γin| = 1, su quello d'ingresso |Γout| = 1.
        for k in 0..12 {
            let a = k as f64 * 0.5;
            let gl = out.circle.center + Complex::polar(out.circle.radius, a);
            assert!((s.gamma_in(gl).abs() - 1.0).abs() < 1e-9);
            let gs = inp.circle.center + Complex::polar(inp.circle.radius, a);
            assert!((s.gamma_out(gs).abs() - 1.0).abs() < 1e-9);
        }
        // Il centro della carta è stabile in entrambi i piani.
        assert!(out.is_stable(Complex::ZERO));
        assert!(inp.is_stable(Complex::ZERO));
        // Un ΓL appena dentro il cerchio (dalla parte instabile) fa |Γin| > 1.
        let toward = (Complex::ZERO - out.circle.center) * (1.0 / out.circle.center.abs());
        let bad = out.circle.center + toward * (out.circle.radius * 0.95);
        assert!(!out.is_stable(bad));
        assert!(s.gamma_in(bad).abs() > 1.0);
    }

    #[test]
    fn interpolazione() {
        let a = pozar();
        let mut b = a;
        b.s21 = a.s21 * 2.0;
        let d = TwoPortData {
            s: vec![(1e9, a), (2e9, b)],
            noise: vec![],
            z0: 50.0,
        };
        let m = d.s_at(1.5e9).unwrap();
        assert!((m.s21 - a.s21 * 1.5).abs() < 1e-12);
        assert_eq!(d.s_at(5e9).unwrap(), b);
    }
}
