//! Il catalogo dei cavi e dei connettori.
//!
//! Le attenuazioni sono quelle dei datasheet (valori tipici a 20 °C, nuovo): il modello
//! k1·√f + k2·f viene ricavato dai punti con i minimi quadrati, così si legge il cavo
//! a qualunque frequenza della sua banda. Per i cavi LMR il costruttore dà direttamente
//! la formula; per i cavi dati in categoria si usano i limiti della norma
//! ANSI/TIA-568.2-D, che ogni cavo certificato deve rispettare. I prezzi al metro sono
//! indicativi (rivenditori europei, 2026) e servono solo a confrontare i cavi tra loro.

use electron_rf::tline::LossModel;

/// La famiglia del cavo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CableKind {
    Coax,
    /// Doppino ritorto (cavo dati a 4 coppie).
    TwistedPair,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cable {
    pub name: &'static str,
    pub maker: &'static str,
    pub kind: CableKind,
    pub z0: f64,
    /// Fattore di velocità v/c.
    pub vf: f64,
    /// Diametro esterno (mm).
    pub od_mm: f64,
    /// Punti del datasheet: (MHz, dB/100 m).
    pub loss: &'static [(f64, f64)],
    /// Frequenza massima d'uso (Hz).
    pub f_max: f64,
    /// Potenza massima continua: (MHz, W). Vuoto se il datasheet non la dà.
    pub power: &'static [(f64, f64)],
    /// Guaina adatta all'esterno (PE o PVC resistente agli UV).
    pub outdoor: bool,
    /// Raggio minimo di curvatura (mm), una sola piega.
    pub bend_mm: f64,
    /// Prezzo indicativo (€/m).
    pub eur_m: f64,
    /// Struttura in breve: conduttore, dielettrico, schermo.
    pub build: &'static str,
    /// Dove si usa.
    pub uses: &'static str,
    /// Da dove vengono i dati.
    pub source: &'static str,
}

impl Cable {
    pub fn model(&self) -> LossModel {
        LossModel::fit(self.loss)
    }

    /// dB/100 m alla frequenza `f` (Hz).
    pub fn db_per_100m(&self, f: f64) -> f64 {
        self.model().db_per_100m(f)
    }

    /// La potenza massima a `f`, interpolata in scala log-log tra i punti del datasheet
    /// (fuori dai punti scala come 1/√f, perché a scaldare è soprattutto il rame).
    pub fn max_power(&self, f: f64) -> Option<f64> {
        let p = self.power;
        if p.is_empty() {
            return None;
        }
        let mhz = f / 1e6;
        if mhz <= p[0].0 {
            return Some(p[0].1 * (p[0].0 / mhz).sqrt());
        }
        let last = p[p.len() - 1];
        if mhz >= last.0 {
            return Some(last.1 * (last.0 / mhz).sqrt());
        }
        for w in p.windows(2) {
            let ((f0, p0), (f1, p1)) = (w[0], w[1]);
            if mhz >= f0 && mhz <= f1 {
                let t = (mhz / f0).ln() / (f1 / f0).ln();
                return Some((p0.ln() + t * (p1 / p0).ln()).exp());
            }
        }
        None
    }
}

/// I punti dei cavi in categoria dai limiti TIA-568.2-D per il cavo (dB/100 m):
/// k1·√f + k2·f + k3/√f.
const fn tia(k1: f64, k2: f64, k3: f64, f: f64) -> f64 {
    // Senza sqrt in const fn: f è sempre un quadrato perfetto qui sotto.
    let r = match f as u32 {
        1 => 1.0,
        4 => 2.0,
        16 => 4.0,
        64 => 8.0,
        100 => 10.0,
        144 => 12.0,
        256 => 16.0,
        400 => 20.0,
        _ => 0.0,
    };
    k1 * r + k2 * f + k3 / r
}

