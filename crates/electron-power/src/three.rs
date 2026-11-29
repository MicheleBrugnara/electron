//! Sistema trifase: generatore simmetrico di sequenza diretta e carico a stella o a
//! triangolo, anche squilibrato.
//!
//! Le tensioni di fase del generatore sono E1 = E∠0°, E2 = E∠−120°, E3 = E∠+120°, con
//! E = V/√3. Senza neutro, se il carico a stella è squilibrato il suo centro si sposta:
//! la tensione tra i due centri stella si trova con il teorema di Millman.

use crate::{omega, Complex};

/// Come è collegato il carico.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    /// A stella; `neutral` è vero se il centro stella è collegato al neutro.
    Star { neutral: bool },
    /// A triangolo, tra le fasi 1-2, 2-3 e 3-1.
    Delta,
}

/// Una batteria di condensatori di rifasamento, simmetrica.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bank {
    /// Capacità di ogni condensatore, in F.
    pub c: f64,
    /// A triangolo (vero) o a stella con il centro isolato.
    pub delta: bool,
}

/// Il sistema: tensione concatenata efficace, frequenza, carico e rifasamento.
#[derive(Debug, Clone, PartialEq)]
pub struct System {
    pub v_line: f64,
    pub f: f64,
    pub connection: Connection,
    /// Le tre impedenze: fase-centro stella (stella) o 1-2, 2-3, 3-1 (triangolo).
    /// `None` è un ramo aperto (filo interrotto o carico spento).
    pub z: [Option<Complex>; 3],
    pub bank: Option<Bank>,
}

/// Il sistema risolto. Tutti i fasori sono valori efficaci.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// Tensioni di fase del generatore E1, E2, E3.
    pub e: [Complex; 3],
    /// Tensioni concatenate V12, V23, V31.
    pub v_line: [Complex; 3],
    /// Tensione ai capi di ogni impedenza del carico.
    pub v_load: [Complex; 3],
    /// Corrente in ogni impedenza del carico.
    pub i_load: [Complex; 3],
    /// Correnti di linea I1, I2, I3 (carico più eventuale rifasamento).
    pub i_line: [Complex; 3],
    /// Corrente nel neutro (zero se non c'è).
    pub i_n: Complex,
    /// Tensione del centro stella del carico rispetto al neutro del generatore.
    pub v_shift: Complex,
    /// Potenza complessa di ogni impedenza del carico.
    pub s_load: [Complex; 3],
    /// Potenza complessa della batteria di condensatori (Q negativa).
    pub s_bank: Complex,
    /// Potenza complessa totale fornita dal generatore.
    pub total: Complex,
    /// Letture dei due wattmetri dell'inserzione Aron (correnti 1 e 2, tensioni verso 3).
    pub aron: (f64, f64),
}

fn rot(deg: f64) -> Complex {
    Complex::polar(1.0, deg.to_radians())
}

impl System {
    pub fn solve(&self) -> Solution {
        let e_mag = self.v_line / 3f64.sqrt();
        let e = [
            rot(0.0).scale(e_mag),
            rot(-120.0).scale(e_mag),
            rot(120.0).scale(e_mag),
        ];
        let v_line = [e[0] - e[1], e[1] - e[2], e[2] - e[0]];
        let y: [Complex; 3] = self.z.map(|z| match z {
            Some(z) if z.abs() > 1e-12 => z.inv(),
            // Un cortocircuito diventa un'impedenza piccolissima.
            Some(_) => Complex::new(1e12, 0.0),
            None => Complex::ZERO,
        });
        let (v_load, i_load, mut i_line, i_n, v_shift) = match self.connection {
            Connection::Star { neutral } => {
                let sum_y = y.iter().fold(Complex::ZERO, |a, b| a + *b);
                let shift = if neutral || sum_y.abs() < 1e-15 {
                    Complex::ZERO
                } else {
                    // Millman: V_N'N = Σ E_k Y_k / Σ Y_k.
                    let num = (0..3).fold(Complex::ZERO, |a, k| a + e[k] * y[k]);
                    num / sum_y
                };
                let v = [e[0] - shift, e[1] - shift, e[2] - shift];
                let i = [v[0] * y[0], v[1] * y[1], v[2] * y[2]];
                let i_n = if neutral {
                    i[0] + i[1] + i[2]
                } else {
                    Complex::ZERO
                };
                (v, i, i, i_n, shift)
            }
            Connection::Delta => {
                let i = [v_line[0] * y[0], v_line[1] * y[1], v_line[2] * y[2]];
                // I1 = I12 − I31, I2 = I23 − I12, I3 = I31 − I23.
                let line = [i[0] - i[2], i[1] - i[0], i[2] - i[1]];
                (v_line, i, line, Complex::ZERO, Complex::ZERO)
            }
        };
        let mut s_bank = Complex::ZERO;
        if let Some(b) = self.bank {
            let yc = Complex::new(0.0, omega(self.f) * b.c);
            let ib = if b.delta {
                let ib = [v_line[0] * yc, v_line[1] * yc, v_line[2] * yc];
                for k in 0..3 {
                    s_bank = s_bank + v_line[k] * ib[k].conj();
                }
                [ib[0] - ib[2], ib[1] - ib[0], ib[2] - ib[1]]
            } else {
                // Batteria simmetrica: il suo centro stella resta sul neutro.
                let ib = [e[0] * yc, e[1] * yc, e[2] * yc];
                for k in 0..3 {
                    s_bank = s_bank + e[k] * ib[k].conj();
                }
                ib
            };
            for k in 0..3 {
                i_line[k] = i_line[k] + ib[k];
            }
        }
        let s_load = [
            v_load[0] * i_load[0].conj(),
            v_load[1] * i_load[1].conj(),
            v_load[2] * i_load[2].conj(),
        ];
        let total = s_load.iter().fold(s_bank, |a, b| a + *b);
        // Aron: W1 = Re(V13·I1*), W2 = Re(V23·I2*).
        let v13 = e[0] - e[2];
        let v23 = e[1] - e[2];
        let aron = ((v13 * i_line[0].conj()).re, (v23 * i_line[1].conj()).re);
        Solution {
            e,
            v_line,
            v_load,
            i_load,
            i_line,
            i_n,
            v_shift,
            s_load,
            s_bank,
            total,
            aron,
        }
    }
}

