//! Antenne: impedenza d'ingresso, diagramma di radiazione e direttività di alcuni tipi
//! classici, la schiera lineare usata per l'angolo d'arrivo (AoA) e il collegamento di
//! Friis.
//!
//! - **Dipolo** sottile di lunghezza qualsiasi (fino a circa 0,9 λ): impedenza con il
//!   metodo della forza elettromotrice indotta (Balanis, eq. 8-60 e 8-61);
//! - **monopolo** su un piano di massa infinito: metà dell'impedenza del dipolo lungo il
//!   doppio, direttività doppia;
//! - **patch** rettangolare in microstriscia: dimensioni con il modello a linea di
//!   trasmissione (Balanis, cap. 14), impedenza come risonatore RLC alimentato con un
//!   inserto a 50 Ω, diagramma del modello a cavità.

use std::f64::consts::PI;

use crate::Complex;

/// Velocità della luce (m/s).
pub const C0: f64 = 299_792_458.0;
/// Impedenza dello spazio libero (Ω), circa 120π.
pub const ETA0: f64 = 376.730_313;
const EULER: f64 = 0.577_215_664_901_532_9;

/// Seno integrale Si(x) = ∫₀ˣ sin t / t dt.
pub fn si(x: f64) -> f64 {
    if x.abs() > 40.0 {
        let (f, g) = aux(x.abs());
        return x.signum() * (PI / 2.0 - f * x.abs().cos() - g * x.abs().sin());
    }
    let mut sum = 0.0;
    let mut term = x; // x^(2n+1)/(2n+1)!
    let mut n = 0;
    while n < 200 {
        let k = (2 * n + 1) as f64;
        sum += term / k;
        term *= -x * x / ((k + 1.0) * (k + 2.0));
        n += 1;
        if term.abs() < 1e-17 * sum.abs().max(1e-300) {
            break;
        }
    }
    sum
}

/// Coseno integrale Ci(x) = γ + ln x + ∫₀ˣ (cos t − 1) / t dt, per x > 0.
pub fn ci(x: f64) -> f64 {
    if x > 40.0 {
        let (f, g) = aux(x);
        return f * x.sin() - g * x.cos();
    }
    let mut sum = 0.0;
    let mut term = -x * x / 2.0; // (−1)^n x^(2n)/(2n)!
    let mut n = 1;
    while n < 200 {
        let k = (2 * n) as f64;
        sum += term / k;
        term *= -x * x / ((k + 1.0) * (k + 2.0));
        n += 1;
        if term.abs() < 1e-17 * sum.abs().max(1e-300) {
            break;
        }
    }
    EULER + x.ln() + sum
}

/// Funzioni ausiliarie f e g per argomenti grandi (sviluppo asintotico).
fn aux(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let f = (1.0 - 2.0 / x2 + 24.0 / (x2 * x2)) / x;
    let g = (1.0 - 6.0 / x2 + 120.0 / (x2 * x2)) / x2;
    (f, g)
}

/// La funzione di Bessel J0, con la sua rappresentazione integrale.
fn bessel_j0(x: f64) -> f64 {
    let n = 200;
    (0..n)
        .map(|i| {
            let t = (i as f64 + 0.5) * PI / n as f64;
            (x * t.sin()).cos()
        })
        .sum::<f64>()
        / n as f64
}

/// Impedenza d'ingresso (Ω) di un dipolo sottile alimentato al centro, lungo `l` metri,
/// con fili di raggio `a`, alla frequenza `f`.
pub fn dipole_impedance(l: f64, a: f64, f: f64) -> Complex {
    let k = 2.0 * PI * f / C0;
    let kl = k * l;
    let c = EULER;
    let r = ETA0 / (2.0 * PI)
        * (c + kl.ln() - ci(kl)
            + 0.5 * kl.sin() * (si(2.0 * kl) - 2.0 * si(kl))
            + 0.5 * kl.cos() * (c + (kl / 2.0).ln() + ci(2.0 * kl) - 2.0 * ci(kl)));
    let x = ETA0 / (4.0 * PI)
        * (2.0 * si(kl) + kl.cos() * (2.0 * si(kl) - si(2.0 * kl))
            - kl.sin() * (2.0 * ci(kl) - ci(2.0 * kl) - ci(2.0 * k * a * a / l)));
    // Le formule danno l'impedenza riferita al massimo di corrente: all'ingresso la
    // corrente è I·sin(kl/2).
    let s2 = (kl / 2.0).sin().powi(2).max(1e-6);
    Complex::new(r / s2, x / s2)
}

