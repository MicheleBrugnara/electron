//! Parks-McClellan: il FIR a fase lineare ottimo nel senso del minimax.
//!
//! L'algoritmo di scambio di Remez cerca il polinomio in cos ω che rende l'errore pesato
//! E(ω) = W(ω)·(D(ω) − A(ω)) "equiripple": oscilla tra +δ e −δ, toccando δ in r + 1 punti
//! (r = numero di coefficienti liberi). Il teorema dell'alternanza garantisce che questo
//! è il migliore possibile.

use std::f64::consts::PI;

/// Una banda della specifica: frequenze normalizzate (0 – 0,5), valore desiderato e peso.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub lo: f64,
    pub hi: f64,
    pub desired: f64,
    pub weight: f64,
}

/// Il risultato: i coefficienti e l'errore pesato massimo δ.
#[derive(Debug, Clone, PartialEq)]
pub struct Remez {
    pub taps: Vec<f64>,
    pub delta: f64,
    pub iterations: usize,
}

struct Point {
    x: f64,
    d: f64,
    w: f64,
    band: usize,
}

/// Progetta un FIR di `n` coefficienti. Con `n` pari (tipo II) la risposta a ω = π è
/// sempre nulla: non va bene per passa alto ed elimina banda.
pub fn remez(n: usize, bands: &[Band]) -> Result<Remez, String> {
    if n < 3 {
        return Err("Servono almeno 3 coefficienti".into());
    }
    let even = n % 2 == 0;
    let r = if even { n / 2 } else { n.div_ceil(2) };
    // Griglia fitta: 16 punti per coefficiente.
    let total: f64 = bands.iter().map(|b| (b.hi - b.lo).max(0.0)).sum();
    if total <= 0.0 {
        return Err("Le bande sono vuote".into());
    }
    let step = 0.5 / (16 * r) as f64;
    let mut grid: Vec<Point> = Vec::new();
    for (bi, b) in bands.iter().enumerate() {
        let hi = if even { b.hi.min(0.5 - step) } else { b.hi };
        if hi < b.lo {
            continue;
        }
        let m = (((hi - b.lo) / step).ceil() as usize).max(1);
        for k in 0..=m {
            let f = b.lo + (hi - b.lo) * k as f64 / m as f64;
            let om = 2.0 * PI * f;
            let c = if even { (om / 2.0).cos() } else { 1.0 };
            grid.push(Point {
                x: om.cos(),
                d: b.desired / c,
                w: b.weight * c,
                band: bi,
            });
        }
    }
    let ng = grid.len();
    if ng < r + 1 {
        return Err("La griglia è troppo piccola per tanti coefficienti".into());
    }
    let mut ext: Vec<usize> = (0..=r).map(|k| k * (ng - 1) / r).collect();
    let mut delta = 0.0;
    let mut max_err = f64::INFINITY;
    let mut iterations = 0;
    let mut interp = Interp::default();
    for it in 0..100 {
        iterations = it + 1;
        let xs: Vec<f64> = ext.iter().map(|&i| grid[i].x).collect();
        let b = bary_weights(&xs);
        let (mut num, mut den) = (0.0, 0.0);
        for (k, &i) in ext.iter().enumerate() {
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            num += b[k] * grid[i].d;
            den += b[k] * s / grid[i].w;
        }
        delta = num / den;
        let ys: Vec<f64> = ext
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                grid[i].d - s * delta / grid[i].w
            })
            .collect();
        interp = Interp::new(xs[..r].to_vec(), ys[..r].to_vec());
        let err: Vec<f64> = grid
            .iter()
            .map(|p| p.w * (p.d - interp.eval(p.x)))
            .collect();
        // Se con la soglia δ gli estremi alterni non bastano (succede con una partenza
        // sfortunata), si prendono tutti i massimi locali.
        let new_ext = extremals(&grid, &err, delta.abs(), r + 1)
            .or_else(|| extremals(&grid, &err, 0.0, r + 1));
        max_err = err.iter().fold(0.0f64, |m, e| m.max(e.abs()));
        let Some(new_ext) = new_ext else {
            break;
        };
        let same = new_ext == ext;
        ext = new_ext;
        if same || (max_err - delta.abs()) <= 1e-6 * delta.abs().max(1e-12) {
            break;
        }
    }
    // I coefficienti dal campionamento in frequenza di A(ω) = c(ω)·P(cos ω).
    let tau = (n as f64 - 1.0) / 2.0;
    let amp: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let om = 2.0 * PI * k as f64 / n as f64;
            let c = if even { (om / 2.0).cos() } else { 1.0 };
            (om, c * interp.eval(om.cos()))
        })
        .collect();
    let taps = (0..n)
        .map(|m| {
            amp.iter()
                .map(|(om, a)| a * (om * (m as f64 - tau)).cos())
                .sum::<f64>()
                / n as f64
        })
        .collect();
    // Se non è arrivato all'equiripple, l'errore vero è il massimo sulla griglia.
    Ok(Remez {
        taps,
        delta: delta.abs().max(max_err),
        iterations,
    })
}