/// L'impedenza per fase di un carico equilibrato che assorbe `p` W in tutto con fattore
/// di potenza `pf` (induttivo se `lagging`), con la tensione concatenata `v_line`.
pub fn balanced_impedance(
    p: f64,
    pf: f64,
    lagging: bool,
    v_line: f64,
    connection: Connection,
) -> Complex {
    let pf = pf.clamp(1e-6, 1.0);
    let s = p / pf / 3.0;
    let v = match connection {
        Connection::Star { .. } => v_line / 3f64.sqrt(),
        Connection::Delta => v_line,
    };
    let phi = pf.acos() * if lagging { 1.0 } else { -1.0 };
    Complex::polar(v * v / s, phi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    #[test]
    fn stella_equilibrata_senza_corrente_di_neutro() {
        let z = Complex::new(30.0, 40.0);
        for neutral in [true, false] {
            let s = System {
                v_line: 400.0,
                f: 50.0,
                connection: Connection::Star { neutral },
                z: [Some(z); 3],
                bank: None,
            }
            .solve();
            assert!(s.i_n.abs() < 1e-9);
            assert!(s.v_shift.abs() < 1e-9);
            let i = 400.0 / 3f64.sqrt() / 50.0;
            for k in 0..3 {
                assert!(close(s.i_line[k].abs(), i, 1e-9));
            }
            // P = √3·V·I·cos φ.
            assert!(close(s.total.re, 3f64.sqrt() * 400.0 * i * 0.6, 1e-9));
        }
    }

    #[test]
    fn triangolo_corrente_di_linea_radice_di_3() {
        let z = Complex::new(40.0, 30.0);
        let s = System {
            v_line: 400.0,
            f: 50.0,
            connection: Connection::Delta,
            z: [Some(z); 3],
            bank: None,
        }
        .solve();
        let i_phase = 400.0 / 50.0;
        assert!(close(s.i_load[0].abs(), i_phase, 1e-9));
        assert!(close(s.i_line[0].abs(), i_phase * 3f64.sqrt(), 1e-9));
        // A triangolo, a parità di impedenza, si assorbe il triplo che a stella.
        let star = System {
            connection: Connection::Star { neutral: false },
            ..System {
                v_line: 400.0,
                f: 50.0,
                connection: Connection::Delta,
                z: [Some(z); 3],
                bank: None,
            }
        }
        .solve();
        assert!(close(s.total.re / star.total.re, 3.0, 1e-9));
    }

    #[test]
    fn aron_misura_la_potenza_senza_neutro() {
        let s = System {
            v_line: 400.0,
            f: 50.0,
            connection: Connection::Star { neutral: false },
            z: [
                Some(Complex::new(10.0, 5.0)),
                Some(Complex::new(30.0, -10.0)),
                Some(Complex::new(20.0, 0.0)),
            ],
            bank: None,
        }
        .solve();
        assert!(close(s.aron.0 + s.aron.1, s.total.re, 1e-9));
        assert!(s.v_shift.abs() > 1.0);
        // Le correnti di linea si chiudono tra loro.
        let sum = s.i_line[0] + s.i_line[1] + s.i_line[2];
        assert!(sum.abs() < 1e-9);
    }

    #[test]
    fn neutro_interrotto_con_due_lampade() {
        // Una sola fase spenta: le due lampade restano in serie sulla concatenata.
        let r = Complex::new(529.0, 0.0);
        let s = System {
            v_line: 400.0,
            f: 50.0,
            connection: Connection::Star { neutral: false },
            z: [Some(r), Some(r), None],
            bank: None,
        }
        .solve();
        assert!(close(s.v_load[0].abs(), 200.0, 1e-9));
        assert!(close(s.v_load[1].abs(), 200.0, 1e-9));
    }

    #[test]
    fn la_batteria_a_triangolo_rifasa() {
        let z = balanced_impedance(10e3, 0.7, true, 400.0, Connection::Delta);
        let base = System {
            v_line: 400.0,
            f: 50.0,
            connection: Connection::Delta,
            z: [Some(z); 3],
            bank: None,
        };
        let s0 = base.solve();
        assert!(close(s0.total.re, 10e3, 1e-9));
        let qc = crate::correction::reactive_to_compensate(s0.total.re, s0.total.im, 0.95);
        for delta in [true, false] {
            let c = if delta {
                crate::correction::capacitance_delta(qc, 400.0, 50.0)
            } else {
                crate::correction::capacitance_star(qc, 400.0, 50.0)
            };
            let s1 = System {
                bank: Some(Bank { c, delta }),
                ..base.clone()
            }
            .solve();
            assert!(close(crate::power_factor(s1.total), 0.95, 1e-9));
            assert!(close(s1.s_bank.im, -qc, 1e-9));
            assert!(s1.i_line[0].abs() < s0.i_line[0].abs());
        }
    }
}
