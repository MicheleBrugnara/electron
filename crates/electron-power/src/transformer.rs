//! Trasformatore: dai dati di targa e dalle due prove (a vuoto e in corto circuito) al
//! circuito equivalente, e da questo la tensione, le perdite e il rendimento sotto carico.
//!
//! Si usa il circuito equivalente "a L": il ramo trasversale (perdite nel ferro e
//! magnetizzazione) direttamente sui morsetti del primario, e in serie l'impedenza di
//! corto circuito Rcc + jXcc, riportata al secondario. Un trasformatore trifase si
//! studia con il circuito di una fase della stella equivalente.

use crate::Complex;

/// I dati di targa e delle prove.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating {
    /// Potenza nominale apparente, in VA.
    pub sn: f64,
    /// Tensioni nominali primaria e secondaria a vuoto (concatenate se trifase), in V.
    pub v1: f64,
    pub v2: f64,
    pub f: f64,
    pub three_phase: bool,
    /// Perdite a vuoto (nel ferro), in W.
    pub p0: f64,
    /// Corrente a vuoto in percento della nominale.
    pub i0_pct: f64,
    /// Perdite in corto circuito alla corrente nominale (nel rame), in W.
    pub pcc: f64,
    /// Tensione di corto circuito in percento della nominale.
    pub vcc_pct: f64,
}

/// Il circuito equivalente di una fase, con le grandezze di fase (stella equivalente).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Equivalent {
    /// Tensioni di fase nominali.
    pub e1: f64,
    pub e2: f64,
    /// Rapporto di trasformazione k = E1/E2.
    pub k: f64,
    /// Correnti nominali di linea.
    pub i1n: f64,
    pub i2n: f64,
    /// Impedenza di corto circuito riportata al secondario.
    pub rcc2: f64,
    pub xcc2: f64,
    /// Ramo trasversale al primario: resistenza delle perdite nel ferro e reattanza di
    /// magnetizzazione.
    pub r0: f64,
    pub x0: f64,
}

/// Il funzionamento con un carico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Operation {
    /// Tensione secondaria di fase sotto carico (fasore di riferimento, reale).
    pub v2: f64,
    /// Tensione secondaria a vuoto (di fase), come fasore.
    pub v20: Complex,
    /// Corrente secondaria e primaria (di linea), fasori.
    pub i2: Complex,
    pub i1: Complex,
    /// Corrente a vuoto riportata al primario.
    pub i0: Complex,
    /// Caduta di tensione in percento della tensione a vuoto.
    pub drop_pct: f64,
    /// Potenza resa, perdite nel ferro e nel rame, rendimento.
    pub p2: f64,
    pub p_fe: f64,
    pub p_cu: f64,
    pub efficiency: f64,
}

impl Rating {
    fn phases(&self) -> f64 {
        if self.three_phase {
            3.0
        } else {
            1.0
        }
    }

    fn phase_voltage(&self, v: f64) -> f64 {
        if self.three_phase {
            v / 3f64.sqrt()
        } else {
            v
        }
    }

    pub fn equivalent(&self) -> Equivalent {
        let n = self.phases();
        let (e1, e2) = (self.phase_voltage(self.v1), self.phase_voltage(self.v2));
        let (i1n, i2n) = (self.sn / n / e1, self.sn / n / e2);
        // Prova in corto: Zcc = Vcc/In, Rcc dalle perdite, Xcc il resto.
        let zcc2 = self.vcc_pct / 100.0 * e2 / i2n;
        let rcc2 = (self.pcc / n / (i2n * i2n)).min(zcc2);
        let xcc2 = (zcc2 * zcc2 - rcc2 * rcc2).max(0.0).sqrt();
        // Prova a vuoto: G0 dalle perdite nel ferro, Y0 dalla corrente.
        let y0 = self.i0_pct / 100.0 * i1n / e1;
        let g0 = (self.p0 / n / (e1 * e1)).min(y0);
        let b0 = (y0 * y0 - g0 * g0).max(0.0).sqrt();
        Equivalent {
            e1,
            e2,
            k: e1 / e2,
            i1n,
            i2n,
            rcc2,
            xcc2,
            r0: if g0 > 0.0 { 1.0 / g0 } else { f64::INFINITY },
            x0: if b0 > 0.0 { 1.0 / b0 } else { f64::INFINITY },
        }
    }

