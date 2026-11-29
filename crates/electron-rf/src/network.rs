//! Una rete a scala davanti a un carico: elementi in serie, in parallelo e tratti di linea
//! di trasmissione, aggiunti uno alla volta partendo dal carico verso il generatore.
//!
//! Ogni elemento sposta l'impedenza lungo una curva precisa della carta di Smith:
//!
//! - un elemento **in serie** cambia solo la reattanza: si scivola lungo un cerchio a
//!   resistenza costante;
//! - un elemento **in parallelo** cambia solo la suscettanza: si scivola lungo un cerchio a
//!   conduttanza costante;
//! - un tratto di **linea** con la stessa impedenza di riferimento fa ruotare Γ attorno al
//!   centro, verso il generatore (senso orario), di due volte la sua lunghezza elettrica.

use std::f64::consts::PI;

use crate::{smith, Complex};

/// Il tipo di un elemento della rete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    SeriesL,
    SeriesC,
    SeriesR,
    ShuntL,
    ShuntC,
    ShuntR,
    /// Tratto di linea in serie. Il valore è la lunghezza elettrica in gradi alla
    /// frequenza di progetto.
    Line,
    /// Stub in parallelo chiuso in corto circuito (valore: lunghezza in gradi).
    ShortStub,
    /// Stub in parallelo lasciato aperto (valore: lunghezza in gradi).
    OpenStub,
}

impl Kind {
    pub const ALL: [Kind; 9] = [
        Kind::SeriesL,
        Kind::SeriesC,
        Kind::ShuntL,
        Kind::ShuntC,
        Kind::SeriesR,
        Kind::ShuntR,
        Kind::Line,
        Kind::ShortStub,
        Kind::OpenStub,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Kind::SeriesL => "L in serie",
            Kind::SeriesC => "C in serie",
            Kind::SeriesR => "R in serie",
            Kind::ShuntL => "L in parallelo",
            Kind::ShuntC => "C in parallelo",
            Kind::ShuntR => "R in parallelo",
            Kind::Line => "Linea",
            Kind::ShortStub => "Stub in corto",
            Kind::OpenStub => "Stub aperto",
        }
    }

    /// L'unità del valore.
    pub fn unit(self) -> &'static str {
        match self {
            Kind::SeriesL | Kind::ShuntL => "H",
            Kind::SeriesC | Kind::ShuntC => "F",
            Kind::SeriesR | Kind::ShuntR => "Ω",
            Kind::Line | Kind::ShortStub | Kind::OpenStub => "°",
        }
    }

    /// Vero per gli elementi in parallelo (che si sommano come ammettenze).
    pub fn is_shunt(self) -> bool {
        matches!(
            self,
            Kind::ShuntL | Kind::ShuntC | Kind::ShuntR | Kind::ShortStub | Kind::OpenStub
        )
    }

    /// Vero per linee e stub, che hanno una loro impedenza caratteristica.
    pub fn is_line(self) -> bool {
        matches!(self, Kind::Line | Kind::ShortStub | Kind::OpenStub)
    }
}

/// Un elemento della rete.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Element {
    pub kind: Kind,
    /// Henry, farad, ohm oppure gradi di lunghezza elettrica (alla frequenza di progetto).
    pub value: f64,
    /// Impedenza caratteristica di linee e stub (Ω); ignorata dagli altri elementi.
    pub z0: f64,
}

impl Element {
    pub fn new(kind: Kind, value: f64) -> Self {
        Element {
            kind,
            value,
            z0: 50.0,
        }
    }

    /// La reattanza (elementi in serie) o la suscettanza (in parallelo) a `f`, con
    /// `f0` frequenza di progetto per le linee. Per le resistenze è R o 1/R.
    fn immittance(&self, f: f64, f0: f64) -> Complex {
        let w = 2.0 * PI * f;
        let theta = self.value.to_radians() * f / f0;
        match self.kind {
            Kind::SeriesL => Complex::new(0.0, w * self.value),
            Kind::SeriesC => Complex::new(0.0, -1.0 / (w * self.value)),
            Kind::SeriesR => Complex::new(self.value, 0.0),
            Kind::ShuntL => Complex::new(0.0, -1.0 / (w * self.value)),
            Kind::ShuntC => Complex::new(0.0, w * self.value),
            Kind::ShuntR => Complex::new(1.0 / self.value, 0.0),
            // Ammettenza d'ingresso di uno stub: −j·cot(θ)/Z0 in corto, j·tan(θ)/Z0 aperto.
            Kind::ShortStub => Complex::new(0.0, -1.0 / (theta.tan() * self.z0)),
            Kind::OpenStub => Complex::new(0.0, theta.tan() / self.z0),
            Kind::Line => Complex::ZERO,
        }
    }

