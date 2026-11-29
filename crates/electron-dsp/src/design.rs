//! Un unico punto d'ingresso per progettare un filtro da una specifica, con qualsiasi
//! metodo, e per misurare se la rispetta.

use crate::filter::{db, Filter};
use crate::fir::{window_design, Response};
use crate::iir::{self, Family, Spec};
use crate::remez::{remez, Band};
use crate::window::{kaiser_beta, kaiser_length, Window};

/// Il metodo di progetto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// FIR con una finestra fissa.
    FirWindow(Window),
    /// FIR con la finestra di Kaiser e β scelto dall'attenuazione.
    FirKaiser,
    /// FIR equiripple di Parks-McClellan.
    FirRemez,
    /// IIR da un prototipo analogico con la bilineare.
    Iir(Family),
}

impl Method {
    pub fn is_fir(&self) -> bool {
        !matches!(self, Method::Iir(_))
    }
}

/// Il filtro progettato e qualche dato in più per spiegarlo.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub filter: Filter,
    /// L'ordine (coefficienti − 1 per i FIR, poli per gli IIR).
    pub order: usize,
    /// Il β di Kaiser, se usato.
    pub beta: Option<f64>,
    /// L'errore massimo δ di Parks-McClellan, se usato.
    pub delta: Option<f64>,
}

/// Le prestazioni misurate su una griglia fitta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    /// Ondulazione in banda passante: massimo − minimo del modulo (dB).
    pub ripple: f64,
    /// Attenuazione minima in banda oscura (dB, positiva), rispetto al guadagno massimo
    /// in banda passante.
    pub atten: f64,
}

/// Controlla che i bordi stiano tra 0 e Nyquist e nell'ordine giusto.
pub fn validate(spec: &Spec) -> Result<(), String> {
    let inside = |f: f64| f > 0.0 && f < 0.5;
    let (p1, p2) = spec.pass;
    let (s1, s2) = spec.stop;
    let ok = match spec.response {
        Response::LowPass => inside(p1) && inside(s1) && p1 < s1,
        Response::HighPass => inside(p1) && inside(s1) && s1 < p1,
        Response::BandPass => {
            [p1, p2, s1, s2].into_iter().all(inside) && s1 < p1 && p1 < p2 && p2 < s2
        }
        Response::BandStop => {
            [p1, p2, s1, s2].into_iter().all(inside) && p1 < s1 && s1 < s2 && s2 < p2
        }
    };
    if !ok {
        return Err(
            "Le frequenze devono stare tra 0 e fs/2, con la transizione dalla parte giusta".into(),
        );
    }
    if spec.ripple <= 0.0 || spec.atten <= spec.ripple {
        return Err("Servono un'ondulazione positiva e un'attenuazione più grande".into());
    }
    Ok(())
}

/// La transizione più stretta.
pub fn transition(spec: &Spec) -> f64 {
    let (p1, p2) = spec.pass;
    let (s1, s2) = spec.stop;
    match spec.response {
        Response::LowPass | Response::HighPass => (s1 - p1).abs(),
        Response::BandPass => (p1 - s1).min(s2 - p2),
        Response::BandStop => (s1 - p1).min(p2 - s2),
    }
}

/// Le deviazioni ammesse: δp in banda passante, δs in banda oscura (lineari).
pub fn deviations(spec: &Spec) -> (f64, f64) {
    let g = 10f64.powf(spec.ripple / 20.0);
    ((g - 1.0) / (g + 1.0), 10f64.powf(-spec.atten / 20.0))
}

/// Le bande della specifica per Parks-McClellan e per le misure: (da, a, passa?).
pub fn bands(spec: &Spec) -> Vec<(f64, f64, bool)> {
    let (p1, p2) = spec.pass;
    let (s1, s2) = spec.stop;
    match spec.response {
        Response::LowPass => vec![(0.0, p1, true), (s1, 0.5, false)],
        Response::HighPass => vec![(0.0, s1, false), (p1, 0.5, true)],
        Response::BandPass => vec![(0.0, s1, false), (p1, p2, true), (s2, 0.5, false)],
        Response::BandStop => vec![(0.0, p1, true), (s1, s2, false), (p2, 0.5, true)],
    }
}

/// I tagli a metà transizione, per il metodo delle finestre.
fn cutoffs(spec: &Spec) -> (f64, f64) {
    let (p1, p2) = spec.pass;
    let (s1, s2) = spec.stop;
    match spec.response {
        Response::LowPass | Response::HighPass => ((p1 + s1) / 2.0, 0.0),
        Response::BandPass | Response::BandStop => ((p1 + s1) / 2.0, (p2 + s2) / 2.0),
    }
}

/// Il massimo di coefficienti di un FIR.
pub const MAX_TAPS: usize = 801;

fn fix_parity(response: Response, n: usize) -> usize {
    let n = n.clamp(3, MAX_TAPS);
    if response.needs_odd() && n % 2 == 0 {
        n + 1
    } else {
        n
    }
}

