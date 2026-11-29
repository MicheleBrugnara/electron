//! FIR con il metodo delle finestre: la risposta ideale (un seno cardinale, infinito)
//! troncata e smussata da una finestra.

use std::f64::consts::PI;

use crate::window::Window;

/// Il tipo di risposta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    LowPass,
    HighPass,
    BandPass,
    BandStop,
}

impl Response {
    pub const ALL: [Response; 4] = [
        Response::LowPass,
        Response::HighPass,
        Response::BandPass,
        Response::BandStop,
    ];

    /// Passa alto ed elimina banda devono passare a ω = π: servono FIR di lunghezza dispari.
    pub fn needs_odd(&self) -> bool {
        matches!(self, Response::HighPass | Response::BandStop)
    }

    pub fn is_band(&self) -> bool {
        matches!(self, Response::BandPass | Response::BandStop)
    }
}

impl std::fmt::Display for Response {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Response::LowPass => "Passa basso",
            Response::HighPass => "Passa alto",
            Response::BandPass => "Passa banda",
            Response::BandStop => "Elimina banda",
        })
    }
}

/// sin(πx)/(πx).
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// Il passa basso ideale con taglio `fc`, centrato in (n − 1)/2.
fn ideal_lowpass(n: usize, fc: f64) -> Vec<f64> {
    let m = (n as f64 - 1.0) / 2.0;
    (0..n)
        .map(|k| 2.0 * fc * sinc(2.0 * fc * (k as f64 - m)))
        .collect()
}

/// Un FIR di `n` coefficienti con tagli `f1` (e `f2` per le bande) a −6 dB.
pub fn window_design(response: Response, f1: f64, f2: f64, n: usize, window: Window) -> Vec<f64> {
    let n = if response.needs_odd() && n % 2 == 0 {
        n + 1
    } else {
        n
    };
    let mid = (n - 1) / 2;
    let delta = |mut h: Vec<f64>| {
        for v in h.iter_mut() {
            *v = -*v;
        }
        h[mid] += 1.0;
        h
    };
    let ideal = match response {
        Response::LowPass => ideal_lowpass(n, f1),
        Response::HighPass => delta(ideal_lowpass(n, f1)),
        Response::BandPass => {
            let (a, b) = (ideal_lowpass(n, f2), ideal_lowpass(n, f1));
            a.iter().zip(b).map(|(x, y)| x - y).collect()
        }
        Response::BandStop => {
            let (a, b) = (ideal_lowpass(n, f2), ideal_lowpass(n, f1));
            delta(a.iter().zip(b).map(|(x, y)| x - y).collect())
        }
    };
    let w = window.symmetric(n);
    let mut h: Vec<f64> = ideal.iter().zip(w).map(|(a, b)| a * b).collect();
    // Guadagno unitario dove la banda passa.
    let f_ref = match response {
        Response::LowPass | Response::BandStop => 0.0,
        Response::HighPass => 0.5,
        Response::BandPass => 0.5 * (f1 + f2),
    };
    let g = crate::Filter::Fir(h.clone()).response(f_ref).abs();
    if g > 1e-12 {
        for v in h.iter_mut() {
            *v /= g;
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::{db, Filter};

    #[test]
    fn passa_basso_hamming() {
        let h = window_design(Response::LowPass, 0.1, 0.0, 61, Window::Hamming);
        let f = Filter::Fir(h);
        assert!((f.response(0.0).abs() - 1.0).abs() < 1e-9);
        // A −6 dB circa al taglio.
        assert!((db(f.response(0.1).abs()) + 6.0).abs() < 0.5);
        // Hamming: almeno 50 dB oltre la transizione (3,3/61 ≈ 0,054).
        for k in 0..100 {
            let fr = 0.16 + 0.34 * k as f64 / 99.0;
            assert!(db(f.response(fr).abs()) < -50.0, "{fr}");
        }
    }

    #[test]
    fn passa_alto_lunghezza_dispari() {
        let h = window_design(Response::HighPass, 0.2, 0.0, 40, Window::Hann);
        assert_eq!(h.len() % 2, 1);
        let f = Filter::Fir(h);
        assert!(f.response(0.0).abs() < 0.01);
        assert!((f.response(0.5).abs() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn elimina_banda_toglie_il_centro() {
        let h = window_design(Response::BandStop, 0.15, 0.25, 101, Window::Blackman);
        let f = Filter::Fir(h);
        assert!(f.response(0.2).abs() < 0.01);
        assert!((f.response(0.0).abs() - 1.0).abs() < 0.01);
        assert!((f.response(0.45).abs() - 1.0).abs() < 0.01);
    }
}