const CAT5E: [(f64, f64); 5] = [
    (4.0, tia(1.967, 0.023, 0.05, 4.0)),
    (16.0, tia(1.967, 0.023, 0.05, 16.0)),
    (64.0, tia(1.967, 0.023, 0.05, 64.0)),
    (100.0, tia(1.967, 0.023, 0.05, 100.0)),
    (144.0, tia(1.967, 0.023, 0.05, 144.0)),
];
const CAT6: [(f64, f64); 5] = [
    (4.0, tia(1.808, 0.017, 0.2, 4.0)),
    (16.0, tia(1.808, 0.017, 0.2, 16.0)),
    (100.0, tia(1.808, 0.017, 0.2, 100.0)),
    (144.0, tia(1.808, 0.017, 0.2, 144.0)),
    (256.0, tia(1.808, 0.017, 0.2, 256.0)),
];
const CAT6A: [(f64, f64); 5] = [
    (4.0, tia(1.82, 0.0091, 0.25, 4.0)),
    (16.0, tia(1.82, 0.0091, 0.25, 16.0)),
    (100.0, tia(1.82, 0.0091, 0.25, 100.0)),
    (256.0, tia(1.82, 0.0091, 0.25, 256.0)),
    (400.0, tia(1.82, 0.0091, 0.25, 400.0)),
];

/// LMR: la formula del costruttore k1·√f + k2·f in dB/100 ft, convertita in dB/100 m.
const fn lmr(k1: f64, k2: f64, f: f64, sq: f64) -> (f64, f64) {
    (f, 3.2808 * (k1 * sq + k2 * f))
}

