//! La fisica della fibra ottica: attenuazione in funzione della lunghezza d'onda
//! (Rayleigh, assorbimento infrarosso, picco dell'acqua), finestre e bande, apertura
//! numerica, frequenza normalizzata V e numero di modi, dispersione cromatica e modale.
//!
//! Lunghezze d'onda in nanometri, distanze in km, tempi in picosecondi dove non detto.

/// Un modello d'attenuazione: α(λ) = A/λ⁴ + B + IR(λ) + picco OH a 1383 nm (dB/km, λ in µm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attenuation {
    /// Coefficiente di Rayleigh (dB/km·µm⁴): più drogaggio, più diffusione.
    pub rayleigh: f64,
    /// Perdite per imperfezioni, costanti (dB/km).
    pub floor: f64,
    /// Altezza del picco dell'acqua a 1383 nm (dB/km); quasi zero nelle fibre "low water
    /// peak" (G.652.D).
    pub oh_peak: f64,
}

impl Attenuation {
    pub fn db_per_km(&self, lambda_nm: f64) -> f64 {
        let l = lambda_nm / 1000.0;
        let rayleigh = self.rayleigh / l.powi(4);
        // Assorbimento infrarosso della silice (coda della vibrazione Si–O).
        let ir = 7.81e11 * (-48.48 / l).exp();
        // Assorbimento ultravioletto, trascurabile sopra 800 nm ma presente.
        let uv = 1.1e-3 * (4.67 / l).exp() * 1e-3;
        // Picco OH: armonica a 1383 nm e una minore a 1240 nm.
        let oh = self.oh_peak * (-((lambda_nm - 1383.0) / 18.0).powi(2)).exp()
            + 0.08 * self.oh_peak * (-((lambda_nm - 1240.0) / 15.0).powi(2)).exp();
        rayleigh + self.floor + ir + uv + oh
    }
}

/// Le bande ottiche ITU (nm) e la prima finestra a 850 nm.
pub const BANDS: [(&str, f64, f64); 7] = [
    ("850", 820.0, 880.0),
    ("O", 1260.0, 1360.0),
    ("E", 1360.0, 1460.0),
    ("S", 1460.0, 1530.0),
    ("C", 1530.0, 1565.0),
    ("L", 1565.0, 1625.0),
    ("U", 1625.0, 1675.0),
];

/// Apertura numerica con gli indici del nucleo e del mantello.
pub fn numerical_aperture(n_core: f64, n_clad: f64) -> f64 {
    (n_core * n_core - n_clad * n_clad).max(0.0).sqrt()
}

/// Il semiangolo del cono d'accettazione in aria (gradi).
pub fn acceptance_deg(na: f64) -> f64 {
    na.min(1.0).asin().to_degrees()
}

/// La frequenza normalizzata V = 2π·a·NA/λ (a = raggio del nucleo).
pub fn v_number(core_um: f64, na: f64, lambda_nm: f64) -> f64 {
    2.0 * std::f64::consts::PI * (core_um / 2.0) * na / (lambda_nm / 1000.0)
}

/// Il valore di V sotto il quale passa un solo modo (LP01).
pub const V_SINGLE: f64 = 2.405;

/// La lunghezza d'onda di taglio (nm): sopra, la fibra è monomodale.
pub fn cutoff_nm(core_um: f64, na: f64) -> f64 {
    2.0 * std::f64::consts::PI * (core_um / 2.0) * na / V_SINGLE * 1000.0
}

/// Il numero approssimato di modi guidati: V²/2 a gradino, V²/4 a indice graduale.
pub fn modes(v: f64, graded: bool) -> f64 {
    if v < V_SINGLE {
        1.0
    } else if graded {
        v * v / 4.0
    } else {
        v * v / 2.0
    }
}

/// Il diametro del campo modale di una monomodale (formula di Marcuse), µm.
pub fn mode_field_um(core_um: f64, v: f64) -> f64 {
    core_um * (0.65 + 1.619 / v.powf(1.5) + 2.879 / v.powi(6))
}

/// La dispersione cromatica di una fibra G.652 (ps/(nm·km)):
/// D(λ) = S0/4 · (λ − λ0⁴/λ³).
pub fn chromatic_dispersion(lambda_nm: f64, lambda0: f64, s0: f64) -> f64 {
    s0 / 4.0 * (lambda_nm - lambda0.powi(4) / lambda_nm.powi(3))
}

/// L'allargamento per dispersione cromatica (ps): |D|·L·Δλ.
pub fn chromatic_spread_ps(d: f64, km: f64, width_nm: f64) -> f64 {
    d.abs() * km * width_nm
}

/// L'allargamento per dispersione modale di una multimodale (ps), dalla banda modale
/// efficace EMB (MHz·km): la banda del tratto è EMB/L e un impulso gaussiano con banda
/// B a −3 dB ha σ ≈ 0,187/B.
pub fn modal_spread_ps(emb_mhz_km: f64, km: f64) -> f64 {
    if emb_mhz_km <= 0.0 {
        return 0.0;
    }
    let bw_hz = emb_mhz_km * 1e6 / km.max(1e-6);
    0.187 / bw_hz * 1e12
}

/// Il bit rate massimo (bit/s) con un allargamento RMS `sigma_ps` per impulsi NRZ, con la
/// regola σ ≤ T/4 (penalità di circa 1 dB).
pub fn max_rate(sigma_ps: f64) -> f64 {
    if sigma_ps <= 0.0 {
        f64::INFINITY
    } else {
        0.25 / (sigma_ps * 1e-12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMF: Attenuation = Attenuation {
        rayleigh: 0.85,
        floor: 0.03,
        oh_peak: 0.0,
    };

    #[test]
    fn attenuazione_monomodale() {
        // SMF-28 Ultra: ≤ 0,32 dB/km a 1310, ≤ 0,18–0,20 a 1550.
        let a1310 = SMF.db_per_km(1310.0);
        let a1550 = SMF.db_per_km(1550.0);
        assert!((a1310 - 0.32).abs() < 0.03, "{a1310}");
        assert!((a1550 - 0.19).abs() < 0.03, "{a1550}");
        // Il minimo è vicino a 1550.
        let min = (1200..1700)
            .step_by(5)
            .map(|l| (l, SMF.db_per_km(l as f64)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(min.0 > 1500 && min.0 < 1620, "{min:?}");
    }

    #[test]
    fn modi() {
        // 9/125 a 1310 nm con NA efficace 0,12: monomodale; taglio sotto 1310.
        let v = v_number(8.2, 0.12, 1310.0);
        assert!(v < V_SINGLE, "{v}");
        assert!(cutoff_nm(8.2, 0.12) < 1310.0);
        // 50/125 NA 0,2 a 850 nm: centinaia di modi.
        let v = v_number(50.0, 0.2, 850.0);
        assert!(modes(v, true) > 100.0);
        let mfd = mode_field_um(8.2, v_number(8.2, 0.12, 1310.0));
        assert!(mfd > 8.5 && mfd < 10.5, "{mfd}");
    }

    #[test]
    fn dispersione() {
        // G.652: circa 17 ps/(nm·km) a 1550, zero a λ0.
        let d = chromatic_dispersion(1550.0, 1312.0, 0.092);
        assert!((d - 17.0).abs() < 1.5, "{d}");
        assert!(chromatic_dispersion(1312.0, 1312.0, 0.092).abs() < 1e-9);
        // OM3, 300 m: σ ≈ 28 ps.
        let s = modal_spread_ps(2000.0, 0.3);
        assert!((s - 28.0).abs() < 1.0, "{s}");
    }
}
