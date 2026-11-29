//! Circuito monofase: un generatore sinusoidale con più carichi in parallelo.
//!
//! Con i carichi in parallelo la tensione è la stessa per tutti, quindi conviene
//! ragionare con le potenze: la potenza complessa totale è la somma di quelle dei
//! singoli carichi (teorema di Boucherot), e la corrente si ricava da S = V·I*.

use crate::{omega, power_factor, Complex};

/// Un carico collegato alla tensione di rete.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Load {
    /// Potenza attiva in W e fattore di potenza (tra 0 e 1). `lagging` è vero per un
    /// carico induttivo (la corrente è in ritardo sulla tensione), falso se capacitivo.
    Power { p: f64, pf: f64, lagging: bool },
    /// Impedenza R + jX in Ω.
    Impedance(Complex),
    /// Condensatore, in F.
    Capacitor(f64),
}

impl Load {
    /// La potenza complessa S = P + jQ assorbita con la tensione efficace `v` alla
    /// frequenza `f`. Q > 0 per i carichi induttivi.
    pub fn power(&self, v: f64, f: f64) -> Complex {
        match *self {
            Load::Power { p, pf, lagging } => {
                let pf = pf.clamp(1e-6, 1.0);
                let q = p * (1.0 - pf * pf).sqrt() / pf;
                Complex::new(p, if lagging { q } else { -q })
            }
            // S = V·I* = V·(V/Z)* = V²/Z*.
            Load::Impedance(z) => z.conj().inv().scale(v * v),
            Load::Capacitor(c) => Complex::new(0.0, -omega(f) * c * v * v),
        }
    }
}

/// Il circuito: tensione efficace, frequenza e carichi.
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    pub v: f64,
    pub f: f64,
    pub loads: Vec<Load>,
}

/// Le grandezze del circuito risolto. La tensione è il riferimento delle fasi (angolo 0).
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    pub v: f64,
    pub f: f64,
    /// Potenza complessa di ogni carico.
    pub s: Vec<Complex>,
    /// Corrente di ogni carico (fasore, valore efficace).
    pub i: Vec<Complex>,
    pub total_s: Complex,
    pub total_i: Complex,
}

impl Circuit {
    pub fn solve(&self) -> Solution {
        let s: Vec<Complex> = self.loads.iter().map(|l| l.power(self.v, self.f)).collect();
        // I = (S/V)* con V reale.
        let i: Vec<Complex> = s.iter().map(|s| s.scale(1.0 / self.v).conj()).collect();
        let total_s = s.iter().fold(Complex::ZERO, |a, b| a + *b);
        let total_i = i.iter().fold(Complex::ZERO, |a, b| a + *b);
        Solution {
            v: self.v,
            f: self.f,
            s,
            i,
            total_s,
            total_i,
        }
    }
}

impl Solution {
    /// Potenza attiva totale, in W.
    pub fn p(&self) -> f64 {
        self.total_s.re
    }

    /// Potenza reattiva totale, in var (positiva se induttiva).
    pub fn q(&self) -> f64 {
        self.total_s.im
    }

    /// Potenza apparente, in VA.
    pub fn apparent(&self) -> f64 {
        self.total_s.abs()
    }

    pub fn pf(&self) -> f64 {
        power_factor(self.total_s)
    }

    /// Lo sfasamento φ tra tensione e corrente in radianti: positivo se la corrente è in
    /// ritardo (carico induttivo).
    pub fn phi(&self) -> f64 {
        self.total_s.arg()
    }

    /// Le forme d'onda istantanee su `cycles` periodi con `n` punti: tempo, tensione,
    /// corrente e potenza. La potenza oscilla a frequenza doppia attorno a P.
    pub fn waveforms(&self, cycles: f64, n: usize) -> Waveforms {
        let w = omega(self.f);
        let (ia, ph) = (self.total_i.abs(), self.total_i.arg());
        let t_end = cycles / self.f;
        let mut out = Waveforms::default();
        for k in 0..n {
            let t = t_end * k as f64 / (n - 1).max(1) as f64;
            let v = self.v * 2f64.sqrt() * (w * t).sin();
            let i = ia * 2f64.sqrt() * (w * t + ph).sin();
            out.t.push(t);
            out.v.push(v);
            out.i.push(i);
            out.p.push(v * i);
        }
        out
    }
}

/// Valori istantanei campionati.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waveforms {
    pub t: Vec<f64>,
    pub v: Vec<f64>,
    pub i: Vec<f64>,
    pub p: Vec<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_motore_da_2_kw_a_cosfi_0_8() {
        let c = Circuit {
            v: 230.0,
            f: 50.0,
            loads: vec![Load::Power {
                p: 2000.0,
                pf: 0.8,
                lagging: true,
            }],
        };
        let s = c.solve();
        assert!((s.q() - 1500.0).abs() < 1e-6);
        assert!((s.apparent() - 2500.0).abs() < 1e-6);
        assert!((s.total_i.abs() - 2500.0 / 230.0).abs() < 1e-9);
        // Corrente in ritardo: fase negativa.
        assert!(s.total_i.arg() < 0.0);
        assert!((s.phi() - 0.8f64.acos()).abs() < 1e-9);
    }

    #[test]
    fn boucherot_somma_le_potenze() {
        let c = Circuit {
            v: 230.0,
            f: 50.0,
            loads: vec![
                Load::Impedance(Complex::new(10.0, 0.0)),
                Load::Impedance(Complex::new(0.0, 10.0)),
            ],
        };
        let s = c.solve();
        assert!((s.p() - 5290.0).abs() < 1e-6);
        assert!((s.q() - 5290.0).abs() < 1e-6);
        assert!((s.pf() - 0.5f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn il_condensatore_assorbe_reattiva_negativa() {
        let c = 100e-6;
        let s = Load::Capacitor(c).power(230.0, 50.0);
        let expect = 2.0 * std::f64::consts::PI * 50.0 * c * 230.0 * 230.0;
        assert!((s.im + expect).abs() < 1e-9);
        assert_eq!(s.re, 0.0);
    }

    #[test]
    fn la_potenza_istantanea_ha_media_p() {
        let c = Circuit {
            v: 230.0,
            f: 50.0,
            loads: vec![Load::Impedance(Complex::new(20.0, 15.0))],
        };
        let s = c.solve();
        let w = s.waveforms(1.0, 2001);
        let mean = w.p[..2000].iter().sum::<f64>() / 2000.0;
        assert!((mean - s.p()).abs() / s.p() < 1e-3, "{mean} {}", s.p());
    }
}
