//! Le linee di trasmissione: impedenza caratteristica dalla geometria (coassiale, bifilare
//! e doppino, microstriscia), velocità e ritardo, perdite, riflessioni, onda stazionaria
//! e risposta a un gradino (il diagramma a traliccio di un TDR).
//!
//! Le unità sono quelle del SI: metri, hertz, ohm, secondi.

use crate::Complex;

/// La velocità della luce nel vuoto, m/s.
pub const C0: f64 = 299_792_458.0;

/// L'impedenza caratteristica dello spazio libero (≈ 376,7 Ω).
pub const ETA0: f64 = 376.730_313;

/// Coassiale: diametro interno dello schermo `d_out`, del conduttore centrale `d_in`,
/// dielettrico con permittività relativa `er`. Z0 = 60/√εr · ln(D/d).
pub fn coax_z0(d_out: f64, d_in: f64, er: f64) -> f64 {
    60.0 / er.sqrt() * (d_out / d_in).ln()
}

/// Il diametro del conduttore centrale che dà `z0` con lo schermo `d_out`.
pub fn coax_inner_for(z0: f64, d_out: f64, er: f64) -> f64 {
    d_out / (z0 * er.sqrt() / 60.0).exp()
}

/// Bifilare (e doppino): due fili di diametro `d` con interasse `s`, immersi in un
/// dielettrico efficace `er`. Z0 = 120/√εr · arccosh(s/d).
pub fn twin_z0(s: f64, d: f64, er: f64) -> f64 {
    120.0 / er.sqrt() * (s / d).max(1.0).acosh()
}

/// Microstriscia di larghezza `w` su un substrato alto `h` con permittività `er`
/// (formule di Hammerstad e Jensen, spessore della pista trascurato): restituisce
/// (Z0, εr efficace).
pub fn microstrip(w: f64, h: f64, er: f64) -> (f64, f64) {
    let u = w / h;
    let a = 1.0
        + (u.powi(4) + (u / 52.0).powi(2)).ln() / (u.powi(4) + 0.432) / 49.0
        + (1.0 + (u / 18.1).powi(3)).ln() / 18.7;
    let b = 0.564 * ((er - 0.9) / (er + 3.0)).powf(0.053);
    let e_eff = (er + 1.0) / 2.0 + (er - 1.0) / 2.0 * (1.0 + 10.0 / u).powf(-a * b);
    let f = 6.0 + (2.0 * std::f64::consts::PI - 6.0) * (-(30.666 / u).powf(0.7528)).exp();
    let z01 = ETA0 / (2.0 * std::f64::consts::PI) * (f / u + (1.0 + (2.0 / u).powi(2)).sqrt()).ln();
    (z01 / e_eff.sqrt(), e_eff)
}

/// La larghezza di microstriscia che dà `z0` (per bisezione sul rapporto w/h).
pub fn microstrip_width_for(z0: f64, h: f64, er: f64) -> f64 {
    let (mut lo, mut hi) = (0.01_f64, 40.0_f64);
    for _ in 0..80 {
        let mid = (lo * hi).sqrt();
        // Z0 cala quando la pista si allarga.
        if microstrip(mid * h, h, er).0 > z0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo * hi).sqrt() * h
}

/// Il fattore di velocità v/c con la permittività efficace `e_eff`.
pub fn velocity_factor(e_eff: f64) -> f64 {
    1.0 / e_eff.sqrt()
}

/// Il ritardo per metro (s/m) con fattore di velocità `vf`.
pub fn delay_per_m(vf: f64) -> f64 {
    1.0 / (vf * C0)
}

/// Induttanza e capacità per metro (H/m, F/m) da Z0 e dal fattore di velocità.
pub fn per_unit_lc(z0: f64, vf: f64) -> (f64, f64) {
    let v = vf * C0;
    (z0 / v, 1.0 / (z0 * v))
}

/// La lunghezza d'onda sulla linea.
pub fn wavelength(f: f64, vf: f64) -> f64 {
    vf * C0 / f
}