pub const CABLES: &[Cable] = &[
    Cable {
        name: "RG-174",
        maker: "MIL-C-17 (vari)",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.66,
        od_mm: 2.8,
        loss: &[(144.0, 34.0), (432.0, 60.0), (1296.0, 110.0)],
        f_max: 3e9,
        power: &[(144.0, 95.0), (1296.0, 30.0)],
        outdoor: false,
        bend_mm: 15.0,
        eur_m: 0.6,
        build: "anima in acciaio ramato 7×0,16 mm, PE pieno, treccia, guaina PVC",
        uses: "pigtail corti dentro gli apparati, GPS, moduli",
        source: "Dati tipici RG-174/U (tabella SV1BSX)",
    },
    Cable {
        name: "RG-58 C/U",
        maker: "MIL-C-17 (vari)",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.66,
        od_mm: 5.0,
        loss: &[(50.0, 11.0), (144.0, 20.0), (432.0, 40.0), (1296.0, 90.0)],
        f_max: 3e9,
        power: &[(144.0, 240.0), (432.0, 90.0), (1296.0, 49.0)],
        outdoor: false,
        bend_mm: 25.0,
        eur_m: 0.8,
        build: "anima a trefoli 0,9 mm, PE pieno, treccia, guaina PVC",
        uses: "laboratorio, HF, tratti corti in VHF; troppo dissipativo sopra 1 GHz",
        source: "Dati tipici RG-58 C/U (tabella SV1BSX)",
    },
    Cable {
        name: "H155",
        maker: "Belden",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.80,
        od_mm: 5.4,
        loss: &[
            (50.0, 6.9),
            (100.0, 9.1),
            (400.0, 18.0),
            (1000.0, 29.6),
            (2400.0, 49.1),
            (6000.0, 86.5),
        ],
        f_max: 6e9,
        power: &[(144.0, 240.0), (432.0, 90.0), (1296.0, 49.0)],
        outdoor: false,
        bend_mm: 25.0,
        eur_m: 1.5,
        build: "anima a trefoli, PE espanso, nastro + treccia, guaina PVC (esiste la versione PE)",
        uses: "il sostituto a bassa perdita dell'RG-58: Wi-Fi, LTE, ISM in interni",
        source: "Belden H155A00, scheda tecnica",
    },
    Cable {
        name: "LMR-240",
        maker: "Times Microwave",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.84,
        od_mm: 6.1,
        loss: &[
            lmr(0.24208, 0.00033, 100.0, 10.0),
            lmr(0.24208, 0.00033, 400.0, 20.0),
            lmr(0.24208, 0.00033, 900.0, 30.0),
            lmr(0.24208, 0.00033, 2500.0, 50.0),
            lmr(0.24208, 0.00033, 6400.0, 80.0),
        ],
        f_max: 6e9,
        power: &[(150.0, 600.0), (900.0, 230.0), (2500.0, 140.0)],
        outdoor: true,
        bend_mm: 19.0,
        eur_m: 2.5,
        build: "anima in alluminio ramato, PE espanso, nastro + treccia, guaina PE",
        uses: "discese corte all'esterno, jumper tra radio e antenna",
        source: "Times Microwave LMR-240, formula del costruttore",
    },
    Cable {
        name: "Aircell 7",
        maker: "SSB-Electronic",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.83,
        od_mm: 7.3,
        loss: &[(50.0, 4.8), (144.0, 7.9), (432.0, 14.1), (1296.0, 26.1)],
        f_max: 6e9,
        power: &[(50.0, 1000.0), (144.0, 800.0), (1296.0, 190.0)],
        outdoor: true,
        bend_mm: 25.0,
        eur_m: 2.8,
        build: "anima a trefoli, PE espanso a celle, nastro + treccia, guaina PVC UV",
        uses: "discese flessibili di media lunghezza, radioamatori, LoRa",
        source: "SSB Aircell 7, scheda tecnica",
    },
    Cable {
        name: "LMR-400",
        maker: "Times Microwave",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.85,
        od_mm: 10.3,
        loss: &[
            lmr(0.12229, 0.00026, 100.0, 10.0),
            lmr(0.12229, 0.00026, 400.0, 20.0),
            lmr(0.12229, 0.00026, 900.0, 30.0),
            lmr(0.12229, 0.00026, 2500.0, 50.0),
            lmr(0.12229, 0.00026, 6400.0, 80.0),
        ],
        f_max: 6e9,
        power: &[(150.0, 1400.0), (900.0, 500.0), (2500.0, 300.0)],
        outdoor: true,
        bend_mm: 25.4,
        eur_m: 4.5,
        build: "anima in alluminio ramato 2,74 mm, PE espanso, nastro + treccia, guaina PE",
        uses: "il cavo standard delle discese d'antenna: gateway LoRa, ponti, celle",
        source: "Times Microwave LMR-400, formula del costruttore",
    },
    Cable {
        name: "Ecoflex 10",
        maker: "SSB-Electronic",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.85,
        od_mm: 10.2,
        loss: &[
            (10.0, 1.2),
            (100.0, 4.0),
            (500.0, 9.6),
            (1000.0, 14.2),
            (2400.0, 23.6),
            (6000.0, 41.5),
        ],
        f_max: 6e9,
        power: &[
            (10.0, 3960.0),
            (100.0, 1210.0),
            (1000.0, 350.0),
            (2000.0, 230.0),
            (6000.0, 120.0),
        ],
        outdoor: true,
        bend_mm: 40.0,
        eur_m: 4.0,
        build: "anima a trefoli in rame, PE espanso a celle, foglio + treccia, guaina PVC UV",
        uses: "come l'LMR-400 ma più flessibile: discese su tralicci e pali",
        source: "SSB Ecoflex 10, scheda tecnica",
    },
    Cable {
        name: "RG-213/U",
        maker: "MIL-C-17 (vari)",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.66,
        od_mm: 10.3,
        loss: &[(50.0, 4.3), (144.0, 8.2), (432.0, 15.0), (1296.0, 26.0)],
        f_max: 3e9,
        power: &[(144.0, 800.0), (432.0, 290.0)],
        outdoor: true,
        bend_mm: 50.0,
        eur_m: 2.5,
        build: "anima a 7 trefoli 2,26 mm, PE pieno, treccia, guaina PVC non contaminante",
        uses: "HF e VHF ad alta potenza, robusto e diffuso",
        source: "Dati tipici RG-213/U (tabella SV1BSX)",
    },
    Cable {
        name: "Ecoflex 15",
        maker: "SSB-Electronic",
        kind: CableKind::Coax,
        z0: 50.0,
        vf: 0.86,
        od_mm: 14.6,
        loss: &[(50.0, 1.96), (144.0, 3.4), (432.0, 6.1), (1296.0, 11.4)],
        f_max: 6e9,
        power: &[(144.0, 1800.0)],
        outdoor: true,
        bend_mm: 60.0,
        eur_m: 8.0,
        build: "anima in rame 4,7 mm, PE espanso a celle, foglio + treccia, guaina PVC UV",
        uses: "discese lunghe e ripetitori: meno di mezzo dB ogni 10 m in UHF",
        source: "SSB Ecoflex 15, scheda tecnica",
    },
    Cable {
        name: "RG-6 (1694A)",
        maker: "Belden",
        kind: CableKind::Coax,
        z0: 75.0,
        vf: 0.82,
        od_mm: 6.99,
        loss: &[(55.0, 5.2), (211.0, 9.8), (1000.0, 21.3), (2250.0, 32.1)],
        f_max: 3e9,
        power: &[],
        outdoor: true,
        bend_mm: 70.0,
        eur_m: 0.9,
        build: "anima in rame pieno 1,02 mm, PE espanso a gas, foglio + treccia 95 %",
        uses: "TV digitale terrestre, satellite (IF 950–2150 MHz), video SDI",
        source: "Belden 1694A, scheda tecnica",
    },
    Cable {
        name: "Cat 5e U/UTP",
        maker: "TIA-568.2-D",
        kind: CableKind::TwistedPair,
        z0: 100.0,
        vf: 0.69,
        od_mm: 5.2,
        loss: &CAT5E,
        f_max: 100e6,
        power: &[],
        outdoor: false,
        bend_mm: 21.0,
        eur_m: 0.4,
        build: "4 coppie ritorte 24 AWG, senza schermo",
        uses: "Ethernet fino a 1 e 2,5 Gbit/s",
        source: "Limiti del cavo, ANSI/TIA-568.2-D",
    },
    Cable {
        name: "Cat 6 U/UTP",
        maker: "TIA-568.2-D",
        kind: CableKind::TwistedPair,
        z0: 100.0,
        vf: 0.68,
        od_mm: 6.2,
        loss: &CAT6,
        f_max: 250e6,
        power: &[],
        outdoor: false,
        bend_mm: 25.0,
        eur_m: 0.6,
        build: "4 coppie ritorte 23 AWG con separatore a croce",
        uses: "Ethernet fino a 5 Gbit/s; 10 Gbit/s solo fino a 55 m",
        source: "Limiti del cavo, ANSI/TIA-568.2-D",
    },
    Cable {
        name: "Cat 6A U/FTP",
        maker: "TIA-568.2-D",
        kind: CableKind::TwistedPair,
        z0: 100.0,
        vf: 0.68,
        od_mm: 7.2,
        loss: &CAT6A,
        f_max: 500e6,
        power: &[],
        outdoor: false,
        bend_mm: 30.0,
        eur_m: 1.1,
        build: "4 coppie 23 AWG, ogni coppia schermata con un foglio",
        uses: "10GBASE-T fino a 100 m, PoE++ con meno riscaldamento",
        source: "Limiti del cavo, ANSI/TIA-568.2-D",
    },
];

