//! La carta di Smith: impedenze normalizzate e coefficiente di riflessione.
//!
//! Il coefficiente di riflessione di un carico `Z` su una linea di impedenza
//! caratteristica `Z0` è
//!
//! ```text
//! Γ = (Z − Z0) / (Z + Z0)
//! ```
//!
//! La carta di Smith è il piano di Γ (il cerchio |Γ| ≤ 1) con sopra disegnate le linee a
//! resistenza costante e a reattanza costante.

use crate::Complex;

/// Γ di un carico `z` (Ω) riferito a `z0` (Ω).
pub fn gamma(z: Complex, z0: f64) -> Complex {
    if !z.is_finite() {
        // Circuito aperto.
        return Complex::ONE;
    }
    (z - z0) / (z + z0)
}

/// L'impedenza (Ω) che corrisponde a Γ riferito a `z0`. Con Γ = 1 il risultato è
/// infinito (circuito aperto).
pub fn impedance(g: Complex, z0: f64) -> Complex {
    (Complex::ONE + g) / (Complex::ONE - g) * z0
}

/// Rapporto d'onda stazionaria (VSWR) dal modulo di Γ.
pub fn vswr(g_abs: f64) -> f64 {
    if g_abs >= 1.0 {
        f64::INFINITY
    } else {
        (1.0 + g_abs) / (1.0 - g_abs)
    }
}

/// Return loss in dB (positiva: 20 dB vuol dire che torna indietro l'1 % della potenza).
/// Oltre i 100 dB (adattamento perfetto) si ferma a 100.
pub fn return_loss_db(g_abs: f64) -> f64 {
    -20.0 * g_abs.max(1e-5).log10()
}

/// Perdita per disadattamento in dB: quanta potenza non arriva al carico perché viene
/// riflessa.
pub fn mismatch_loss_db(g_abs: f64) -> f64 {
    let t = 1.0 - g_abs * g_abs;
    if t <= 0.0 {
        f64::INFINITY
    } else {
        -10.0 * t.log10()
    }
}

/// Il cerchio a resistenza normalizzata `r` costante: centro e raggio nel piano di Γ.
pub fn r_circle(r: f64) -> (Complex, f64) {
    (Complex::new(r / (1.0 + r), 0.0), 1.0 / (1.0 + r))
}

/// Il cerchio a reattanza normalizzata `x` costante (`x` ≠ 0): centro e raggio.
pub fn x_circle(x: f64) -> (Complex, f64) {
    (Complex::new(1.0, 1.0 / x), 1.0 / x.abs())
}

/// Il cerchio a VSWR costante, cioè |Γ| costante, è centrato nell'origine: il suo raggio.
pub fn vswr_radius(vswr: f64) -> f64 {
    (vswr - 1.0) / (vswr + 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn andata_e_ritorno() {
        let z = Complex::new(25.0, -40.0);
        let back = impedance(gamma(z, 50.0), 50.0);
        assert!((back - z).abs() < 1e-9);
    }

    #[test]
    fn valori_noti() {
        // 100 Ω su 50 Ω: Γ = 1/3, VSWR = 2, RL = 9,54 dB.
        let g = gamma(Complex::new(100.0, 0.0), 50.0);
        assert!((g.re - 1.0 / 3.0).abs() < 1e-12);
        assert!((vswr(g.abs()) - 2.0).abs() < 1e-12);
        assert!((return_loss_db(g.abs()) - 9.542).abs() < 1e-3);
        assert!((mismatch_loss_db(g.abs()) - 0.5115).abs() < 1e-3);
        assert!((vswr_radius(2.0) - 1.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn i_cerchi_passano_per_i_punti_giusti() {
        // Il punto z = 1 + j1 sta sul cerchio r = 1 e sul cerchio x = 1.
        let g = gamma(Complex::new(50.0, 50.0), 50.0);
        let (c, rad) = r_circle(1.0);
        assert!(((g - c).abs() - rad).abs() < 1e-12);
        let (c, rad) = x_circle(1.0);
        assert!(((g - c).abs() - rad).abs() < 1e-12);
    }
}
