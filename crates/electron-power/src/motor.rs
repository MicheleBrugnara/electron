//! Motori: asincrono trifase dal circuito equivalente di Steinmetz e motore in corrente
//! continua a magneti permanenti (o a eccitazione separata), con le curve coppia-velocità
//! e il punto di lavoro con un carico.

use std::f64::consts::PI;

use crate::Complex;

/// Il circuito equivalente di una fase di un motore asincrono (stella equivalente),
/// con il rotore riportato allo statore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Induction {
    /// Tensione concatenata e frequenza di alimentazione.
    pub v_line: f64,
    pub f: f64,
    /// Coppie polari.
    pub pole_pairs: u32,
    pub r1: f64,
    pub x1: f64,
    pub r2: f64,
    pub x2: f64,
    pub xm: f64,
    /// Effetto pelle nelle barre del rotore: R2 vale R2·(1 + deep_bar·s), quindi a
    /// rotore fermo è più alta e dà più coppia di spunto (rotore a barre profonde o a
    /// doppia gabbia). Zero per il modello classico.
    pub deep_bar: f64,
    /// Perdite meccaniche (attriti e ventilazione), in W, circa costanti.
    pub p_mech: f64,
}

/// Il motore in un punto di funzionamento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InductionPoint {
    pub slip: f64,
    /// Velocità in giri al minuto.
    pub rpm: f64,
    /// Coppia elettromagnetica e utile (tolte le perdite meccaniche), in N·m.
    pub torque: f64,
    pub shaft_torque: f64,
    /// Corrente di linea e fattore di potenza.
    pub current: f64,
    pub pf: f64,
    pub p_in: f64,
    pub p_out: f64,
    pub efficiency: f64,
}

impl Induction {
    /// Velocità di sincronismo in giri al minuto.
    pub fn sync_rpm(&self) -> f64 {
        60.0 * self.f / self.pole_pairs as f64
    }

    fn omega_sync(&self) -> f64 {
        2.0 * PI * self.f / self.pole_pairs as f64
    }

    /// Le reattanze sono date alla frequenza `f`: con l'inverter scalano con f.
    pub fn with_supply(&self, v_line: f64, f: f64) -> Induction {
        let k = f / self.f;
        Induction {
            v_line,
            f,
            x1: self.x1 * k,
            x2: self.x2 * k,
            xm: self.xm * k,
            // Le perdite meccaniche crescono circa con la velocità.
            p_mech: self.p_mech * k,
            ..*self
        }
    }

    /// Il punto di funzionamento con lo scorrimento `s` (0 < s ≤ 1).
    pub fn at_slip(&self, s: f64) -> InductionPoint {
        let s = s.clamp(1e-6, 1.0);
        let e = self.v_line / 3f64.sqrt();
        let z1 = Complex::new(self.r1, self.x1);
        let r2 = self.r2_at(s);
        let z2 = Complex::new(r2 / s, self.x2);
        let zm = Complex::new(0.0, self.xm);
        let zin = z1 + (z2 * zm) / (z2 + zm);
        let i1 = Complex::new(e, 0.0) / zin;
        let i2 = i1 * zm / (z2 + zm);
        // Potenza al traferro: 3·R2/s·I2².
        let p_gap = 3.0 * r2 / s * i2.norm_sqr();
        let torque = p_gap / self.omega_sync();
        let omega = self.omega_sync() * (1.0 - s);
        let p_conv = p_gap * (1.0 - s);
        let p_mech = self.p_mech * (1.0 - s);
        let p_out = (p_conv - p_mech).max(0.0);
        let s_in = Complex::new(e, 0.0) * i1.conj();
        let p_in = 3.0 * s_in.re;
        InductionPoint {
            slip: s,
            rpm: self.sync_rpm() * (1.0 - s),
            torque,
            shaft_torque: if omega > 0.0 {
                torque - p_mech / omega
            } else {
                torque
            },
            current: i1.abs(),
            pf: if s_in.abs() > 0.0 {
                s_in.re / s_in.abs()
            } else {
                1.0
            },
            p_in,
            p_out,
            efficiency: if p_in > 0.0 { p_out / p_in } else { 0.0 },
        }
    }

    /// La resistenza rotorica allo scorrimento `s`.
    fn r2_at(&self, s: f64) -> f64 {
        self.r2 * (1.0 + self.deep_bar * s.clamp(0.0, 1.0))
    }

