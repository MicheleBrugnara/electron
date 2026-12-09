//! Propagazione: quanto si attenua un segnale radio tra due antenne.
//!
//! Modelli in ordine di dettaglio:
//!
//! - **spazio libero** (Friis): `L = 20·log10(4πd/λ)`, la sola diluizione sferica;
//! - **due raggi**: raggio diretto più riflesso dal terreno. Oltre la distanza di
//!   incrocio `d_c = 4π·h_t·h_r/λ` l'attenuazione cresce di 40 dB per decade invece di 20;
//! - **log-distanza**: `L = L(1 m) + 10·n·log10(d)`, con l'esponente `n` misurato
//!   nell'ambiente (2 spazio libero, 2,7–3,5 città, 4–6 dentro gli edifici);
//! - **ITU-R P.1238** per gli interni: `L = 20·log10(f[MHz]) + N·log10(d) − 28` più le
//!   pareti attraversate;
//! - **Okumura-Hata** (150–1500 MHz) e **COST-231 Hata** (1500–2000 MHz) per le
//!   macrocelle cittadine, con l'altezza della stazione base e del terminale.
//!
//! I margini di evanescenza (fading) stimano quanto va tenuto da parte perché il
//! collegamento funzioni per una data percentuale di tempo o di posti.

use std::f64::consts::PI;

use crate::antenna::{free_space_loss_db, C0};

/// Il modello di attenuazione del percorso.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Model {
    FreeSpace,
    /// Terreno piano: altezze delle antenne in metri.
    TwoRay {
        ht: f64,
        hr: f64,
    },
    /// Esponente `n` dopo il primo metro.
    LogDistance {
        n: f64,
    },
    /// Interni secondo ITU-R P.1238: coefficiente `N` e pareti con la loro attenuazione.
    Indoor {
        n: f64,
        walls: u32,
        wall_db: f64,
    },
    /// Macrocella urbana (Hata o COST-231 secondo la frequenza). `big_city` per le
    /// metropoli, altrimenti città medio-piccola; `suburban` toglie la correzione dei
    /// sobborghi.
    Hata {
        hb: f64,
        hm: f64,
        suburban: bool,
    },
}

impl Model {
    pub fn label(&self) -> &'static str {
        match self {
            Model::FreeSpace => "Spazio libero (Friis)",
            Model::TwoRay { .. } => "Due raggi (terreno piano)",
            Model::LogDistance { .. } => "Log-distanza",
            Model::Indoor { .. } => "Interni ITU-R P.1238",
            Model::Hata {
                suburban: false, ..
            } => "Okumura-Hata urbano",
            Model::Hata { suburban: true, .. } => "Okumura-Hata suburbano",
        }
    }

    /// L'attenuazione (dB) a distanza `d` metri e frequenza `f` hertz.
    pub fn loss_db(&self, f: f64, d: f64) -> f64 {
        let d = d.max(0.1);
        let fs = free_space_loss_db(f, d);
        match *self {
            Model::FreeSpace => fs,
            Model::TwoRay { ht, hr } => {
                let dc = crossover(f, ht, hr);
                if d <= dc {
                    fs
                } else {
                    // Continuo in d_c: da lì 40 dB/decade.
                    free_space_loss_db(f, dc) + 40.0 * (d / dc).log10()
                }
            }
            Model::LogDistance { n } => {
                if d <= 1.0 {
                    fs
                } else {
                    free_space_loss_db(f, 1.0) + 10.0 * n * d.log10()
                }
            }
            Model::Indoor { n, walls, wall_db } => {
                let base = 20.0 * (f / 1e6).log10() + n * d.max(1.0).log10() - 28.0;
                base.max(fs) + walls as f64 * wall_db
            }
            Model::Hata { hb, hm, suburban } => hata(f, d, hb, hm, suburban).max(fs),
        }
    }

    /// Se il modello vale a questa frequenza e distanza (fuori dal campo si usa lo stesso,
    /// ma è un'estrapolazione).
    pub fn validity(&self, f: f64, d: f64) -> Option<&'static str> {
        match self {
            Model::Hata { .. } => {
                if !(150e6..=2000e6).contains(&f) {
                    Some("Hata vale tra 150 MHz e 2 GHz")
                } else if !(1000.0..=20_000.0).contains(&d) {
                    Some("Hata vale tra 1 e 20 km")
                } else {
                    None
                }
            }
            Model::Indoor { .. } if d > 100.0 => Some("P.1238 vale dentro un edificio (< 100 m)"),
            _ => None,
        }
    }

    /// La distanza (m) a cui l'attenuazione raggiunge `loss_db`, per bisezione sulla scala
    /// logaritmica tra 10 cm e 1000 km.
    pub fn range_for(&self, f: f64, loss_db: f64) -> f64 {
        let (mut lo, mut hi) = (0.1f64.ln(), 1e6f64.ln());
        if self.loss_db(f, hi.exp()) < loss_db {
            return hi.exp();
        }
        if self.loss_db(f, lo.exp()) > loss_db {
            return lo.exp();
        }
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if self.loss_db(f, mid.exp()) < loss_db {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (0.5 * (lo + hi)).exp()
    }
}

