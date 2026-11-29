//! Segnali di prova: sinusoidi, onde quadre, triangolari, dente di sega, chirp e rumore.

use std::f64::consts::PI;

/// La forma di una componente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Sine,
    Square,
    Triangle,
    Sawtooth,
    /// Sinusoide con la frequenza che sale (o scende) linearmente fino a `to` hertz.
    Chirp {
        to: f64,
    },
    /// Sinusoide accesa solo tra `start` e `stop` (frazioni della durata).
    Burst {
        start: f64,
        stop: f64,
    },
    /// Un impulso di un solo campione all'istante `at` (frazione della durata).
    Click {
        at: f64,
    },
}

/// Una componente del segnale: forma, frequenza (Hz), ampiezza di picco, fase (gradi).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Component {
    pub shape: Shape,
    pub freq: f64,
    pub amp: f64,
    pub phase: f64,
}

impl Component {
    pub fn sine(freq: f64, amp: f64) -> Component {
        Component {
            shape: Shape::Sine,
            freq,
            amp,
            phase: 0.0,
        }
    }
}

/// Un generatore pseudo-casuale semplice e riproducibile (xorshift), con gaussiane
/// di Box-Muller.
pub struct Noise {
    state: u64,
    spare: Option<f64>,
}

impl Noise {
    pub fn new(seed: u64) -> Noise {
        Noise {
            state: seed.max(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            spare: None,
        }
    }

    /// Uniforme in (0, 1).
    pub fn uniform(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        ((x >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Gaussiana a media nulla e varianza 1.
    pub fn gauss(&mut self) -> f64 {
        if let Some(s) = self.spare.take() {
            return s;
        }
        let (u, v) = (self.uniform(), self.uniform());
        let r = (-2.0 * u.ln()).sqrt();
        self.spare = Some(r * (2.0 * PI * v).sin());
        r * (2.0 * PI * v).cos()
    }
}

/// `n` campioni a frequenza `fs`: la somma delle componenti, più una continua e un
/// rumore gaussiano con il valore efficace dato.
pub fn generate(components: &[Component], dc: f64, noise_rms: f64, fs: f64, n: usize) -> Vec<f64> {
    let dur = n as f64 / fs;
    let mut noise = Noise::new(12345);
    (0..n)
        .map(|i| {
            let t = i as f64 / fs;
            let mut v = dc;
            for c in components {
                let ph0 = c.phase.to_radians();
                let cyc = c.freq * t + ph0 / (2.0 * PI);
                let frac = cyc - cyc.floor();
                v += c.amp
                    * match c.shape {
                        Shape::Sine => (2.0 * PI * cyc).sin(),
                        Shape::Square => {
                            if frac < 0.5 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        Shape::Triangle => 1.0 - 4.0 * (frac - 0.5).abs(),
                        Shape::Sawtooth => 2.0 * frac - 1.0,
                        Shape::Chirp { to } => {
                            let k = (to - c.freq) / dur;
                            (2.0 * PI * (c.freq * t + 0.5 * k * t * t) + ph0).sin()
                        }
                        Shape::Click { at } => {
                            if i == ((at * n as f64) as usize).min(n.saturating_sub(1)) {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        Shape::Burst { start, stop } => {
                            let x = t / dur;
                            if x >= start && x < stop {
                                (2.0 * PI * cyc).sin()
                            } else {
                                0.0
                            }
                        }
                    };
            }
            if noise_rms > 0.0 {
                v += noise_rms * noise.gauss();
            }
            v
        })
        .collect()
}

/// Le funzioni di prova di Donoho e Johnstone, classiche per le wavelet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestFn {
    /// Gradini: costante a tratti.
    Blocks,
    /// Picchi stretti di larghezze diverse.
    Bumps,
    /// Sinusoide lenta con due salti.
    HeaviSine,
    /// Oscillazione che rallenta: la frequenza scende nel tempo.
    Doppler,
}

impl TestFn {
    /// Il valore in t ∈ [0, 1).
    pub fn eval(&self, t: f64) -> f64 {
        const POS: [f64; 11] = [
            0.1, 0.13, 0.15, 0.23, 0.25, 0.40, 0.44, 0.65, 0.76, 0.78, 0.81,
        ];
        match self {
            TestFn::Blocks => {
                const H: [f64; 11] = [4.0, -5.0, 3.0, -4.0, 5.0, -4.2, 2.1, 4.3, -3.1, 2.1, -4.2];
                POS.iter()
                    .zip(H)
                    .map(|(p, h)| if t >= *p { h } else { 0.0 })
                    .sum::<f64>()
                    / 2.5
            }
            TestFn::Bumps => {
                const H: [f64; 11] = [4.0, 5.0, 3.0, 4.0, 5.0, 4.2, 2.1, 4.3, 3.1, 5.1, 4.2];
                const W: [f64; 11] = [
                    0.005, 0.005, 0.006, 0.01, 0.01, 0.03, 0.01, 0.01, 0.005, 0.008, 0.005,
                ];
                POS.iter()
                    .zip(H)
                    .zip(W)
                    .map(|((p, h), w)| h / (1.0 + ((t - p) / w).abs().powi(4)))
                    .sum::<f64>()
                    / 2.5
            }
            TestFn::HeaviSine => {
                (4.0 * (4.0 * PI * t).sin() - (t - 0.3).signum() - (0.72 - t).signum()) / 2.5
            }
            TestFn::Doppler => {
                2.0 * (t * (1.0 - t)).max(0.0).sqrt() * (2.0 * PI * 1.05 / (t + 0.05)).sin()
            }
        }
    }

    /// `n` campioni su [0, 1).
    pub fn samples(&self, n: usize) -> Vec<f64> {
        (0..n).map(|i| self.eval(i as f64 / n as f64)).collect()
    }
}

/// Il valore efficace.
pub fn rms(x: &[f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rumore_con_il_valore_efficace_giusto() {
        let x = generate(&[], 0.0, 0.5, 1000.0, 20000);
        assert!((rms(&x) - 0.5).abs() < 0.02);
    }

    #[test]
    fn sinusoide_efficace() {
        let x = generate(&[Component::sine(50.0, 1.0)], 0.0, 0.0, 10_000.0, 10_000);
        assert!((rms(&x) - 1.0 / 2f64.sqrt()).abs() < 1e-6);
    }
}