    /// Lo scorrimento della coppia massima e la coppia massima, cercati sulla curva.
    pub fn breakdown(&self) -> (f64, f64) {
        let t = |s: f64| self.at_slip(s).torque;
        // Prima una griglia logaritmica, poi la sezione aurea attorno al massimo.
        let grid: Vec<f64> = (0..=200)
            .map(|i| 10f64.powf(-4.0 + 4.0 * i as f64 / 200.0))
            .collect();
        let k = (0..grid.len())
            .max_by(|a, b| t(grid[*a]).total_cmp(&t(grid[*b])))
            .unwrap_or(0);
        let (mut a, mut b) = (grid[k.saturating_sub(1)], grid[(k + 1).min(grid.len() - 1)]);
        let g = 0.618_033_988_75;
        for _ in 0..60 {
            let c = b - g * (b - a);
            let d = a + g * (b - a);
            if t(c) > t(d) {
                b = d;
            } else {
                a = c;
            }
        }
        let s = (a + b) / 2.0;
        (s, t(s))
    }

    /// La curva da fermo (s = 1) al sincronismo con `n` punti, in ordine di velocità.
    pub fn curve(&self, n: usize) -> Vec<InductionPoint> {
        (0..n)
            .map(|i| {
                let frac = i as f64 / (n - 1).max(1) as f64;
                self.at_slip(1.0 - frac * 0.9995)
            })
            .collect()
    }

    /// Lo scorrimento a cui la coppia utile vale `torque`, sul tratto stabile (tra il
    /// sincronismo e la coppia massima). `None` se il motore non ce la fa.
    pub fn slip_for_torque(&self, torque: impl Fn(f64) -> f64) -> Option<f64> {
        let (s_max, _) = self.breakdown();
        let f = |s: f64| self.at_slip(s).shaft_torque - torque(self.sync_rpm() * (1.0 - s));
        let (mut lo, mut hi) = (1e-6, s_max);
        if f(hi) < 0.0 {
            return None;
        }
        if f(lo) > 0.0 {
            return Some(lo);
        }
        for _ in 0..80 {
            let mid = (lo + hi) / 2.0;
            if f(mid) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Some((lo + hi) / 2.0)
    }
}

/// Motore in corrente continua a magneti permanenti: la costante k lega la forza
/// controelettromotrice alla velocità (E = k·ω) e la coppia alla corrente (T = k·I).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dc {
    pub v: f64,
    /// Resistenza d'armatura (avvolgimento più spazzole), in Ω.
    pub ra: f64,
    /// Costante di coppia e di tensione, in N·m/A = V·s/rad.
    pub k: f64,
    /// Corrente a vuoto (attriti), in A.
    pub i0: f64,
}

/// Un punto della curva del motore in continua.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcPoint {
    pub rpm: f64,
    pub torque: f64,
    pub current: f64,
    pub p_out: f64,
    pub efficiency: f64,
}

impl Dc {
    /// Velocità a vuoto in giri al minuto.
    pub fn no_load_rpm(&self) -> f64 {
        let w = (self.v - self.ra * self.i0) / self.k;
        w.max(0.0) * 60.0 / (2.0 * PI)
    }

    /// Coppia di stallo (a motore fermo), in N·m.
    pub fn stall_torque(&self) -> f64 {
        (self.k * (self.v / self.ra - self.i0)).max(0.0)
    }

    pub fn stall_current(&self) -> f64 {
        self.v / self.ra
    }

    /// Il punto con la coppia utile `t` all'albero.
    pub fn at_torque(&self, t: f64) -> DcPoint {
        let i = t / self.k + self.i0;
        let w = ((self.v - self.ra * i) / self.k).max(0.0);
        let p_out = t * w;
        let p_in = self.v * i;
        DcPoint {
            rpm: w * 60.0 / (2.0 * PI),
            torque: t,
            current: i,
            p_out,
            efficiency: if p_in > 0.0 { p_out / p_in } else { 0.0 },
        }
    }

    /// La curva dalla coppia nulla allo stallo, con `n` punti.
    pub fn curve(&self, n: usize) -> Vec<DcPoint> {
        let ts = self.stall_torque();
        (0..n)
            .map(|i| self.at_torque(ts * i as f64 / (n - 1).max(1) as f64))
            .collect()
    }

