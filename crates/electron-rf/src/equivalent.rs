//! Il circuito equivalente di un'impedenza attorno a una frequenza: una resistenza con un
//! induttore e un condensatore, in serie o in parallelo.
//!
//! Un'antenna (o un qualsiasi carico misurato) è descritta da un numero complesso che
//! cambia con la frequenza. Vicino alla risonanza si comporta però come un circuito RLC:
//!
//! - **in serie** se la reattanza cresce con la frequenza passando per zero (un dipolo a
//!   mezz'onda): `Z = R + j(ωL − 1/ωC)`;
//! - **in parallelo** se è la suscettanza a farlo (un patch): `Y = 1/R + j(ωC − 1/ωL)`.
//!
//! I valori si ricavano dal valore e dalla pendenza della reattanza (o della suscettanza) a
//! `f0`: per un circuito serie `dX/dω = L + 1/(ω²C)`, quindi
//! `L = (X + ω·dX/dω) / 2ω` e `1/C = ω·(ω·dX/dω − X) / 2`; per il parallelo vale lo stesso
//! con B al posto di X e C al posto di L.

use std::f64::consts::PI;

use crate::Complex;

/// Come sono collegati i tre elementi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    /// R, L e C in serie.
    Series,
    /// R, L e C in parallelo.
    Parallel,
    /// Niente risonanza vicina: una resistenza con una sola reattanza in serie, valida
    /// solo a `f0`.
    Simple,
}

/// Il circuito equivalente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rlc {
    pub topology: Topology,
    /// Resistenza (Ω): per un'antenna è la resistenza di radiazione (più le perdite).
    pub r: f64,
    /// Induttanza (H), se c'è.
    pub l: Option<f64>,
    /// Capacità (F), se c'è.
    pub c: Option<f64>,
    /// La frequenza a cui si è fatto il calcolo.
    pub f0: f64,
}

impl Rlc {
    /// La frequenza di risonanza, se ci sono sia L sia C.
    pub fn resonance(&self) -> Option<f64> {
        Some(1.0 / (2.0 * PI * (self.l? * self.c?).sqrt()))
    }

    /// Il fattore di merito alla risonanza: la banda relativa a −3 dB è circa 1/Q.
    pub fn q(&self) -> Option<f64> {
        let w = 2.0 * PI * self.resonance()?;
        let l = self.l?;
        Some(match self.topology {
            Topology::Series => w * l / self.r,
            Topology::Parallel => self.r / (w * l),
            Topology::Simple => return None,
        })
    }

    /// L'impedenza del circuito equivalente a `f`.
    pub fn impedance(&self, f: f64) -> Complex {
        let w = 2.0 * PI * f;
        let xl = self.l.map_or(0.0, |l| w * l);
        let bc = self.c.map_or(0.0, |c| w * c);
        match self.topology {
            Topology::Series | Topology::Simple => {
                let xc = self.c.map_or(0.0, |c| -1.0 / (w * c));
                Complex::new(self.r, xl + xc)
            }
            Topology::Parallel => {
                let bl = self.l.map_or(0.0, |l| -1.0 / (w * l));
                Complex::new(1.0 / self.r, bc + bl).inv()
            }
        }
    }
}