/// La distanza di incrocio del modello a due raggi (m).
pub fn crossover(f: f64, ht: f64, hr: f64) -> f64 {
    4.0 * PI * ht * hr * f / C0
}

/// Okumura-Hata / COST-231 Hata (dB), con `d` in metri.
pub fn hata(f: f64, d: f64, hb: f64, hm: f64, suburban: bool) -> f64 {
    let fm = f / 1e6;
    let dk = (d / 1000.0).max(0.01);
    let lf = fm.log10();
    // Correzione per l'altezza del terminale in una città medio-piccola.
    let a_hm = (1.1 * lf - 0.7) * hm - (1.56 * lf - 0.8);
    let urban = if fm <= 1500.0 {
        69.55 + 26.16 * lf - 13.82 * hb.log10() - a_hm + (44.9 - 6.55 * hb.log10()) * dk.log10()
    } else {
        46.3 + 33.9 * lf - 13.82 * hb.log10() - a_hm + (44.9 - 6.55 * hb.log10()) * dk.log10()
    };
    if suburban {
        urban - 2.0 * (fm / 28.0).log10().powi(2) - 5.4
    } else {
        urban
    }
}

/// Il raggio (m) della prima zona di Fresnel nel punto a distanza `d1` da un'antenna e
/// `d2` dall'altra.
pub fn fresnel_radius(f: f64, d1: f64, d2: f64) -> f64 {
    let lambda = C0 / f;
    (lambda * d1 * d2 / (d1 + d2)).sqrt()
}

/// Di quanto (m) la curvatura terrestre alza il terreno a metà di un collegamento lungo
/// `d` metri, con il raggio equivalente `k = 4/3` della rifrazione standard.
pub fn earth_bulge(d: f64) -> f64 {
    const R: f64 = 6_371_000.0;
    d * d / (8.0 * (4.0 / 3.0) * R)
}

/// Il tipo di evanescenza veloce (multipath).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fading {
    /// Collegamento in vista con antenne alte: solo l'ombra lenta.
    None,
    /// Rice: un raggio diretto forte più gli echi.
    Rician,
    /// Rayleigh: nessun raggio diretto, solo echi (città, interni).
    Rayleigh,
}

impl Fading {
    pub fn label(&self) -> &'static str {
        match self {
            Fading::None => "trascurabile (vista diretta)",
            Fading::Rician => "Rice (vista diretta + echi)",
            Fading::Rayleigh => "Rayleigh (solo echi)",
        }
    }

    /// Lo scarto tipo (dB) della potenza ricevuta dovuto agli echi. La potenza di un
    /// canale di Rayleigh, espressa in dB, ha scarto tipo 5,57 dB.
    pub fn sigma_db(&self) -> f64 {
        match self {
            Fading::None => 0.0,
            Fading::Rician => 2.5,
            Fading::Rayleigh => 5.57,
        }
    }
}

