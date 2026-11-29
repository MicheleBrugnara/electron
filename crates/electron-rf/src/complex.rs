//! Numeri complessi in doppia precisione, quanto basta per i calcoli RF.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// Un numero complesso `re + j·im`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Complex = Complex { re: 0.0, im: 0.0 };
    pub const ONE: Complex = Complex { re: 1.0, im: 0.0 };
    pub const J: Complex = Complex { re: 0.0, im: 1.0 };

    pub const fn new(re: f64, im: f64) -> Self {
        Complex { re, im }
    }

    /// Il numero con modulo `r` e argomento `theta` (radianti).
    pub fn polar(r: f64, theta: f64) -> Self {
        Complex::new(r * theta.cos(), r * theta.sin())
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// Argomento in radianti, tra −π e π.
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn conj(self) -> Self {
        Complex::new(self.re, -self.im)
    }

    pub fn inv(self) -> Self {
        let d = self.norm_sqr();
        Complex::new(self.re / d, -self.im / d)
    }

    pub fn scale(self, k: f64) -> Self {
        Complex::new(self.re * k, self.im * k)
    }

    pub fn sqrt(self) -> Self {
        Complex::polar(self.abs().sqrt(), self.arg() / 2.0)
    }

    pub fn exp(self) -> Self {
        Complex::polar(self.re.exp(), self.im)
    }

    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
}

impl From<f64> for Complex {
    fn from(re: f64) -> Self {
        Complex::new(re, 0.0)
    }
}

impl Add for Complex {
    type Output = Complex;
    fn add(self, o: Complex) -> Complex {
        Complex::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Complex {
    type Output = Complex;
    fn sub(self, o: Complex) -> Complex {
        Complex::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Complex;
    fn mul(self, o: Complex) -> Complex {
        Complex::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

impl Div for Complex {
    type Output = Complex;
    fn div(self, o: Complex) -> Complex {
        let d = o.norm_sqr();
        Complex::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}

impl Neg for Complex {
    type Output = Complex;
    fn neg(self) -> Complex {
        Complex::new(-self.re, -self.im)
    }
}

impl Mul<f64> for Complex {
    type Output = Complex;
    fn mul(self, k: f64) -> Complex {
        self.scale(k)
    }
}

impl Add<f64> for Complex {
    type Output = Complex;
    fn add(self, k: f64) -> Complex {
        Complex::new(self.re + k, self.im)
    }
}

impl Sub<f64> for Complex {
    type Output = Complex;
    fn sub(self, k: f64) -> Complex {
        Complex::new(self.re - k, self.im)
    }
}

impl std::fmt::Display for Complex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let p = f.precision().unwrap_or(2);
        let sign = if self.im < 0.0 { '−' } else { '+' };
        write!(f, "{:.p$} {sign} j{:.p$}", self.re, self.im.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::Complex;

    #[test]
    fn operazioni() {
        let a = Complex::new(3.0, 4.0);
        assert_eq!(a.abs(), 5.0);
        let b = a * a.inv();
        assert!((b - Complex::ONE).abs() < 1e-12);
        assert!((Complex::J * Complex::J + 1.0).abs() < 1e-12);
        let s = Complex::new(-4.0, 0.0).sqrt();
        assert!((s - Complex::new(0.0, 2.0)).abs() < 1e-12);
    }
}