/// I connettori.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Connector {
    pub name: &'static str,
    pub z0: f64,
    /// Frequenza massima d'uso (Hz).
    pub f_max: f64,
    /// Perdita di una coppia accoppiata: k·√f(GHz) dB.
    pub k_loss: f64,
    /// Diametri di cavo che accetta (mm).
    pub od: (f64, f64),
    pub outdoor: bool,
    pub note: &'static str,
}

impl Connector {
    pub fn loss(&self, f: f64) -> f64 {
        self.k_loss * (f / 1e9).sqrt()
    }
}

pub const CONNECTORS: &[Connector] = &[
    Connector {
        name: "N",
        z0: 50.0,
        f_max: 11e9,
        k_loss: 0.06,
        od: (4.9, 15.0),
        outdoor: true,
        note: "a vite, con guarnizione: il connettore da esterno per antenne e discese",
    },
    Connector {
        name: "SMA",
        z0: 50.0,
        f_max: 18e9,
        k_loss: 0.06,
        od: (2.5, 6.2),
        outdoor: false,
        note: "piccolo, a vite: moduli, radio e antenne da interno; all'aperto va nastrato",
    },
    Connector {
        name: "BNC",
        z0: 50.0,
        f_max: 4e9,
        k_loss: 0.1,
        od: (2.5, 7.5),
        outdoor: false,
        note: "a baionetta: strumenti da laboratorio",
    },
    Connector {
        name: "UHF (PL-259)",
        z0: 50.0,
        f_max: 300e6,
        k_loss: 0.2,
        od: (5.0, 10.5),
        outdoor: false,
        note: "non ha impedenza costante: va bene solo in HF e VHF",
    },
    Connector {
        name: "F",
        z0: 75.0,
        f_max: 3e9,
        k_loss: 0.1,
        od: (6.0, 7.5),
        outdoor: true,
        note: "a compressione, il connettore della TV e del satellite",
    },
    Connector {
        name: "RJ45",
        z0: 100.0,
        f_max: 500e6,
        k_loss: 0.0,
        od: (4.0, 8.5),
        outdoor: false,
        note: "la presa e la spina delle reti dati (perdite nel conto del canale)",
    },
];

