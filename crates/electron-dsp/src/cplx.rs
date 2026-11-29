//! Le funzioni complesse che mancano a [`Complex`]: logaritmo, seno, coseno, arcocoseno.

use crate::Complex;

pub fn ln(z: Complex) -> Complex {
    Complex::new(z.abs().ln(), z.arg())
}

pub fn sin(z: Complex) -> Complex {
    Complex::new(z.re.sin() * z.im.cosh(), z.re.cos() * z.im.sinh())
}

pub fn cos(z: Complex) -> Complex {
    Complex::new(z.re.cos() * z.im.cosh(), -z.re.sin() * z.im.sinh())
}

/// acos z = −j ln(z + j √(1 − z²)).
pub fn acos(z: Complex) -> Complex {
    let w = z + Complex::J * (Complex::ONE - z * z).sqrt();
    Complex::new(0.0, -1.0) * ln(w)
}

/// e^{jω}: il punto della circonferenza unitaria alla pulsazione ω.
pub fn cis(w: f64) -> Complex {
    Complex::new(w.cos(), w.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acos_inverte_cos() {
        for z in [
            Complex::new(0.3, 0.2),
            Complex::new(-0.7, 1.5),
            Complex::new(2.0, -0.4),
        ] {
            let back = cos(acos(z));
            assert!((back - z).abs() < 1e-12, "{z}");
        }
    }
}
