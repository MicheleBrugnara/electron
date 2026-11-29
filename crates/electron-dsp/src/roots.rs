//! Le radici di un polinomio a coefficienti reali, con il metodo di Aberth-Ehrlich.

use crate::Complex;

/// Le radici di c[0] zⁿ + c[1] zⁿ⁻¹ + … + c[n]. I coefficienti nulli in testa abbassano il
/// grado; quelli in coda sono radici nell'origine.
pub fn poly_roots(c: &[f64]) -> Vec<Complex> {
    let scale = c.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if scale == 0.0 {
        return Vec::new();
    }
    let eps = scale * 1e-14;
    let start = c.iter().position(|v| v.abs() > eps).unwrap_or(c.len());
    let end = c
        .iter()
        .rposition(|v| v.abs() > eps)
        .map_or(start, |e| e + 1);
    let mut roots = vec![Complex::ZERO; c.len() - end];
    let p: Vec<f64> = c[start..end].iter().map(|v| v / c[start]).collect();
    let n = p.len().saturating_sub(1);
    if n == 0 {
        return roots;
    }
    if n == 1 {
        roots.push(Complex::new(-p[1], 0.0));
        return roots;
    }
    // Partenza su una circonferenza col raggio del limite di Cauchy (ridotto), sfalsata.
    let bound = 1.0 + p[1..].iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let r0 = bound.clamp(0.5, 1.5);
    let mut z: Vec<Complex> = (0..n)
        .map(|k| Complex::polar(r0, 2.0 * std::f64::consts::PI * k as f64 / n as f64 + 0.4))
        .collect();
    let eval = |x: Complex| -> (Complex, Complex) {
        let mut v = Complex::new(p[0], 0.0);
        let mut d = Complex::ZERO;
        for a in &p[1..] {
            d = d * x + v;
            v = v * x + *a;
        }
        (v, d)
    };
    for _ in 0..800 {
        let mut moved = 0.0f64;
        for i in 0..n {
            let (v, d) = eval(z[i]);
            if v.abs() == 0.0 {
                continue;
            }
            let ratio = v / d;
            let mut sum = Complex::ZERO;
            for j in 0..n {
                if j != i {
                    let diff = z[i] - z[j];
                    if diff.abs() > 1e-300 {
                        sum = sum + diff.inv();
                    }
                }
            }
            let den = Complex::ONE - ratio * sum;
            let step = if den.abs() > 1e-300 {
                ratio / den
            } else {
                ratio
            };
            if step.is_finite() {
                z[i] = z[i] - step;
                moved = moved.max(step.abs() / (1.0 + z[i].abs()));
            }
        }
        if moved < 1e-14 {
            break;
        }
    }
    // Pulisce le parti immaginarie minime (radici reali).
    for r in z.iter_mut() {
        if r.im.abs() < 1e-10 * (1.0 + r.re.abs()) {
            r.im = 0.0;
        }
    }
    roots.extend(z);
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radici_note() {
        // (z − 1)(z + 2)(z² + 1) = z⁴ + z³ − z² + z − 2
        let mut r = poly_roots(&[1.0, 1.0, -1.0, 1.0, -2.0]);
        r.sort_by(|a, b| a.re.total_cmp(&b.re).then(a.im.total_cmp(&b.im)));
        let expect = [
            Complex::new(-2.0, 0.0),
            Complex::new(0.0, -1.0),
            Complex::new(0.0, 1.0),
            Complex::new(1.0, 0.0),
        ];
        for (a, b) in r.iter().zip(expect) {
            assert!((*a - b).abs() < 1e-9, "{a} contro {b}");
        }
    }

    #[test]
    fn zeri_in_coda_e_in_testa() {
        let r = poly_roots(&[0.0, 1.0, -0.5, 0.0]);
        assert_eq!(r.len(), 2);
        assert!(r.iter().any(|z| z.abs() < 1e-12));
        assert!(r.iter().any(|z| (z.re - 0.5).abs() < 1e-12));
    }
}
