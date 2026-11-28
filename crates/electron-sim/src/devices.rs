//! Modelli dei componenti non lineari: transistor bipolare, MOSFET e saturazione dell'op-amp.
//!
//! Ogni modello restituisce le correnti che entrano nei terminali e le loro derivate
//! rispetto alle tensioni dei terminali (la "matrice delle conduttanze"), che servono a
//! Newton-Raphson per linearizzare il componente attorno al punto attuale.

use electron_core::{BjtModel, BjtPolarity, MosChannel, MosfetModel, OpAmpModel};

use crate::engine::THERMAL_VOLTAGE;

/// Conduttanza minima in parallelo alle giunzioni, per aiutare la convergenza.
const GMIN_JUNCTION: f64 = 1e-12;

/// Correnti entranti nei tre terminali e matrice `g[i][j] = ∂I_i/∂V_j`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreeTerminal {
    pub currents: [f64; 3],
    pub g: [[f64; 3]; 3],
}

/// Esponenziale della giunzione con la sua derivata: (I, dI/dV).
fn junction(is: f64, v: f64) -> (f64, f64) {
    let vt = THERMAL_VOLTAGE;
    let e = (v / vt).exp();
    (
        is * (e - 1.0) + GMIN_JUNCTION * v,
        is / vt * e + GMIN_JUNCTION,
    )
}

/// Transistor bipolare. `v` sono le tensioni di collettore, base ed emettitore.
///
/// Modello di trasporto di Ebers-Moll:
/// - `If = IS·(e^(Vbe/Vt) − 1)`, `Ir = IS·(e^(Vbc/Vt) − 1)`
/// - `Ic = (If − Ir)·(1 − Vbc/VAF) − Ir/BR`
/// - `Ib = If/BF + Ir/BR`
/// - `Ie = −(Ic + Ib)`
///
/// Per il PNP valgono le stesse equazioni con tensioni e correnti cambiate di segno.
pub fn bjt(m: &BjtModel, vbe: f64, vbc: f64) -> ThreeTerminal {
    let sign = match m.polarity {
        BjtPolarity::Npn => 1.0,
        BjtPolarity::Pnp => -1.0,
    };
    // Tensioni "interne", sempre come in un NPN.
    let (vbe, vbc) = (sign * vbe, sign * vbc);
    let (i_f, g_f) = junction(m.saturation_current, vbe);
    let (i_r, g_r) = junction(m.saturation_current, vbc);
    let (early, d_early) = if m.early_voltage > 0.0 {
        (1.0 - vbc / m.early_voltage, -1.0 / m.early_voltage)
    } else {
        (1.0, 0.0)
    };

    let ic = (i_f - i_r) * early - i_r / m.beta_reverse;
    let ib = i_f / m.beta_forward + i_r / m.beta_reverse;
    let dic_dvbe = g_f * early;
    let dic_dvbc = -g_r * early + (i_f - i_r) * d_early - g_r / m.beta_reverse;
    let dib_dvbe = g_f / m.beta_forward;
    let dib_dvbc = g_r / m.beta_reverse;

    // Da derivate rispetto a (Vbe, Vbc) a derivate rispetto a (Vc, Vb, Ve):
    // Vbe = Vb − Ve, Vbc = Vb − Vc.
    let row = |d_vbe: f64, d_vbc: f64| [-d_vbc, d_vbe + d_vbc, -d_vbe];
    let gc = row(dic_dvbe, dic_dvbc);
    let gb = row(dib_dvbe, dib_dvbc);
    let ge = [-(gc[0] + gb[0]), -(gc[1] + gb[1]), -(gc[2] + gb[2])];
    // Il cambio di segno del PNP si annulla nelle derivate (segno × segno = 1).
    ThreeTerminal {
        currents: [sign * ic, sign * ib, -sign * (ic + ib)],
        g: [gc, gb, ge],
    }
}

/// MOSFET ad arricchimento. `v` sono le tensioni di drain, gate e source.
///
/// Modello di Shichman-Hodges (con `Vov = Vgs − VTO`):
/// - interdizione (`Vov ≤ 0`): `Id = 0`
/// - zona lineare (`Vds < Vov`): `Id = β·(Vov·Vds − Vds²/2)·(1 + λ·Vds)`
/// - saturazione (`Vds ≥ Vov`): `Id = β/2·Vov²·(1 + λ·Vds)`
///
/// Drain e source sono simmetrici: se `Vds < 0` si scambiano.
pub fn mosfet(m: &MosfetModel, v: [f64; 3]) -> ThreeTerminal {
    let sign = match m.channel {
        MosChannel::N => 1.0,
        MosChannel::P => -1.0,
    };
    let (vd, vg, vs) = (sign * v[0], sign * v[1], sign * v[2]);
    // Scambio drain/source se la tensione è invertita.
    let reversed = vd < vs;
    let (vd_eff, vs_eff) = if reversed { (vs, vd) } else { (vd, vs) };
    let vgs = vg - vs_eff;
    let vds = vd_eff - vs_eff;
    let vov = vgs - m.threshold;
    let beta = m.transconductance;
    let clm = 1.0 + m.lambda * vds;

    let (id, gm, gds) = if vov <= 0.0 {
        (0.0, 0.0, 0.0)
    } else if vds < vov {
        let core = vov * vds - vds * vds / 2.0;
        (
            beta * core * clm,
            beta * vds * clm,
            beta * (vov - vds) * clm + beta * core * m.lambda,
        )
    } else {
        let core = vov * vov / 2.0;
        (beta * core * clm, beta * vov * clm, beta * core * m.lambda)
    };
    // Piccola conduttanza tra drain e source per non lasciare nodi isolati in interdizione.
    let id = id + GMIN_JUNCTION * vds;
    let gds = gds + GMIN_JUNCTION;

    // Derivate di Id (corrente che entra dal drain "efficace") rispetto a (Vd_eff, Vg, Vs_eff).
    let d = [gds, gm, -(gm + gds)];
    let (cur, g) = if !reversed {
        ([id, 0.0, -id], [d, [0.0; 3], [-d[0], -d[1], -d[2]]])
    } else {
        // Il drain efficace è il source fisico: si scambiano righe e colonne 0 e 2.
        let d_phys = [d[2], d[1], d[0]];
        (
            [-id, 0.0, id],
            [[-d_phys[0], -d_phys[1], -d_phys[2]], [0.0; 3], d_phys],
        )
    };
    ThreeTerminal {
        currents: [sign * cur[0], 0.0, sign * cur[2]],
        g,
    }
}