/// L'inversa della coda gaussiana: `x` tale che Q(x) = p.
pub fn q_inv(p: f64) -> f64 {
    let p = p.clamp(1e-15, 0.5);
    let (mut lo, mut hi) = (0.0, 9.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if q(mid) > p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// La coda della gaussiana normale: Q(x) = ½·erfc(x/√2).
pub fn q(x: f64) -> f64 {
    0.5 * erfc(x / std::f64::consts::SQRT_2)
}

/// La funzione d'errore complementare (Numerical Recipes, errore < 1,2·10⁻⁷).
pub fn erfc(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let r = t
        * (-z * z - 1.265_512_23
            + t * (1.000_023_68
                + t * (0.374_091_96
                    + t * (0.096_784_18
                        + t * (-0.186_288_06
                            + t * (0.278_868_07
                                + t * (-1.135_203_98
                                    + t * (1.488_515_87
                                        + t * (-0.822_152_23 + t * 0.170_872_77)))))))))
            .exp();
    if x >= 0.0 {
        r
    } else {
        2.0 - r
    }
}

/// Il margine di evanescenza (dB) per avere il segnale sopra la soglia con probabilità
/// `availability` (0,99 = 99 %): ombra lenta lognormale di scarto `shadow_db` più gli
/// echi, approssimati come un'altra variabile lognormale indipendente.
pub fn fade_margin(availability: f64, shadow_db: f64, fading: Fading) -> f64 {
    let sigma = (shadow_db.powi(2) + fading.sigma_db().powi(2)).sqrt();
    sigma * q_inv(1.0 - availability)
}

/// Il margine esatto per il solo Rayleigh: P(potenza < media/M) = 1 − e^(−1/M).
pub fn rayleigh_margin(availability: f64) -> f64 {
    let p = (1.0 - availability).clamp(1e-12, 0.999);
    -10.0 * (-(1.0 - p).ln()).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spazio_libero_a_2_4_ghz() {
        // 40 dB a un metro, 100 dB a un chilometro.
        let l1 = Model::FreeSpace.loss_db(2.4e9, 1.0);
        assert!((l1 - 40.05).abs() < 0.1, "{l1}");
        let l = Model::FreeSpace.loss_db(2.4e9, 1000.0);
        assert!((l - 100.05).abs() < 0.1, "{l}");
    }

    #[test]
    fn due_raggi_quaranta_db_per_decade() {
        let m = Model::TwoRay { ht: 2.0, hr: 2.0 };
        let dc = crossover(868e6, 2.0, 2.0);
        let a = m.loss_db(868e6, dc * 10.0);
        let b = m.loss_db(868e6, dc * 100.0);
        assert!((b - a - 40.0).abs() < 1e-6);
    }

    #[test]
    fn hata_come_nei_libri() {
        // 900 MHz, hb 30 m, hm 1,5 m, 1 km: circa 126 dB in città media.
        let l = hata(900e6, 1000.0, 30.0, 1.5, false);
        assert!((l - 126.4).abs() < 1.0, "{l}");
    }

    #[test]
    fn la_portata_inverte_l_attenuazione() {
        let m = Model::LogDistance { n: 3.0 };
        let d = m.range_for(868e6, 120.0);
        assert!((m.loss_db(868e6, d) - 120.0).abs() < 0.01);
    }

    #[test]
    fn margini_noti() {
        // Rayleigh al 99 %: 20 dB.
        assert!((rayleigh_margin(0.99) - 20.0).abs() < 0.05);
        // Q⁻¹(0,01) = 2,326.
        assert!((q_inv(0.01) - 2.326).abs() < 0.002);
        assert!((fade_margin(0.9, 8.0, Fading::None) - 8.0 * 1.2816).abs() < 0.01);
    }

    #[test]
    fn fresnel_a_metà_strada() {
        // 2,4 GHz, 1 km: r1 ≈ 5,6 m.
        let r = fresnel_radius(2.4e9, 500.0, 500.0);
        assert!((r - 5.59).abs() < 0.05, "{r}");
    }
}