/// Il diagramma di campo normalizzato di un dipolo lungo `l` (in lunghezze d'onda), in
/// funzione dell'angolo θ dall'asse del filo.
pub fn dipole_field(l_lambda: f64, theta: f64) -> f64 {
    let h = PI * l_lambda; // k·l/2
    let s = theta.sin();
    if s.abs() < 1e-9 {
        return 0.0;
    }
    ((h * theta.cos()).cos() - h.cos()) / s
}

/// Direttività (rapporto, non dB) di un diagramma a simmetria di rotazione attorno
/// all'asse, dato il campo F(θ) per θ tra 0 e π.
pub fn directivity_axial(field: impl Fn(f64) -> f64) -> f64 {
    let n = 2000;
    let mut max: f64 = 0.0;
    let mut integral = 0.0;
    for i in 0..n {
        let t = (i as f64 + 0.5) * PI / n as f64;
        let u = field(t).powi(2);
        max = max.max(u);
        integral += u * t.sin() * PI / n as f64;
    }
    // D = 4π·Umax / ∫∫U dΩ = 2·Umax / ∫U sinθ dθ.
    2.0 * max / integral
}

/// Una patch rettangolare progettata per una frequenza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// Larghezza (m), lato non risonante.
    pub w: f64,
    /// Lunghezza (m), lato risonante.
    pub l: f64,
    /// Permittività efficace.
    pub eps_eff: f64,
    /// Allungamento dovuto ai campi ai bordi, per lato (m).
    pub dl: f64,
    /// Resistenza al bordo (Ω).
    pub r_edge: f64,
    /// Profondità dell'inserto per avere `r_in` (m).
    pub inset: f64,
    /// Resistenza d'ingresso con l'inserto (Ω).
    pub r_in: f64,
    /// Banda relativa per VSWR < 2 (stima).
    pub bandwidth: f64,
    /// Frequenza di progetto.
    pub f0: f64,
}

impl Patch {
    /// Progetta una patch per `f0` su un substrato di permittività `er` e spessore `h` (m),
    /// con l'inserto per avere `r_in` (Ω) all'ingresso.
    pub fn design(f0: f64, er: f64, h: f64, r_in: f64) -> Patch {
        let lambda = C0 / f0;
        let w = C0 / (2.0 * f0) * (2.0 / (er + 1.0)).sqrt();
        let eps_eff = (er + 1.0) / 2.0 + (er - 1.0) / 2.0 / (1.0 + 12.0 * h / w).sqrt();
        let dl =
            0.412 * h * (eps_eff + 0.3) * (w / h + 0.264) / ((eps_eff - 0.258) * (w / h + 0.8));
        let l = C0 / (2.0 * f0 * eps_eff.sqrt()) - 2.0 * dl;
        // Conduttanza di una fessura radiante (Balanis 14-12 e 14-17).
        let k0 = 2.0 * PI / lambda;
        let n = 2000;
        let mut i1 = 0.0;
        let mut i12 = 0.0;
        for i in 0..n {
            let t = (i as f64 + 0.5) * PI / n as f64;
            let c = t.cos();
            let s = t.sin();
            let num = if c.abs() < 1e-9 {
                (k0 * w / 2.0).powi(2) * s.powi(3)
            } else {
                (k0 * w / 2.0 * c).sin().powi(2) / (c * c) * s.powi(3)
            };
            i1 += num * PI / n as f64;
            // Accoppiamento tra le due fessure (Balanis 14-18a).
            i12 += num * bessel_j0(k0 * l * s) * PI / n as f64;
        }
        let g1 = i1 / (120.0 * PI * PI);
        let g12 = i12 / (120.0 * PI * PI);
        let r_edge = 1.0 / (2.0 * (g1 + g12));
        let r_in_eff = r_in.min(r_edge);
        let inset = l / PI * (r_in_eff / r_edge).sqrt().acos();
        // Banda per VSWR < 2 (Balanis 14-88a, valida per substrati sottili).
        let bandwidth = 3.771 * (er - 1.0) / (er * er) * (w / l) * (h / lambda);
        Patch {
            w,
            l,
            eps_eff,
            dl,
            r_edge,
            inset,
            r_in: r_in_eff,
            bandwidth,
            f0,
        }
    }