/// Saturazione graduale dell'uscita dell'op-amp: restituisce (Vout, dVout/dy), dove `y` è
/// l'uscita che avrebbe un amplificatore senza limiti.
pub fn opamp_limit(m: &OpAmpModel, y: f64) -> (f64, f64) {
    let mid = (m.v_out_max + m.v_out_min) / 2.0;
    let half = ((m.v_out_max - m.v_out_min) / 2.0).max(1e-3);
    let t = ((y - mid) / half).tanh();
    (mid + half * t, 1.0 - t * t)
}

/// Limitazione del passo di Newton sulla tensione gate-source dei MOSFET.
pub fn limit_gate(v_new: f64, v_old: f64) -> f64 {
    const MAX_STEP: f64 = 1.0;
    v_old + (v_new - v_old).clamp(-MAX_STEP, MAX_STEP)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NPN: BjtModel = BjtModel {
        polarity: BjtPolarity::Npn,
        saturation_current: 1e-14,
        beta_forward: 100.0,
        beta_reverse: 1.0,
        early_voltage: 50.0,
        darlington: None,
    };

    /// Le derivate analitiche coincidono con quelle numeriche.
    fn check_jacobian(f: impl Fn([f64; 3]) -> ThreeTerminal, v: [f64; 3]) {
        let base = f(v);
        for j in 0..3 {
            let h = 1e-7;
            let mut vp = v;
            vp[j] += h;
            let p = f(vp);
            for i in 0..3 {
                let numeric = (p.currents[i] - base.currents[i]) / h;
                let analytic = base.g[i][j];
                let tol = 1e-4 * analytic.abs().max(numeric.abs()) + 1e-9;
                assert!(
                    (numeric - analytic).abs() <= tol,
                    "g[{i}][{j}]: analitica {analytic}, numerica {numeric}"
                );
            }
        }
    }

    #[test]
    fn bjt_derivate() {
        let f = |v: [f64; 3]| bjt(&NPN, v[1] - v[2], v[1] - v[0]);
        check_jacobian(f, [5.0, 0.65, 0.0]);
        check_jacobian(f, [0.1, 0.7, 0.0]);
        let pnp = BjtModel {
            polarity: BjtPolarity::Pnp,
            ..NPN
        };
        check_jacobian(|v| bjt(&pnp, v[1] - v[2], v[1] - v[0]), [0.0, 4.35, 5.0]);
    }

    #[test]
    fn bjt_kirchhoff_e_beta() {
        let t = bjt(&NPN, 0.65, -5.0);
        assert!((t.currents.iter().sum::<f64>()).abs() < 1e-15);
        let beta = t.currents[0] / t.currents[1];
        assert!(beta > 100.0 && beta < 115.0, "β = {beta}");
    }

    #[test]
    fn mosfet_derivate_e_regioni() {
        let n = MosfetModel {
            channel: MosChannel::N,
            threshold: 2.0,
            transconductance: 0.1,
            lambda: 0.02,
        };
        let f = |v: [f64; 3]| mosfet(&n, v);
        check_jacobian(f, [5.0, 4.0, 0.0]); // saturazione
        check_jacobian(f, [0.5, 5.0, 0.0]); // zona lineare
        check_jacobian(f, [0.0, 5.0, 0.5]); // drain e source scambiati
                                            // Saturazione: Id = β/2·(Vgs − VTO)²·(1 + λ·Vds) = 0,05·4·1,1 = 0,22 A
        let id = mosfet(&n, [5.0, 4.0, 0.0]).currents[0];
        assert!((id - 0.22).abs() < 1e-9, "Id = {id}");
        let p = MosfetModel {
            channel: MosChannel::P,
            ..n
        };
        check_jacobian(|v| mosfet(&p, v), [0.0, 1.0, 5.0]);
        assert!(mosfet(&p, [0.0, 1.0, 5.0]).currents[0] < 0.0);
    }
}