/// Un modello d'attenuazione α(f) = k1·√f + k2·f in dB/100 m, f in MHz: il primo termine
/// sono le perdite nei conduttori (effetto pelle), il secondo quelle nel dielettrico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LossModel {
    pub k1: f64,
    pub k2: f64,
}

impl LossModel {
    /// dB/100 m alla frequenza `f` (Hz).
    pub fn db_per_100m(&self, f: f64) -> f64 {
        let mhz = f / 1e6;
        self.k1 * mhz.sqrt() + self.k2 * mhz
    }

    /// dB su `len` metri.
    pub fn db(&self, f: f64, len: f64) -> f64 {
        self.db_per_100m(f) * len / 100.0
    }

    /// Il modello che passa meglio (minimi quadrati) per i punti del datasheet
    /// `(f in MHz, dB/100 m)`.
    pub fn fit(points: &[(f64, f64)]) -> LossModel {
        // Minimi quadrati con le due incognite k1, k2 su a = √f, b = f.
        let (mut saa, mut sab, mut sbb, mut say, mut sby) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for &(f, y) in points {
            // Pesi relativi: conta l'errore in percentuale, non in dB assoluti.
            let w = 1.0 / (y * y).max(1e-6);
            let (a, b) = (f.sqrt(), f);
            saa += w * a * a;
            sab += w * a * b;
            sbb += w * b * b;
            say += w * a * y;
            sby += w * b * y;
        }
        let det = saa * sbb - sab * sab;
        if det.abs() < 1e-30 {
            return LossModel {
                k1: say / saa.max(1e-30),
                k2: 0.0,
            };
        }
        let k1 = (say * sbb - sby * sab) / det;
        let k2 = (saa * sby - sab * say) / det;
        if k2 < 0.0 {
            // Solo effetto pelle.
            LossModel {
                k1: say / saa,
                k2: 0.0,
            }
        } else {
            LossModel { k1, k2 }
        }
    }
}

/// Il coefficiente di riflessione del carico `zl` su una linea da `z0`.
pub fn gamma(zl: Complex, z0: f64) -> Complex {
    (zl - z0) / (zl + z0)
}

/// Il rapporto d'onda stazionaria con |Γ|.
pub fn vswr(g: f64) -> f64 {
    if g >= 1.0 {
        f64::INFINITY
    } else {
        (1.0 + g) / (1.0 - g)
    }
}

/// Il return loss in dB (positivo) con |Γ|.
pub fn return_loss(g: f64) -> f64 {
    -20.0 * g.max(1e-12).log10()
}

/// La perdita per disadattamento in dB: −10·log(1 − |Γ|²).
pub fn mismatch_loss(g: f64) -> f64 {
    -10.0 * (1.0 - (g * g).min(0.999_999)).log10()
}

/// |Γ| all'ingresso di una linea lunga con perdite `loss_db`: la riflessione fa il
/// percorso due volte, quindi si attenua di 2·loss.
pub fn gamma_through(g_load: f64, loss_db: f64) -> f64 {
    g_load * 10f64.powf(-2.0 * loss_db / 20.0)
}

/// Una linea con perdite: Z0 reale, fattore di velocità e attenuazione in dB/m alla
/// frequenza di lavoro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub z0: f64,
    pub vf: f64,
    pub db_per_m: f64,
    pub len: f64,
}

impl Line {
    /// La costante di propagazione γ = α + jβ a `f`.
    pub fn gamma_prop(&self, f: f64) -> Complex {
        let alpha = self.db_per_m / (20.0 / std::f64::consts::LN_10);
        let beta = 2.0 * std::f64::consts::PI / wavelength(f, self.vf);
        Complex::new(alpha, beta)
    }

    /// L'impedenza vista all'ingresso con il carico `zl`:
    /// Zin = Z0 · (ZL + Z0·tanh γl) / (Z0 + ZL·tanh γl).
    pub fn input_impedance(&self, zl: Complex, f: f64) -> Complex {
        let gl = self.gamma_prop(f) * self.len;
        let t = tanh(gl);
        let z0 = Complex::from(self.z0);
        z0 * (zl + z0 * t) / (z0 + zl * t)
    }

