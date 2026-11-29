//! Reti di adattamento a L calcolate in modo esatto, anche per carichi complessi.
//!
//! Una rete a L ha due elementi reattivi. Per portare il carico `ZL` al centro della carta
//! (`Z0`) ci sono due strade, e ciascuna di solito ha due soluzioni:
//!
//! - **serie, poi parallelo** (l'elemento in serie è vicino al carico): funziona se
//!   `RL ≤ Z0`. L'elemento in serie porta il punto sul cerchio di conduttanza `1/Z0`,
//!   quello in parallelo lo porta al centro;
//! - **parallelo, poi serie**: funziona se `GL ≤ 1/Z0`, è il caso duale.
//!
//! Con i valori trovati si cercano i componenti in commercio più vicini e si ricalcola
//! l'adattamento che si ottiene davvero.

use std::f64::consts::PI;

use crate::network::{Element, Kind, Network};
use crate::{smith, Complex};

/// Come sono disposti i due elementi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    /// Elemento in serie vicino al carico, poi quello in parallelo verso il generatore.
    SeriesFirst,
    /// Elemento in parallelo sul carico, poi quello in serie verso il generatore.
    ShuntFirst,
}

/// Una soluzione a L.
#[derive(Debug, Clone, PartialEq)]
pub struct LMatch {
    pub topology: Topology,
    /// Gli elementi in ordine dal carico verso il generatore. Se uno dei due non serve
    /// (reattanza nulla), ce n'è uno solo.
    pub elements: Vec<Element>,
    /// Il fattore di merito del nodo intermedio: la banda relativa è circa 1/Q.
    pub q: f64,
}

impl LMatch {
    /// "Passa-basso", "passa-alto" o "passa-banda", dal tipo degli elementi.
    pub fn character(&self) -> &'static str {
        let series_l = self.elements.iter().any(|e| e.kind == Kind::SeriesL);
        let series_c = self.elements.iter().any(|e| e.kind == Kind::SeriesC);
        let shunt_l = self.elements.iter().any(|e| e.kind == Kind::ShuntL);
        let shunt_c = self.elements.iter().any(|e| e.kind == Kind::ShuntC);
        match (series_l || shunt_c, series_c || shunt_l) {
            (true, false) => "passa-basso",
            (false, true) => "passa-alto",
            _ => "misto",
        }
    }
}

/// Un elemento in serie con reattanza `x` (Ω) a `f`.
fn series(x: f64, f: f64) -> Option<Element> {
    let w = 2.0 * PI * f;
    if x.abs() < 1e-9 {
        None
    } else if x > 0.0 {
        Some(Element::new(Kind::SeriesL, x / w))
    } else {
        Some(Element::new(Kind::SeriesC, -1.0 / (w * x)))
    }
}

/// Un elemento in parallelo con suscettanza `b` (S) a `f`.
fn shunt(b: f64, f: f64) -> Option<Element> {
    let w = 2.0 * PI * f;
    if b.abs() < 1e-12 {
        None
    } else if b > 0.0 {
        Some(Element::new(Kind::ShuntC, b / w))
    } else {
        Some(Element::new(Kind::ShuntL, -1.0 / (w * b)))
    }
}

/// Tutte le reti a L che adattano `zl` a `z0` alla frequenza `f`.
pub fn l_match(zl: Complex, z0: f64, f: f64) -> Vec<LMatch> {
    let mut out = Vec::new();
    if zl.re.is_nan() || zl.re <= 0.0 || !zl.is_finite() || z0 <= 0.0 {
        return out;
    }
    let (rl, xl) = (zl.re, zl.im);
    let y0 = 1.0 / z0;
    // Serie, poi parallelo.
    if rl <= z0 * (1.0 + 1e-12) {
        let root = (rl * (z0 - rl)).max(0.0).sqrt();
        for sign in [1.0, -1.0] {
            let xp = sign * root;
            let y = Complex::new(rl, xp).inv();
            let elements: Vec<Element> = [series(xp - xl, f), shunt(-y.im, f)]
                .into_iter()
                .flatten()
                .collect();
            out.push(LMatch {
                topology: Topology::SeriesFirst,
                elements,
                q: xp.abs() / rl,
            });
            if root == 0.0 {
                break;
            }
        }
    }
    // Parallelo, poi serie.
    let yl = zl.inv();
    let (gl, bl) = (yl.re, yl.im);
    if gl <= y0 * (1.0 + 1e-12) {
        let root = (gl * (y0 - gl)).max(0.0).sqrt();
        for sign in [1.0, -1.0] {
            let bp = sign * root;
            let z = Complex::new(gl, bp).inv();
            let elements: Vec<Element> = [shunt(bp - bl, f), series(-z.im, f)]
                .into_iter()
                .flatten()
                .collect();
            out.push(LMatch {
                topology: Topology::ShuntFirst,
                elements,
                q: bp.abs() / gl,
            });
            if root == 0.0 {
                break;
            }
        }
    }
    // Se il carico è già reale e uguale a Z0, le soluzioni coincidono (nessun elemento).
    out.dedup_by(|a, b| a.elements == b.elements);
    out
}