    /// Impedenza d'ingresso a `f`: un risonatore RLC parallelo con il Q della banda.
    pub fn impedance(&self, f: f64) -> Complex {
        // Con VSWR ≤ 2 la banda è 1/(Q·√2).
        let q = 1.0 / (2f64.sqrt() * self.bandwidth.max(1e-4));
        let detune = f / self.f0 - self.f0 / f;
        Complex::from(self.r_in) / Complex::new(1.0, q * detune)
    }

    /// Il campo normalizzato nel piano E (φ = 0) e nel piano H (φ = 90°), per θ dalla
    /// normale alla patch, tra −90° e 90°.
    pub fn field(&self, theta: f64, e_plane: bool) -> f64 {
        let k0 = 2.0 * PI * self.f0 / C0;
        let s = theta.sin();
        if e_plane {
            // Due fessure distanti L + 2ΔL: un fattore di schiera.
            (k0 * (self.l + 2.0 * self.dl) / 2.0 * s).cos().abs()
        } else {
            let y = k0 * self.w / 2.0 * s;
            let sinc = if y.abs() < 1e-9 { 1.0 } else { y.sin() / y };
            (sinc * theta.cos()).abs()
        }
    }

    /// Direttività (rapporto) con il diagramma del modello a cavità, irradiando solo nel
    /// semispazio sopra il piano di massa.
    pub fn directivity(&self) -> f64 {
        let k0 = 2.0 * PI * self.f0 / C0;
        let le = self.l + 2.0 * self.dl;
        let u = |t: f64, p: f64| {
            let y = k0 * self.w / 2.0 * t.sin() * p.sin();
            let z = k0 * le / 2.0 * t.sin() * p.cos();
            let sinc = if y.abs() < 1e-9 { 1.0 } else { y.sin() / y };
            let f = sinc * z.cos();
            f * f * (p.cos().powi(2) + (t.cos() * p.sin()).powi(2))
        };
        let (nt, np) = (180, 360);
        let mut total = 0.0;
        for i in 0..nt {
            let t = (i as f64 + 0.5) * (PI / 2.0) / nt as f64;
            for j in 0..np {
                let p = (j as f64 + 0.5) * 2.0 * PI / np as f64;
                total += u(t, p) * t.sin() * (PI / 2.0 / nt as f64) * (2.0 * PI / np as f64);
            }
        }
        4.0 * PI * u(0.0, 0.0) / total
    }
}

/// Fattore di schiera (modulo normalizzato a 1) di `n` elementi isotropi in fila, distanti
/// `d_lambda` lunghezze d'onda, puntati verso `steer` (radianti dalla normale), visto
/// dall'angolo `theta` dalla normale.
pub fn array_factor(n: usize, d_lambda: f64, steer: f64, theta: f64) -> f64 {
    let psi = 2.0 * PI * d_lambda * (theta.sin() - steer.sin());
    let mut s = Complex::ZERO;
    for i in 0..n {
        s = s + Complex::polar(1.0, i as f64 * psi);
    }
    s.abs() / n as f64
}

/// Differenza di fase (radianti) tra due antenne distanti `d_lambda` lunghezze d'onda per
/// un segnale che arriva dall'angolo `theta` dalla normale: Δφ = 2π·d·sinθ / λ.
pub fn aoa_phase(d_lambda: f64, theta: f64) -> f64 {
    2.0 * PI * d_lambda * theta.sin()
}

/// L'angolo d'arrivo (radianti) dalla differenza di fase misurata. `None` se la fase non
/// è compatibile con la distanza (|sinθ| > 1).
pub fn aoa_angle(d_lambda: f64, phase: f64) -> Option<f64> {
    let s = phase / (2.0 * PI * d_lambda);
    (s.abs() <= 1.0).then(|| s.asin())
}

/// Potenza ricevuta (dBm) con la formula di Friis nello spazio libero.
pub fn friis_dbm(p_tx_dbm: f64, g_tx_dbi: f64, g_rx_dbi: f64, f: f64, d: f64) -> f64 {
    p_tx_dbm + g_tx_dbi + g_rx_dbi - free_space_loss_db(f, d)
}