    /// L'ampiezza della tensione lungo la linea, normalizzata all'onda diretta sul carico,
    /// in `n + 1` punti da carico (x = 0) a generatore (x = len). Restituisce (x, |V|).
    pub fn standing_wave(&self, zl: Complex, f: f64, n: usize) -> Vec<(f64, f64)> {
        let g = gamma(zl, self.z0);
        let gp = self.gamma_prop(f);
        (0..=n)
            .map(|i| {
                let x = self.len * i as f64 / n.max(1) as f64;
                // V(x) = V⁺ (e^{γx} + Γ e^{−γx}), con x misurata dal carico verso il generatore.
                let fwd = (gp * x).exp();
                let back = (gp * (-x)).exp() * g;
                (x, (fwd + back).abs())
            })
            .collect()
    }

    /// Il ritardo di un passaggio, in secondi.
    pub fn delay(&self) -> f64 {
        self.len * delay_per_m(self.vf)
    }
}

fn tanh(z: Complex) -> Complex {
    let e2 = (z * 2.0).exp();
    (e2 - 1.0) / (e2 + 1.0)
}

/// Un rimbalzo del diagramma a traliccio: l'onda parte da un capo all'istante `t`
/// (in multipli del ritardo T) con ampiezza `v` e arriva all'altro a `t + 1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounce {
    pub t: f64,
    /// Parte dal generatore (true) o dal carico.
    pub from_source: bool,
    pub v: f64,
}

/// La risposta a un gradino di ampiezza `vs` con generatore resistivo `rs`, linea `z0`
/// senza perdite (o con attenuazione per passaggio `k` ≤ 1) e carico resistivo `rl`.
/// Restituisce i rimbalzi e le tensioni a gradini al generatore e al carico, campionate
/// fino a `t_max` ritardi.
pub struct StepResponse {
    pub bounces: Vec<Bounce>,
    pub gamma_s: f64,
    pub gamma_l: f64,
    /// La tensione che entra nella linea all'istante 0.
    pub v_launch: f64,
    /// (t in ritardi, tensione) al generatore e al carico.
    pub at_source: Vec<(f64, f64)>,
    pub at_load: Vec<(f64, f64)>,
    /// Il valore finale (regime): vs · rl / (rs + rl).
    pub v_final: f64,
}