    /// Il punto di lavoro con un carico che chiede la coppia `load(rpm)`.
    pub fn operate(&self, load: impl Fn(f64) -> f64) -> Option<DcPoint> {
        let ts = self.stall_torque();
        let f = |t: f64| self.at_torque(t).rpm;
        // Si cerca la coppia t tale che load(rpm(t)) = t.
        let g = |t: f64| load(f(t)) - t;
        if g(0.0) <= 0.0 {
            return Some(self.at_torque(0.0));
        }
        if g(ts) > 0.0 {
            return None;
        }
        let (mut lo, mut hi) = (0.0, ts);
        for _ in 0..80 {
            let mid = (lo + hi) / 2.0;
            if g(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(self.at_torque((lo + hi) / 2.0))
    }
}

/// Come la coppia del carico cambia con la velocità.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadKind {
    /// Coppia costante: nastri trasportatori, sollevamento, compressori a pistoni.
    Constant,
    /// Coppia che cresce con il quadrato della velocità: pompe centrifughe e ventilatori.
    Quadratic,
}

impl LoadKind {
    /// La coppia alla velocità `rpm`, data la coppia `t_ref` alla velocità `n_ref`. Un
    /// piccolo spunto (10 %) rappresenta gli attriti allo stacco.
    pub fn torque(&self, t_ref: f64, n_ref: f64, rpm: f64) -> f64 {
        match self {
            LoadKind::Constant => t_ref,
            LoadKind::Quadratic => {
                let x = (rpm / n_ref.max(1e-9)).max(0.0);
                t_ref * (0.1 + 0.9 * x * x)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parametri tipici di un motore da 4 kW, 4 poli, 400 V.
    pub fn motore_4kw() -> Induction {
        Induction {
            v_line: 400.0,
            f: 50.0,
            pole_pairs: 2,
            r1: 1.15,
            x1: 2.3,
            r2: 0.9,
            x2: 3.2,
            xm: 75.0,
            deep_bar: 0.0,
            p_mech: 60.0,
        }
    }

    #[test]
    fn la_coppia_massima_e_nel_punto_giusto() {
        let m = motore_4kw();
        let (s_max, t_max) = m.breakdown();
        let t = |s: f64| m.at_slip(s).torque;
        assert!((t(s_max) - t_max).abs() / t_max < 1e-6);
        assert!(t(s_max) > t(s_max * 0.9));
        assert!(t(s_max) > t((s_max * 1.1).min(1.0)));
    }

    #[test]
    fn a_vuoto_gira_quasi_al_sincronismo() {
        let m = motore_4kw();
        let s = m.slip_for_torque(|_| 0.0).unwrap();
        assert!(s < 0.01);
        let p = m.at_slip(s);
        assert!(p.pf < 0.3, "cos φ a vuoto {}", p.pf);
    }

    #[test]
    fn la_pompa_trova_il_punto_di_lavoro() {
        let m = motore_4kw();
        let load = |n: f64| LoadKind::Quadratic.torque(26.0, 1440.0, n);
        let s = m.slip_for_torque(load).unwrap();
        let p = m.at_slip(s);
        assert!((p.shaft_torque - load(p.rpm)).abs() < 0.01);
        assert!(p.rpm > 1350.0 && p.rpm < 1500.0, "{}", p.rpm);
    }

    #[test]
    fn con_v_su_f_costante_la_coppia_massima_resta() {
        let m = motore_4kw();
        let half = m.with_supply(200.0, 25.0);
        let (_, t1) = m.breakdown();
        let (_, t2) = half.breakdown();
        // Diminuisce un po' per la caduta su R1, ma resta dello stesso ordine.
        assert!(t2 < t1 && t2 > 0.7 * t1, "{t1} {t2}");
        assert!((half.sync_rpm() - 750.0).abs() < 1e-9);
    }

    #[test]
    fn il_motore_in_continua_e_una_retta() {
        let m = Dc {
            v: 12.0,
            ra: 1.2,
            k: 0.02,
            i0: 0.2,
        };
        assert!((m.stall_current() - 10.0).abs() < 1e-9);
        let a = m.at_torque(0.05);
        let b = m.at_torque(0.10);
        let c = m.at_torque(0.15);
        assert!(((a.rpm - b.rpm) - (b.rpm - c.rpm)).abs() < 1e-6);
        let p = m.operate(|_| 0.08).unwrap();
        assert!((p.torque - 0.08).abs() < 1e-6);
    }
}