    /// L'impedenza vista guardando dentro l'elemento, con `z` dietro (dalla parte del
    /// carico). `t` tra 0 e 1 "accende" l'elemento poco per volta, per disegnarne il
    /// percorso.
    pub fn apply(&self, z: Complex, f: f64, f0: f64, t: f64) -> Complex {
        match self.kind {
            Kind::Line => {
                let theta = self.value.to_radians() * f / f0 * t;
                line_input(z, self.z0, theta)
            }
            k if k.is_shunt() => {
                let y = z.inv() + self.immittance(f, f0) * t;
                y.inv()
            }
            _ => z + self.immittance(f, f0) * t,
        }
    }
}

/// Impedenza all'ingresso di una linea di impedenza `z0` lunga `theta` radianti chiusa su
/// `zl`: Zin = Z0 · (ZL + jZ0 tanθ) / (Z0 + jZL tanθ).
pub fn line_input(zl: Complex, z0: f64, theta: f64) -> Complex {
    if !zl.is_finite() {
        // Linea aperta: Zin = −j Z0 cotθ.
        return Complex::new(0.0, -z0 / theta.tan());
    }
    let t = Complex::new(0.0, theta.tan());
    let z0c = Complex::from(z0);
    z0c * (zl + z0c * t) / (z0c + zl * t)
}

/// Il carico: una resistenza con una reattanza, data alla frequenza di progetto `f0`.
///
/// Fuori da `f0` la reattanza si comporta come quella di un induttore (se positiva) o di
/// un condensatore (se negativa): così si vede come il punto si sposta cambiando frequenza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    pub r: f64,
    pub x: f64,
}

impl Load {
    pub fn at(&self, f: f64, f0: f64) -> Complex {
        let x = if self.x >= 0.0 {
            self.x * f / f0
        } else {
            self.x * f0 / f
        };
        Complex::new(self.r, x)
    }
}

/// Carico, rete e riferimenti.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub load: Load,
    /// Elementi in ordine dal carico verso il generatore.
    pub elements: Vec<Element>,
    /// Impedenza di riferimento della carta (di solito 50 Ω).
    pub z0: f64,
    /// Frequenza di progetto (Hz).
    pub f0: f64,
}

impl Network {
    /// L'impedenza al carico e dopo ogni elemento, alla frequenza `f`.
    pub fn impedances(&self, f: f64) -> Vec<Complex> {
        let mut z = self.load.at(f, self.f0);
        let mut out = vec![z];
        for e in &self.elements {
            z = e.apply(z, f, self.f0, 1.0);
            out.push(z);
        }
        out
    }

    /// L'impedenza d'ingresso (vista dal generatore) a `f`.
    pub fn input(&self, f: f64) -> Complex {
        *self.impedances(f).last().expect("c'è sempre il carico")
    }

    /// Per ogni elemento, la curva che Γ percorre sulla carta a `f0` mentre l'elemento
    /// passa da zero al suo valore.
    pub fn paths(&self, steps: usize) -> Vec<Vec<Complex>> {
        let f = self.f0;
        let mut z = self.load.at(f, f);
        let mut out = Vec::new();
        for e in &self.elements {
            let pts = (0..=steps)
                .map(|i| {
                    let t = i as f64 / steps as f64;
                    smith::gamma(e.apply(z, f, f, t), self.z0)
                })
                .collect();
            out.push(pts);
            z = e.apply(z, f, f, 1.0);
        }
        out
    }

    /// Γ d'ingresso da `f_start` a `f_stop` su `n` punti.
    pub fn sweep(&self, f_start: f64, f_stop: f64, n: usize) -> Vec<(f64, Complex)> {
        let n = n.max(2);
        (0..n)
            .map(|i| {
                let f = f_start + (f_stop - f_start) * i as f64 / (n - 1) as f64;
                (f, smith::gamma(self.input(f), self.z0))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linea_a_quarto_d_onda_inverte_l_impedenza() {
        // Un λ/4 da 50 Ω su 100 Ω mostra 25 Ω.
        let z = line_input(Complex::new(100.0, 0.0), 50.0, PI / 2.0);
        assert!((z - Complex::new(25.0, 0.0)).abs() < 1e-9);
    }

    #[test]
    fn stub_in_corto_lungo_un_ottavo_e_un_induttore() {
        // Stub in corto da 45°: ammettenza −j/Z0, cioè un induttore con X = Z0.
        let e = Element::new(Kind::ShortStub, 45.0);
        let z = e.apply(Complex::new(50.0, 0.0), 1e9, 1e9, 1.0);
        // 50 Ω in parallelo a +j50 Ω = 25 + j25 Ω.
        assert!((z - Complex::new(25.0, 25.0)).abs() < 1e-9);
    }

    #[test]
    fn il_percorso_in_serie_resta_sul_cerchio_a_r_costante() {
        let net = Network {
            load: Load { r: 25.0, x: 0.0 },
            elements: vec![Element::new(Kind::SeriesL, 2e-9)],
            z0: 50.0,
            f0: 2.44e9,
        };
        let (c, rad) = smith::r_circle(0.5);
        for g in &net.paths(20)[0] {
            assert!(((*g - c).abs() - rad).abs() < 1e-9);
        }
    }
}