pub fn step_response(vs: f64, rs: f64, z0: f64, rl: f64, k: f64, t_max: f64) -> StepResponse {
    let refl = |r: f64| {
        if r.is_infinite() {
            1.0
        } else {
            (r - z0) / (r + z0)
        }
    };
    let gs = refl(rs);
    let gl = refl(rl);
    let v0 = vs * z0 / (rs + z0);
    let mut bounces = Vec::new();
    let mut v = v0;
    let mut t = 0.0;
    let mut from_source = true;
    while t < t_max && bounces.len() < 200 {
        bounces.push(Bounce { t, from_source, v });
        v *= k * if from_source { gl } else { gs };
        t += 1.0;
        from_source = !from_source;
        if v.abs() < 1e-6 * v0.abs().max(1e-12) {
            break;
        }
    }
    // Le tensioni ai capi: somma dell'onda che arriva e di quella riflessa.
    let mut at_source = vec![(0.0, 0.0)];
    let mut at_load = vec![(0.0, 0.0)];
    let (mut vsrc, mut vld) = (0.0, 0.0);
    // Al generatore: a t = 0 parte v0; a ogni arrivo (t pari) si aggiunge (1 + Γs)·v.
    vsrc += v0;
    at_source.push((0.0, vsrc));
    for b in &bounces {
        let arrive = b.t + 1.0;
        let incoming = b.v * k;
        if b.from_source {
            vld += incoming * (1.0 + gl);
            at_load.push((arrive, vld - incoming * (1.0 + gl)));
            at_load.push((arrive, vld));
        } else {
            vsrc += incoming * (1.0 + gs);
            at_source.push((arrive, vsrc - incoming * (1.0 + gs)));
            at_source.push((arrive, vsrc));
        }
    }
    at_source.push((t_max, vsrc));
    at_load.push((t_max, vld));
    let v_final = if rl.is_infinite() {
        vs
    } else {
        vs * rl / (rs + rl)
    };
    StepResponse {
        bounces,
        gamma_s: gs,
        gamma_l: gl,
        v_launch: v0,
        at_source,
        at_load,
        v_final,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coassiale_50_ohm() {
        // RG-58: d = 0,9 mm, D = 2,95 mm, PE (εr 2,25) → circa 50 Ω.
        let z = coax_z0(2.95e-3, 0.9e-3, 2.25);
        assert!((z - 47.5).abs() < 2.0, "{z}");
        let d = coax_inner_for(50.0, 2.95e-3, 2.25);
        assert!((coax_z0(2.95e-3, d, 2.25) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn microstriscia_fr4() {
        // FR-4 1,6 mm, εr 4,4: la pista da 50 Ω è larga circa 3 mm.
        let w = microstrip_width_for(50.0, 1.6e-3, 4.4);
        assert!((w - 3.05e-3).abs() < 0.15e-3, "{w}");
        let (z, ee) = microstrip(w, 1.6e-3, 4.4);
        assert!((z - 50.0).abs() < 0.1);
        assert!(ee > 3.0 && ee < 3.5, "{ee}");
    }

    #[test]
    fn bifilare_300_ohm() {
        // Piattina TV: fili da 1 mm a 7 mm, in aria → circa 300 Ω.
        let z = twin_z0(7e-3, 1e-3, 1.1);
        assert!((z - 300.0).abs() < 25.0, "{z}");
    }

    #[test]
    fn modello_perdite() {
        // LMR-400: 0,12229·√f + 0,00026·f dB/100 ft.
        let ft = 3.2808;
        let pts: Vec<(f64, f64)> = [30.0, 150.0, 450.0, 900.0, 2400.0, 5800.0]
            .iter()
            .map(|&f: &f64| (f, ft * (0.12229 * f.sqrt() + 0.00026 * f)))
            .collect();
        let m = LossModel::fit(&pts);
        assert!((m.k1 - 0.12229 * ft).abs() < 1e-6);
        assert!((m.k2 - 0.00026 * ft).abs() < 1e-8);
        assert!((m.db(2.4e9, 10.0) - 2.17).abs() < 0.05);
    }

    #[test]
    fn riflessioni() {
        let g = gamma(Complex::from(100.0), 50.0).abs();
        assert!((g - 1.0 / 3.0).abs() < 1e-12);
        assert!((vswr(g) - 2.0).abs() < 1e-12);
        assert!((return_loss(g) - 9.54).abs() < 0.01);
        assert!((mismatch_loss(g) - 0.51).abs() < 0.01);
    }

    #[test]
    fn linea_quarto_d_onda() {
        // λ/4 senza perdite: Zin = Z0²/ZL.
        let f = 100e6;
        let l = Line {
            z0: 50.0,
            vf: 0.66,
            db_per_m: 0.0,
            len: wavelength(f, 0.66) / 4.0,
        };
        let z = l.input_impedance(Complex::from(100.0), f);
        assert!((z.re - 25.0).abs() < 1e-6 && z.im.abs() < 1e-6, "{z}");
        // Adattata: onda stazionaria piatta.
        let sw = l.standing_wave(Complex::from(50.0), f, 10);
        assert!(sw.iter().all(|p| (p.1 - 1.0).abs() < 1e-9));
    }

    #[test]
    fn gradino_su_linea_aperta() {
        // Rs = Z0, linea aperta: al generatore metà tensione fino a 2T, poi tutta.
        let r = step_response(1.0, 50.0, 50.0, f64::INFINITY, 1.0, 6.0);
        assert!((r.v_launch - 0.5).abs() < 1e-12);
        assert_eq!(r.gamma_l, 1.0);
        let last = r.at_source.last().unwrap().1;
        assert!((last - 1.0).abs() < 1e-12);
        assert!((r.at_load.last().unwrap().1 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn gradino_converge_al_regime() {
        let r = step_response(5.0, 10.0, 50.0, 200.0, 1.0, 80.0);
        let vl = r.at_load.last().unwrap().1;
        assert!((vl - r.v_final).abs() < 1e-3, "{vl} {}", r.v_final);
    }
}