/// Pesi baricentrici 1 / Π(xₖ − xᵢ), scalati per non andare fuori scala.
fn bary_weights(xs: &[f64]) -> Vec<f64> {
    (0..xs.len())
        .map(|k| {
            let mut p = 1.0;
            for (i, x) in xs.iter().enumerate() {
                if i != k {
                    p *= 2.0 * (xs[k] - x);
                }
            }
            if p == 0.0 {
                1e300
            } else {
                1.0 / p
            }
        })
        .collect()
}

/// Interpolazione di Lagrange in forma baricentrica.
#[derive(Default)]
struct Interp {
    xs: Vec<f64>,
    ys: Vec<f64>,
    w: Vec<f64>,
}

impl Interp {
    fn new(xs: Vec<f64>, ys: Vec<f64>) -> Interp {
        let w = bary_weights(&xs);
        Interp { xs, ys, w }
    }

    fn eval(&self, x: f64) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for k in 0..self.xs.len() {
            let d = x - self.xs[k];
            if d.abs() < 1e-14 {
                return self.ys[k];
            }
            let t = self.w[k] / d;
            num += t * self.ys[k];
            den += t;
        }
        if den == 0.0 {
            0.0
        } else {
            num / den
        }
    }
}

/// I nuovi punti estremi: massimi locali di |E| almeno pari a δ, a segni alterni,
/// ridotti a `want`.
fn extremals(grid: &[Point], err: &[f64], delta: f64, want: usize) -> Option<Vec<usize>> {
    let ng = grid.len();
    let mut cand: Vec<usize> = Vec::new();
    for i in 0..ng {
        let e = err[i];
        let left = (i > 0 && grid[i - 1].band == grid[i].band).then(|| err[i - 1]);
        let right = (i + 1 < ng && grid[i + 1].band == grid[i].band).then(|| err[i + 1]);
        let is_ext = if e > 0.0 {
            left.is_none_or(|l| e >= l) && right.is_none_or(|r| e > r)
        } else {
            left.is_none_or(|l| e <= l) && right.is_none_or(|r| e < r)
        };
        if is_ext && e.abs() >= delta * (1.0 - 1e-9) {
            cand.push(i);
        }
    }
    // Alternanza: tra due vicini dello stesso segno resta il più grande.
    let mut alt: Vec<usize> = Vec::new();
    for i in cand {
        if let Some(&last) = alt.last() {
            if (err[last] > 0.0) == (err[i] > 0.0) {
                if err[i].abs() > err[last].abs() {
                    *alt.last_mut()? = i;
                }
                continue;
            }
        }
        alt.push(i);
    }
    while alt.len() > want {
        // Toglie l'estremo (primo o ultimo) più piccolo.
        if err[alt[0]].abs() < err[alt[alt.len() - 1]].abs() {
            alt.remove(0);
        } else {
            alt.pop();
        }
    }
    (alt.len() == want).then_some(alt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::Filter;

    #[test]
    fn passa_basso_equiripple() {
        let bands = [
            Band {
                lo: 0.0,
                hi: 0.1,
                desired: 1.0,
                weight: 1.0,
            },
            Band {
                lo: 0.15,
                hi: 0.5,
                desired: 0.0,
                weight: 1.0,
            },
        ];
        let r = remez(41, &bands).unwrap();
        let f = Filter::Fir(r.taps.clone());
        // Simmetria (fase lineare).
        for k in 0..41 {
            assert!((r.taps[k] - r.taps[40 - k]).abs() < 1e-9);
        }
        // In banda passante e in banda oscura l'errore non supera δ (con margine).
        for k in 0..=200 {
            let fr = 0.5 * k as f64 / 200.0;
            let a = f.response(fr).abs();
            if fr <= 0.1 {
                assert!((a - 1.0).abs() <= r.delta * 1.01 + 1e-9, "{fr}: {a}");
            } else if fr >= 0.15 {
                assert!(a <= r.delta * 1.01 + 1e-9, "{fr}: {a}");
            }
        }
        // Con 41 coefficienti e transizione 0,05 si arriva a circa −40 dB.
        assert!(r.delta < 0.012, "δ = {}", r.delta);
    }

    #[test]
    fn partenza_difficile() {
        // Banda passante larga e banda oscura stretta con peso alto: alla prima
        // iterazione gli estremi alterni sopra δ non bastano.
        let bands = [
            Band {
                lo: 0.0,
                hi: 20.0 / 48.0,
                desired: 1.0,
                weight: 1.0,
            },
            Band {
                lo: 22.0 / 48.0,
                hi: 0.5,
                desired: 0.0,
                weight: 57.0,
            },
        ];
        let r = remez(83, &bands).unwrap();
        let f = Filter::Fir(r.taps);
        assert!(r.delta < 0.01, "δ = {}", r.delta);
        assert!(f.response(0.48).abs() < 2e-4);
    }

    #[test]
    fn tipo_due_pari() {
        let bands = [
            Band {
                lo: 0.0,
                hi: 0.2,
                desired: 1.0,
                weight: 1.0,
            },
            Band {
                lo: 0.28,
                hi: 0.5,
                desired: 0.0,
                weight: 10.0,
            },
        ];
        let r = remez(30, &bands).unwrap();
        let f = Filter::Fir(r.taps);
        assert!((f.response(0.0).abs() - 1.0).abs() < 0.05);
        assert!(f.response(0.4).abs() < 0.02);
    }
}