/// Una serie di componenti in commercio adatti alla radiofrequenza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Series {
    /// Esempio di famiglia in commercio.
    pub family: &'static str,
    /// Sotto questo valore i passi sono `fine_step`.
    fine_below: f64,
    fine_step: f64,
    /// Valore minimo e massimo disponibili.
    min: f64,
    max: f64,
}

/// La serie E24 normalizzata.
pub const E24: [f64; 24] = [
    1.0, 1.1, 1.2, 1.3, 1.5, 1.6, 1.8, 2.0, 2.2, 2.4, 2.7, 3.0, 3.3, 3.6, 3.9, 4.3, 4.7, 5.1, 5.6,
    6.2, 6.8, 7.5, 8.2, 9.1,
];

/// Induttori multistrato 0402 per RF (come Murata LQG15HS / LQP15MN): passi di 0,1 nH
/// fino a 10 nH, poi E24 fino a 270 nH. Sopra si passa agli induttori avvolti.
pub const RF_INDUCTORS: Series = Series {
    family: "induttore 0402 (es. Murata LQG15HS)",
    fine_below: 10e-9,
    fine_step: 0.1e-9,
    min: 0.3e-9,
    max: 100e-6,
};

/// Condensatori ceramici C0G 0402 (come Murata GJM15 / GRM15): passi di 0,1 pF fino a
/// 10 pF, poi E24.
pub const RF_CAPACITORS: Series = Series {
    family: "condensatore C0G 0402 (es. Murata GJM15)",
    fine_below: 10e-12,
    fine_step: 0.1e-12,
    min: 0.1e-12,
    max: 100e-9,
};

impl Series {
    /// Il valore disponibile più vicino a `v` (in scala logaritmica).
    pub fn nearest(&self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max);
        if v < self.fine_below {
            return ((v / self.fine_step).round() * self.fine_step).max(self.min);
        }
        let decade = 10f64.powf(v.log10().floor());
        let mut best = v;
        let mut err = f64::INFINITY;
        for d in [decade, decade * 10.0] {
            for m in E24 {
                let c = m * d;
                let e = (c / v).ln().abs();
                if e < err {
                    err = e;
                    best = c;
                }
            }
        }
        best
    }
}

/// La serie adatta a un elemento, se è un induttore o un condensatore.
pub fn series_for(kind: Kind) -> Option<Series> {
    match kind {
        Kind::SeriesL | Kind::ShuntL => Some(RF_INDUCTORS),
        Kind::SeriesC | Kind::ShuntC => Some(RF_CAPACITORS),
        _ => None,
    }
}

/// Gli stessi elementi con i valori di commercio più vicini.
pub fn to_standard(elements: &[Element]) -> Vec<Element> {
    elements
        .iter()
        .map(|e| match series_for(e.kind) {
            Some(s) => Element {
                value: s.nearest(e.value),
                ..*e
            },
            None => *e,
        })
        .collect()
}

/// |Γ| d'ingresso con la rete `elements` davanti al carico della rete `base`.
pub fn achieved_gamma(base: &Network, elements: &[Element]) -> f64 {
    let net = Network {
        elements: elements.to_vec(),
        ..base.clone()
    };
    smith::gamma(net.input(net.f0), net.z0).abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::Load;

    fn check(zl: Complex, f: f64) {
        let sols = l_match(zl, 50.0, f);
        assert!(!sols.is_empty(), "nessuna soluzione per {zl}");
        for s in sols {
            let net = Network {
                load: Load { r: zl.re, x: zl.im },
                elements: s.elements.clone(),
                z0: 50.0,
                f0: f,
            };
            let zin = net.input(f);
            assert!(
                (zin - Complex::new(50.0, 0.0)).abs() < 1e-6,
                "{zl} con {:?} dà {zin}",
                s.elements
            );
        }
    }

    #[test]
    fn adatta_carichi_diversi() {
        check(Complex::new(200.0, 0.0), 10e6);
        check(Complex::new(10.0, 15.0), 2.44e9);
        check(Complex::new(120.0, -80.0), 2.44e9);
        check(Complex::new(30.0, -60.0), 868e6);
        check(Complex::new(50.0, 30.0), 2.44e9);
    }

    #[test]
    fn ritrova_l_esempio_della_scheda() {
        // Da 200 Ω a 50 Ω a 10 MHz: L ≈ 1,38 µH in serie e C ≈ 138 pF in parallelo.
        let sols = l_match(Complex::new(200.0, 0.0), 50.0, 10e6);
        let lp = sols
            .iter()
            .find(|s| s.character() == "passa-basso")
            .expect("c'è il passa-basso");
        assert_eq!(lp.topology, Topology::ShuntFirst);
        let c = lp.elements.iter().find(|e| e.kind == Kind::ShuntC).unwrap();
        let l = lp
            .elements
            .iter()
            .find(|e| e.kind == Kind::SeriesL)
            .unwrap();
        assert!((c.value - 137.8e-12).abs() < 1e-12);
        assert!((l.value - 1.378e-6).abs() < 1e-8);
        assert!((lp.q - 3f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn valori_di_commercio() {
        assert!((RF_CAPACITORS.nearest(1.234e-12) - 1.2e-12).abs() < 1e-18);
        assert!((RF_INDUCTORS.nearest(13.4e-9) - 13e-9).abs() < 1e-15);
        assert!((RF_CAPACITORS.nearest(137.8e-12) - 130e-12).abs() < 1e-15);
    }
}