/// Progetta il filtro. Con `order` a `None` sceglie l'ordine minimo.
pub fn design(spec: &Spec, method: Method, order: Option<usize>) -> Result<Design, String> {
    validate(spec)?;
    let df = transition(spec);
    let (dp, ds) = deviations(spec);
    let (f1, f2) = cutoffs(spec);
    match method {
        Method::FirWindow(_) | Method::FirKaiser => {
            let a = spec.atten.max(-db(dp));
            let (window, beta) = match method {
                Method::FirWindow(w) => (w, None),
                _ => {
                    let b = kaiser_beta(a);
                    (Window::Kaiser(b), Some(b))
                }
            };
            let n = match order {
                Some(o) => o + 1,
                None if beta.is_some() => kaiser_length(a, df),
                None => (window.transition_factor() / df).ceil() as usize + 1,
            };
            let mut n = fix_parity(spec.response, n);
            let mut h = window_design(spec.response, f1, f2, n, window);
            // Le formule di Kaiser sono stime: se non basta si allunga un poco.
            if beta.is_some() && order.is_none() {
                for _ in 0..30 {
                    let q = measure(&Filter::Fir(h.clone()), spec);
                    if (q.ripple <= spec.ripple && q.atten >= spec.atten) || n >= MAX_TAPS {
                        break;
                    }
                    n = fix_parity(spec.response, n + (n / 20).max(2));
                    h = window_design(spec.response, f1, f2, n, window);
                }
            }
            Ok(Design {
                order: h.len() - 1,
                filter: Filter::Fir(h),
                beta,
                delta: None,
            })
        }
        Method::FirRemez => {
            let weight_stop = dp / ds;
            let rb: Vec<Band> = bands(spec)
                .into_iter()
                .map(|(lo, hi, pass)| Band {
                    lo,
                    hi,
                    desired: if pass { 1.0 } else { 0.0 },
                    weight: if pass { 1.0 } else { weight_stop },
                })
                .collect();
            let run = |n: usize| remez(fix_parity(spec.response, n), &rb);
            match order {
                Some(o) => {
                    let r = run(o + 1)?;
                    Ok(Design {
                        order: r.taps.len() - 1,
                        filter: Filter::Fir(r.taps),
                        beta: None,
                        delta: Some(r.delta),
                    })
                }
                None => {
                    // Stima di Kaiser-Herrmann, poi si allunga finché δ basta.
                    let est =
                        ((-10.0 * (dp * ds).log10() - 13.0) / (14.6 * df)).ceil() as usize + 1;
                    let mut n = fix_parity(spec.response, est.max(5));
                    let mut best = run(n)?;
                    for _ in 0..40 {
                        if best.delta <= dp * 1.0001 || n >= MAX_TAPS {
                            break;
                        }
                        n = fix_parity(
                            spec.response,
                            n + if spec.response.needs_odd() { 2 } else { 1 },
                        );
                        best = run(n)?;
                    }
                    Ok(Design {
                        order: best.taps.len() - 1,
                        filter: Filter::Fir(best.taps),
                        beta: None,
                        delta: Some(best.delta),
                    })
                }
            }
        }
        Method::Iir(family) => {
            let (zpk, n) = iir::design(family, spec, order);
            if !zpk.is_stable() {
                return Err("Il filtro risulta instabile: riduci l'ordine".into());
            }
            Ok(Design {
                order: n * if spec.response.is_band() { 2 } else { 1 },
                filter: Filter::iir(zpk),
                beta: None,
                delta: None,
            })
        }
    }
}

/// Misura ondulazione e attenuazione sulle bande della specifica.
pub fn measure(filter: &Filter, spec: &Spec) -> Measure {
    let (mut pmax, mut pmin, mut smax) = (f64::MIN, f64::MAX, f64::MIN);
    for (lo, hi, pass) in bands(spec) {
        let m = 400;
        for k in 0..=m {
            let f = lo + (hi - lo) * k as f64 / m as f64;
            let a = db(filter.response(f).abs());
            if pass {
                pmax = pmax.max(a);
                pmin = pmin.min(a);
            } else {
                smax = smax.max(a);
            }
        }
    }
    Measure {
        ripple: pmax - pmin,
        atten: pmax - smax,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(response: Response) -> Spec {
        match response {
            Response::LowPass => Spec {
                response,
                pass: (0.1, 0.0),
                stop: (0.14, 0.0),
                ripple: 0.5,
                atten: 50.0,
            },
            Response::HighPass => Spec {
                response,
                pass: (0.25, 0.0),
                stop: (0.2, 0.0),
                ripple: 0.5,
                atten: 50.0,
            },
            Response::BandPass => Spec {
                response,
                pass: (0.15, 0.25),
                stop: (0.1, 0.3),
                ripple: 1.0,
                atten: 45.0,
            },
            Response::BandStop => Spec {
                response,
                pass: (0.1, 0.35),
                stop: (0.16, 0.29),
                ripple: 1.0,
                atten: 45.0,
            },
        }
    }

    #[test]
    fn ogni_metodo_rispetta_la_specifica() {
        for r in Response::ALL {
            let s = spec(r);
            for m in [
                Method::FirKaiser,
                Method::FirRemez,
                Method::Iir(Family::Butterworth),
                Method::Iir(Family::Chebyshev1),
                Method::Iir(Family::Chebyshev2),
                Method::Iir(Family::Elliptic),
            ] {
                let d = design(&s, m, None).unwrap();
                let q = measure(&d.filter, &s);
                assert!(
                    q.ripple <= s.ripple + 0.05,
                    "{r} {m:?}: ondulazione {}",
                    q.ripple
                );
                assert!(
                    q.atten >= s.atten - 0.3,
                    "{r} {m:?}: attenuazione {}",
                    q.atten
                );
            }
        }
    }

    #[test]
    fn remez_e_piu_corto_di_kaiser() {
        let s = spec(Response::LowPass);
        let k = design(&s, Method::FirKaiser, None).unwrap();
        let r = design(&s, Method::FirRemez, None).unwrap();
        assert!(r.order < k.order, "{} contro {}", r.order, k.order);
    }

    #[test]
    fn specifica_sbagliata() {
        let mut s = spec(Response::LowPass);
        s.stop.0 = 0.05;
        assert!(design(&s, Method::FirRemez, None).is_err());
    }
}