    /// Il funzionamento con il carico pari a `load` volte la corrente nominale (0..),
    /// con fattore di potenza `pf` induttivo se `lagging`, e primario alla tensione
    /// nominale.
    pub fn operate(&self, load: f64, pf: f64, lagging: bool) -> Operation {
        let eq = self.equivalent();
        let n = self.phases();
        let pf = pf.clamp(0.0, 1.0);
        let phi = pf.acos() * if lagging { 1.0 } else { -1.0 };
        let i2_mag = load * eq.i2n;
        let zcc = Complex::new(eq.rcc2, eq.xcc2);
        // Con V2 come riferimento: V20 = V2 + Zcc·I2, |V20| = E2 nota.
        let ui = Complex::polar(1.0, -phi);
        let dz = zcc * ui.scale(i2_mag);
        let v2 = ((eq.e2 * eq.e2 - dz.im * dz.im).max(0.0)).sqrt() - dz.re;
        let v2 = v2.max(0.0);
        let i2 = ui.scale(i2_mag);
        let v20 = Complex::new(v2, 0.0) + dz;
        // Al primario: V1 = k·V20; la corrente è quella del carico divisa per k più
        // quella a vuoto.
        let v1 = v20.scale(eq.k);
        let y0 = Complex::new(
            if eq.r0.is_finite() { 1.0 / eq.r0 } else { 0.0 },
            if eq.x0.is_finite() { -1.0 / eq.x0 } else { 0.0 },
        );
        let i0 = v1 * y0;
        let i1 = i2.scale(1.0 / eq.k) + i0;
        let p2 = n * v2 * i2_mag * pf;
        let p_fe = n * v1.norm_sqr() * y0.re;
        let p_cu = n * eq.rcc2 * i2_mag * i2_mag;
        let input = p2 + p_fe + p_cu;
        Operation {
            v2,
            v20,
            i2,
            i1,
            i0,
            drop_pct: (eq.e2 - v2) / eq.e2 * 100.0,
            p2,
            p_fe,
            p_cu,
            efficiency: if input > 0.0 { p2 / input } else { 0.0 },
        }
    }

    /// Il carico (frazione della nominale) con il rendimento massimo: quando le perdite
    /// nel rame uguagliano quelle nel ferro.
    pub fn best_load(&self) -> f64 {
        if self.pcc > 0.0 {
            (self.p0 / self.pcc).sqrt()
        } else {
            1.0
        }
    }

    /// Corrente di corto circuito ai morsetti del secondario (di linea), con il primario
    /// alla tensione nominale: In / vcc.
    pub fn short_circuit_current(&self) -> f64 {
        let eq = self.equivalent();
        eq.i2n * 100.0 / self.vcc_pct.max(1e-6)
    }

    /// La caduta di tensione percentuale con la formula approssimata di Kapp:
    /// ΔV% ≈ load·(vr·cos φ + vx·sin φ).
    pub fn kapp_drop_pct(&self, load: f64, pf: f64, lagging: bool) -> f64 {
        let vr = self.pcc / self.sn * 100.0;
        let vx = (self.vcc_pct * self.vcc_pct - vr * vr).max(0.0).sqrt();
        let sin = (1.0 - pf * pf).max(0.0).sqrt() * if lagging { 1.0 } else { -1.0 };
        load * (vr * pf + vx * sin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mt_bt() -> Rating {
        Rating {
            sn: 250e3,
            v1: 20e3,
            v2: 400.0,
            f: 50.0,
            three_phase: true,
            p0: 360.0,
            i0_pct: 1.0,
            pcc: 3250.0,
            vcc_pct: 4.0,
        }
    }

    #[test]
    fn le_prove_ridanno_le_perdite() {
        let t = mt_bt();
        let op = t.operate(1.0, 1.0, true);
        // Le perdite nel rame alla corrente nominale sono quelle della prova in corto.
        assert!((op.p_cu - 3250.0).abs() < 1.0, "{}", op.p_cu);
        // Le perdite nel ferro dipendono da V1, che è circa quella nominale.
        assert!((op.p_fe - 360.0).abs() < 15.0, "{}", op.p_fe);
        assert!(op.efficiency > 0.98 && op.efficiency < 0.99);
    }

    #[test]
    fn la_caduta_esatta_somiglia_a_kapp() {
        let t = mt_bt();
        for (pf, lag) in [(1.0, true), (0.8, true), (0.8, false)] {
            let exact = t.operate(1.0, pf, lag).drop_pct;
            let kapp = t.kapp_drop_pct(1.0, pf, lag);
            assert!((exact - kapp).abs() < 0.15, "{pf} {lag}: {exact} {kapp}");
        }
        // Con un carico capacitivo la tensione può salire.
        assert!(t.operate(1.0, 0.8, false).drop_pct < 0.0);
    }

    #[test]
    fn il_massimo_rendimento_e_dove_rame_uguale_ferro() {
        let t = mt_bt();
        let best = t.best_load();
        let eta = |x: f64| t.operate(x, 1.0, true).efficiency;
        assert!(eta(best) > eta(best * 0.8));
        assert!(eta(best) > eta(best * 1.2));
        let op = t.operate(best, 1.0, true);
        assert!((op.p_cu / op.p_fe - 1.0).abs() < 0.05);
    }

    #[test]
    fn corto_circuito_venticinque_volte_la_nominale() {
        let t = mt_bt();
        let eq = t.equivalent();
        assert!((eq.i2n - 360.8).abs() < 0.1, "{}", eq.i2n);
        assert!((t.short_circuit_current() / eq.i2n - 25.0).abs() < 1e-9);
    }

    #[test]
    fn a_vuoto_la_corrente_primaria_e_i0() {
        let t = Rating {
            sn: 100.0,
            v1: 230.0,
            v2: 24.0,
            f: 50.0,
            three_phase: false,
            p0: 6.0,
            i0_pct: 12.0,
            pcc: 8.0,
            vcc_pct: 10.0,
        };
        let op = t.operate(0.0, 1.0, true);
        let eq = t.equivalent();
        assert!((op.v2 - 24.0).abs() < 1e-9);
        assert!((op.i1.abs() / eq.i1n - 0.12).abs() < 1e-6);
    }
}