/// Attenuazione dello spazio libero (dB): 20·log10(4πd/λ).
pub fn free_space_loss_db(f: f64, d: f64) -> f64 {
    20.0 * (4.0 * PI * d * f / C0).log10()
}

/// La lunghezza (m) di un dipolo risonante (reattanza nulla) vicina a λ/2, cercata per
/// bisezione.
pub fn resonant_dipole_length(f: f64, a: f64) -> f64 {
    let lambda = C0 / f;
    let (mut lo, mut hi) = (0.40 * lambda, 0.50 * lambda);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if dipole_impedance(mid, a, f).im > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integrali_seno_e_coseno() {
        // Valori di riferimento (Abramowitz e Stegun, tabella 5.1).
        assert!((si(1.0) - 0.946_083_070).abs() < 1e-8);
        assert!((ci(1.0) - 0.337_403_923).abs() < 1e-8);
        assert!((si(10.0) - 1.658_347_594).abs() < 1e-8);
        assert!((ci(10.0) - -0.045_456_433).abs() < 1e-8);
        assert!((si(50.0) - 1.551_617_072).abs() < 1e-4);
    }

    #[test]
    fn dipolo_a_mezz_onda() {
        // Un dipolo sottile lungo λ/2: 73 + j42,5 Ω, direttività 1,64 (2,15 dBi).
        let f = 2.44e9;
        let lambda = C0 / f;
        let z = dipole_impedance(lambda / 2.0, lambda * 1e-4, f);
        assert!((z.re - 73.1).abs() < 0.3, "R = {}", z.re);
        assert!((z.im - 42.5).abs() < 0.5, "X = {}", z.im);
        let d = directivity_axial(|t| dipole_field(0.5, t));
        assert!((10.0 * d.log10() - 2.15).abs() < 0.01);
        // Accorciandolo un po' la reattanza si annulla.
        let l = resonant_dipole_length(f, lambda * 1e-4);
        assert!(l / lambda > 0.47 && l / lambda < 0.49, "{}", l / lambda);
        assert!(dipole_impedance(l, lambda * 1e-4, f).im.abs() < 1e-6);
    }

    #[test]
    fn patch_su_fr4_a_2_44_ghz() {
        // FR4 (εr 4,4) spesso 1,6 mm: W ≈ 37 mm, L ≈ 29 mm, bordo 200–300 Ω.
        let p = Patch::design(2.44e9, 4.4, 1.6e-3, 50.0);
        assert!((p.w * 1e3 - 37.4).abs() < 0.5, "W = {}", p.w * 1e3);
        assert!((p.l * 1e3 - 28.9).abs() < 0.8, "L = {}", p.l * 1e3);
        assert!(
            p.r_edge > 150.0 && p.r_edge < 350.0,
            "Rbordo = {}",
            p.r_edge
        );
        assert!((p.impedance(2.44e9) - Complex::new(50.0, 0.0)).abs() < 1e-9);
        let d = 10.0 * p.directivity().log10();
        assert!(d > 5.0 && d < 8.0, "D = {d} dBi");
    }

    #[test]
    fn schiera_e_angolo_d_arrivo() {
        // A mezza lunghezza d'onda, 30° danno 90° di sfasamento.
        let ph = aoa_phase(0.5, 30f64.to_radians());
        assert!((ph.to_degrees() - 90.0).abs() < 1e-9);
        assert!((aoa_angle(0.5, ph).unwrap().to_degrees() - 30.0).abs() < 1e-9);
        assert_eq!(array_factor(4, 0.5, 0.0, 0.0), 1.0);
        assert!(array_factor(4, 0.5, 0.3, 0.3) > 0.999_999);
        // Nulli di una schiera di 4: sinθ = ±1/2 a d = λ/2.
        assert!(array_factor(4, 0.5, 0.0, 30f64.to_radians()) < 1e-9);
    }

    #[test]
    fn friis() {
        // A 2,44 GHz e 1 m l'attenuazione è circa 40,2 dB.
        assert!((free_space_loss_db(2.44e9, 1.0) - 40.19).abs() < 0.02);
        assert!((friis_dbm(0.0, 0.0, 0.0, 2.44e9, 10.0) - -60.19).abs() < 0.02);
    }
}