/// Il connettore adatto al cavo e alla frequenza: per l'esterno preferisce quello con la
/// guarnizione, poi quello con meno perdita.
pub fn connector_for(cable: &Cable, f: f64, outdoor: bool) -> Option<&'static Connector> {
    let mut ok: Vec<&Connector> = CONNECTORS
        .iter()
        .filter(|c| {
            c.z0 == cable.z0 && c.f_max >= f && cable.od_mm >= c.od.0 && cable.od_mm <= c.od.1
        })
        .collect();
    ok.sort_by(|a, b| {
        let ka = (outdoor && !a.outdoor, a.loss(f));
        let kb = (outdoor && !b.outdoor, b.loss(f));
        ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
    });
    ok.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cable(n: &str) -> &'static Cable {
        CABLES.iter().find(|c| c.name == n).unwrap()
    }

    #[test]
    fn perdite_dai_datasheet() {
        // LMR-400 a 2,4 GHz: 6,6 dB/100 ft ≈ 21,7 dB/100 m.
        let l = cable("LMR-400").db_per_100m(2.4e9);
        assert!((l - 21.7).abs() < 0.5, "{l}");
        // Ecoflex 10 a 2,4 GHz: 23,6 dB/100 m.
        let e = cable("Ecoflex 10").db_per_100m(2.4e9);
        assert!((e - 23.6).abs() < 1.5, "{e}");
        // Cat 6 a 250 MHz: 32,8 dB/100 m.
        let c = cable("Cat 6 U/UTP").db_per_100m(250e6);
        assert!((c - 32.8).abs() < 0.8, "{c}");
        // H155 a 6 GHz: 86,5 dB/100 m.
        let h = cable("H155").db_per_100m(6e9);
        assert!((h - 86.5).abs() < 4.0, "{h}");
    }

    #[test]
    fn potenza_interpolata() {
        let p = cable("Ecoflex 10").max_power(1e9).unwrap();
        assert!((p - 350.0).abs() < 1.0);
        assert!(cable("RG-6 (1694A)").max_power(1e9).is_none());
    }

    #[test]
    fn connettori() {
        assert_eq!(
            connector_for(cable("LMR-400"), 2.4e9, true).unwrap().name,
            "N"
        );
        assert_eq!(
            connector_for(cable("RG-174"), 1.5e9, false).unwrap().name,
            "SMA"
        );
        assert_eq!(
            connector_for(cable("RG-6 (1694A)"), 600e6, true)
                .unwrap()
                .name,
            "F"
        );
    }
}