/// Il circuito equivalente di `z(f)` attorno a `f0`.
pub fn fit(z: impl Fn(f64) -> Complex, f0: f64) -> Option<Rlc> {
    let w = 2.0 * PI * f0;
    let h = f0 * 1e-4;
    let z0 = z(f0);
    if !z0.is_finite() || z0.re <= 0.0 {
        return None;
    }
    let (za, zb) = (z(f0 - h), z(f0 + h));
    let dw = 2.0 * PI * 2.0 * h;

    // In serie: L e C dalla reattanza e dalla sua pendenza.
    let x = z0.im;
    let dx = (zb.im - za.im) / dw;
    let series = || {
        let l = (x + w * dx) / (2.0 * w);
        let inv_c = w * (w * dx - x) / 2.0;
        (l > 0.0 && inv_c > 0.0).then(|| Rlc {
            topology: Topology::Series,
            r: z0.re,
            l: Some(l),
            c: Some(1.0 / inv_c),
            f0,
        })
    };
    // In parallelo: lo stesso con le ammettenze.
    let y0 = z0.inv();
    let b = y0.im;
    let db = (zb.inv().im - za.inv().im) / dw;
    let parallel = || {
        let c = (b + w * db) / (2.0 * w);
        let inv_l = w * (w * db - b) / 2.0;
        (c > 0.0 && inv_l > 0.0 && y0.re > 0.0).then(|| Rlc {
            topology: Topology::Parallel,
            r: 1.0 / y0.re,
            l: Some(1.0 / inv_l),
            c: Some(c),
            f0,
        })
    };
    // Se vanno bene tutti e due, si tiene quello che segue meglio l'impedenza vera un
    // po' più lontano da f0 (dove conta la curvatura, non solo la pendenza).
    let err = |m: &Rlc| {
        [0.97, 0.99, 1.01, 1.03]
            .iter()
            .map(|k| (m.impedance(f0 * k) - z(f0 * k)).abs())
            .sum::<f64>()
    };
    let found = match (series(), parallel()) {
        (Some(s), Some(p)) => Some(if err(&p) < err(&s) { p } else { s }),
        (s, p) => s.or(p),
    };
    Some(found.unwrap_or_else(|| simple(z0, f0)))
}

/// La resistenza con l'induttore (X > 0) o il condensatore (X < 0) che hanno la stessa
/// impedenza a `f0`.
pub fn simple(z: Complex, f0: f64) -> Rlc {
    let w = 2.0 * PI * f0;
    let (l, c) = if z.im > 1e-9 {
        (Some(z.im / w), None)
    } else if z.im < -1e-9 {
        (None, Some(-1.0 / (w * z.im)))
    } else {
        (None, None)
    };
    Rlc {
        topology: Topology::Simple,
        r: z.re,
        l,
        c,
        f0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::antenna;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        ((a - b) / b).abs() < tol
    }

    #[test]
    fn ritrova_un_rlc_in_serie() {
        let truth = Rlc {
            topology: Topology::Series,
            r: 73.0,
            l: Some(40e-9),
            c: Some(0.11e-12),
            f0: 2.44e9,
        };
        let r = fit(|f| truth.impedance(f), 2.44e9).unwrap();
        assert_eq!(r.topology, Topology::Series);
        assert!(close(r.l.unwrap(), 40e-9, 1e-5));
        assert!(close(r.c.unwrap(), 0.11e-12, 1e-5));
        assert!(close(r.r, 73.0, 1e-9));
    }

    #[test]
    fn ritrova_un_rlc_in_parallelo() {
        let truth = Rlc {
            topology: Topology::Parallel,
            r: 200.0,
            l: Some(0.3e-9),
            c: Some(14e-12),
            f0: 2.44e9,
        };
        let f = 2.4e9;
        let r = fit(|f| truth.impedance(f), f).unwrap();
        assert_eq!(r.topology, Topology::Parallel);
        assert!(close(r.l.unwrap(), 0.3e-9, 1e-5));
        assert!(close(r.c.unwrap(), 14e-12, 1e-5));
        assert!(close(r.r, 200.0, 1e-6));
    }

    #[test]
    fn il_dipolo_a_mezz_onda_e_un_rlc_serie() {
        let f = 2.44e9;
        let lambda = 299_792_458.0 / f;
        let a = lambda * 1e-3;
        let l = antenna::resonant_dipole_length(f, a);
        let r = fit(|ff| antenna::dipole_impedance(l, a, ff), f).unwrap();
        assert_eq!(r.topology, Topology::Series);
        // Risuona dove è stato tagliato, con un Q di qualche unità.
        assert!(close(r.resonance().unwrap(), f, 1e-3));
        let q = r.q().unwrap();
        assert!(q > 3.0 && q < 20.0, "Q = {q}");
        // Vicino a f0 il modello segue l'impedenza vera.
        let ff = f * 1.01;
        let e = (r.impedance(ff) - antenna::dipole_impedance(l, a, ff)).abs();
        assert!(e < 2.0, "errore {e} Ω");
    }

    #[test]
    fn senza_risonanza_basta_una_reattanza() {
        let r = simple(Complex::new(12.0, -150.0), 2.44e9);
        assert_eq!(r.topology, Topology::Simple);
        assert!(r.l.is_none());
        let z = r.impedance(2.44e9);
        assert!((z - Complex::new(12.0, -150.0)).abs() < 1e-9);
    }
}
