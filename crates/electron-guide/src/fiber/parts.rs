//! Il catalogo: tipi di fibra e moduli ricetrasmettitori SFP, SFP+, SFP28 e QSFP28.
//!
//! Le fibre riportano i valori di progetto del cavo (ITU-T G.652.D, ANSI/TIA-568.3-D) e,
//! per confronto, quelli della fibra nuda di un datasheet. I moduli riportano potenze e
//! sensibilità medie dei datasheet Cisco (che seguono le clausole IEEE 802.3); per le
//! portate sulle multimodali valgono le tabelle IEEE, che contengono già la dispersione
//! modale. I prezzi sono quelli indicativi dei moduli compatibili (2026), utili solo per
//! confrontare.

use super::physics::Attenuation;

/// Il tipo di fibra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fiber {
    pub id: &'static str,
    pub name: &'static str,
    pub single_mode: bool,
    /// Diametro del nucleo (µm).
    pub core_um: f64,
    pub na: f64,
    /// Indice graduale (le multimodali moderne) o a gradino.
    pub graded: bool,
    /// Attenuazione di progetto del cavo a 850, 1310 e 1550 nm (dB/km).
    pub cabled: [f64; 3],
    /// Il modello della fibra nuda (curva in lunghezza d'onda).
    pub bare: Attenuation,
    /// Banda modale efficace a 850 nm (MHz·km), 0 per le monomodali.
    pub emb_850: f64,
    /// Colore della guaina secondo TIA-598.
    pub jacket: &'static str,
    /// Prezzo indicativo di un cavo da 4 fibre da esterno (€/m).
    pub eur_m: f64,
    pub note: &'static str,
    pub source: &'static str,
}

impl Fiber {
    /// L'attenuazione di progetto del cavo alla lunghezza d'onda (dB/km).
    pub fn cabled_at(&self, lambda_nm: f64) -> f64 {
        if lambda_nm < 1000.0 {
            self.cabled[0]
        } else if lambda_nm < 1450.0 {
            self.cabled[1]
        } else {
            self.cabled[2]
        }
    }
}

pub const FIBERS: &[Fiber] = &[
    Fiber {
        id: "OS2",
        name: "OS2 · monomodale G.652.D 9/125",
        single_mode: true,
        core_um: 8.2,
        // L'apertura efficace della SMF-28 (0,14 è quella misurata in campo lontano).
        na: 0.12,
        graded: false,
        cabled: [f64::NAN, 0.4, 0.3],
        bare: Attenuation {
            rayleigh: 0.85,
            floor: 0.03,
            oh_peak: 0.0,
        },
        emb_850: 0.0,
        jacket: "giallo",
        eur_m: 0.9,
        note: "la fibra di tutte le reti geografiche: fino a 80 km e oltre, a bassa perdita \
               dell'acqua (G.652.D), quindi usabile anche a 1383 nm",
        source: "ITU-T G.652.D (cavo); Corning SMF-28 Ultra (fibra nuda)",
    },
    Fiber {
        id: "OM1",
        name: "OM1 · multimodale 62,5/125",
        single_mode: false,
        core_um: 62.5,
        na: 0.275,
        graded: true,
        cabled: [3.5, 1.5, f64::NAN],
        bare: Attenuation {
            rayleigh: 1.45,
            floor: 0.15,
            oh_peak: 0.6,
        },
        emb_850: 200.0,
        jacket: "arancione",
        eur_m: 1.2,
        note: "la multimodale storica degli anni '90: la trovi negli edifici vecchi",
        source: "ANSI/TIA-568.3-D, ISO/IEC 11801",
    },
    Fiber {
        id: "OM2",
        name: "OM2 · multimodale 50/125",
        single_mode: false,
        core_um: 50.0,
        na: 0.2,
        graded: true,
        cabled: [3.0, 1.5, f64::NAN],
        bare: Attenuation {
            rayleigh: 1.25,
            floor: 0.12,
            oh_peak: 0.5,
        },
        emb_850: 500.0,
        jacket: "arancione",
        eur_m: 1.2,
        note: "50 µm senza ottimizzazione per i laser VCSEL",
        source: "ANSI/TIA-568.3-D, ISO/IEC 11801",
    },
    Fiber {
        id: "OM3",
        name: "OM3 · multimodale 50/125 per laser",
        single_mode: false,
        core_um: 50.0,
        na: 0.2,
        graded: true,
        cabled: [3.0, 1.5, f64::NAN],
        bare: Attenuation {
            rayleigh: 1.2,
            floor: 0.1,
            oh_peak: 0.4,
        },
        emb_850: 2000.0,
        jacket: "acqua (turchese)",
        eur_m: 1.4,
        note: "profilo d'indice curato per i VCSEL a 850 nm: 10G fino a 300 m",
        source: "ANSI/TIA-568.3-D; Corning ClearCurve OM3 (fibra nuda)",
    },
    Fiber {
        id: "OM4",
        name: "OM4 · multimodale 50/125 per laser",
        single_mode: false,
        core_um: 50.0,
        na: 0.2,
        graded: true,
        cabled: [3.0, 1.5, f64::NAN],
        bare: Attenuation {
            rayleigh: 1.2,
            floor: 0.1,
            oh_peak: 0.4,
        },
        emb_850: 4700.0,
        jacket: "acqua o viola (erica)",
        eur_m: 1.8,
        note: "la multimodale dei data center: 10G fino a 400 m, 25G e 100G-SR4 fino a 100 m",
        source: "ANSI/TIA-568.3-D; Corning ClearCurve OM4 (fibra nuda)",
    },
];

/// Il formato del modulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Sfp,
    SfpPlus,
    Sfp28,
    Qsfp28,
}

impl Form {
    pub fn label(&self) -> &'static str {
        match self {
            Form::Sfp => "SFP",
            Form::SfpPlus => "SFP+",
            Form::Sfp28 => "SFP28",
            Form::Qsfp28 => "QSFP28",
        }
    }
}

/// Un modulo ricetrasmettitore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Module {
    pub pn: &'static str,
    pub standard: &'static str,
    pub form: Form,
    /// Bit rate di linea della porta (bit/s).
    pub rate: f64,
    /// Lunghezza d'onda di trasmissione (nm).
    pub lambda_nm: f64,
    pub single_mode: bool,
    /// Portata dichiarata: (id della fibra, m).
    pub reach: &'static [(&'static str, f64)],
    /// Potenza media in trasmissione, minima e massima (dBm), per corsia.
    pub tx: (f64, f64),
    /// Sensibilità (minimo medio) e massimo in ricezione (dBm), per corsia.
    pub rx: (f64, f64),
    /// Fibre usate: 1 (BiDi), 2 (duplex LC) o 8 (MPO a 4 corsie).
    pub fibers: u32,
    pub connector: &'static str,
    /// Larghezza spettrale RMS della sorgente (nm), per la dispersione cromatica.
    pub width_nm: f64,
    pub eur: f64,
    pub note: &'static str,
}

impl Module {
    /// La portata sulla fibra `id`, se il modulo la usa.
    pub fn reach_on(&self, id: &str) -> Option<f64> {
        self.reach.iter().find(|r| r.0 == id).map(|r| r.1)
    }

    /// Il bilancio di potenza: trasmissione minima meno sensibilità.
    pub fn budget(&self) -> f64 {
        self.tx.0 - self.rx.0
    }
}

const SM: &[(&str, f64)] = &[("OS2", 10_000.0)];

pub const MODULES: &[Module] = &[
    Module {
        pn: "GLC-SX-MMD",
        standard: "1000BASE-SX",
        form: Form::Sfp,
        rate: 1.25e9,
        lambda_nm: 850.0,
        single_mode: false,
        reach: &[
            ("OM1", 220.0),
            ("OM2", 550.0),
            ("OM3", 1000.0),
            ("OM4", 1000.0),
        ],
        tx: (-9.5, -3.0),
        rx: (-17.0, 0.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.85,
        eur: 15.0,
        note: "VCSEL a 850 nm",
    },
    Module {
        pn: "GLC-LH-SMD",
        standard: "1000BASE-LX/LH",
        form: Form::Sfp,
        rate: 1.25e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: SM,
        tx: (-9.5, -3.0),
        rx: (-20.0, -3.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 1.5,
        eur: 18.0,
        note: "laser Fabry-Pérot a 1310 nm",
    },
    Module {
        pn: "GLC-BX-U + GLC-BX-D",
        standard: "1000BASE-BX10",
        form: Form::Sfp,
        rate: 1.25e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: SM,
        tx: (-9.0, -3.0),
        rx: (-19.5, -3.0),
        fibers: 1,
        connector: "LC simplex",
        width_nm: 1.5,
        eur: 22.0,
        note: "una sola fibra: U trasmette a 1310 e riceve a 1490 nm, D al contrario (si \
               comprano in coppia)",
    },
    Module {
        pn: "GLC-EX-SMD",
        standard: "1000BASE-EX",
        form: Form::Sfp,
        rate: 1.25e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: &[("OS2", 40_000.0)],
        tx: (-1.0, 3.0),
        rx: (-22.0, 1.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 60.0,
        note: "laser DFB a 1310 nm",
    },
    Module {
        pn: "GLC-ZX-SMD",
        standard: "1000BASE-ZX",
        form: Form::Sfp,
        rate: 1.25e9,
        lambda_nm: 1550.0,
        single_mode: true,
        reach: &[("OS2", 70_000.0)],
        tx: (0.0, 5.0),
        rx: (-23.0, -3.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 50.0,
        note: "laser DFB a 1550 nm",
    },
    Module {
        pn: "SFP-10G-SR",
        standard: "10GBASE-SR",
        form: Form::SfpPlus,
        rate: 10.3125e9,
        lambda_nm: 850.0,
        single_mode: false,
        reach: &[("OM1", 33.0), ("OM2", 82.0), ("OM3", 300.0), ("OM4", 400.0)],
        tx: (-7.3, -1.2),
        rx: (-9.9, -1.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.45,
        eur: 20.0,
        note: "VCSEL a 850 nm: il modulo più venduto nei data center",
    },
    Module {
        pn: "SFP-10G-LR",
        standard: "10GBASE-LR",
        form: Form::SfpPlus,
        rate: 10.3125e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: SM,
        tx: (-8.2, 0.5),
        rx: (-14.4, 0.5),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 30.0,
        note: "laser DFB a 1310 nm",
    },
    Module {
        pn: "SFP-10G-ER",
        standard: "10GBASE-ER",
        form: Form::SfpPlus,
        rate: 10.3125e9,
        lambda_nm: 1550.0,
        single_mode: true,
        reach: &[("OS2", 40_000.0)],
        tx: (-4.7, 4.0),
        rx: (-15.8, -1.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 120.0,
        note: "laser EML a 1550 nm; sotto i 20 km serve un attenuatore",
    },
    Module {
        pn: "SFP-10G-ZR",
        standard: "10GBASE-ZR (non IEEE)",
        form: Form::SfpPlus,
        rate: 10.3125e9,
        lambda_nm: 1550.0,
        single_mode: true,
        reach: &[("OS2", 80_000.0)],
        tx: (0.0, 4.0),
        rx: (-24.0, -7.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 250.0,
        note: "ricevitore APD; sotto i 40 km serve un attenuatore",
    },
    Module {
        pn: "SFP-25G-SR-S",
        standard: "25GBASE-SR",
        form: Form::Sfp28,
        rate: 25.78125e9,
        lambda_nm: 850.0,
        single_mode: false,
        reach: &[("OM3", 70.0), ("OM4", 100.0)],
        tx: (-8.4, 2.4),
        rx: (-10.3, 2.4),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.45,
        eur: 40.0,
        note: "VCSEL a 850 nm, con correzione d'errore RS-FEC nello switch",
    },
    Module {
        pn: "SFP-10/25G-LR-S",
        standard: "25GBASE-LR",
        form: Form::Sfp28,
        rate: 25.78125e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: SM,
        tx: (-7.0, 2.0),
        rx: (-13.3, 2.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 70.0,
        note: "laser DFB a 1310 nm, va anche a 10G",
    },
    Module {
        pn: "SFP-25G-ER-I",
        standard: "25GBASE-ER",
        form: Form::Sfp28,
        rate: 25.78125e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: &[("OS2", 40_000.0)],
        tx: (-3.0, 6.0),
        rx: (-21.0, -4.0),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 400.0,
        note: "ricevitore APD; sotto i 20 km serve un attenuatore",
    },
    Module {
        pn: "QSFP-100G-SR4-S",
        standard: "100GBASE-SR4",
        form: Form::Qsfp28,
        rate: 103.125e9,
        lambda_nm: 850.0,
        single_mode: false,
        reach: &[("OM3", 70.0), ("OM4", 100.0)],
        tx: (-8.4, 2.4),
        rx: (-10.3, 2.4),
        fibers: 8,
        connector: "MPO-12",
        width_nm: 0.45,
        eur: 80.0,
        note: "4 corsie da 25G su 8 fibre parallele",
    },
    Module {
        pn: "QSFP-100G-CWDM4-S",
        standard: "100G-CWDM4 (MSA)",
        form: Form::Qsfp28,
        rate: 103.125e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: &[("OS2", 2_000.0)],
        tx: (-6.5, 2.5),
        rx: (-11.5, 2.5),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 150.0,
        note: "4 colori tra 1271 e 1331 nm sulla stessa coppia di fibre",
    },
    Module {
        pn: "QSFP-100G-LR4-S",
        standard: "100GBASE-LR4",
        form: Form::Qsfp28,
        rate: 103.125e9,
        lambda_nm: 1310.0,
        single_mode: true,
        reach: SM,
        tx: (-4.3, 4.5),
        rx: (-10.6, 4.5),
        fibers: 2,
        connector: "LC duplex",
        width_nm: 0.1,
        eur: 300.0,
        note: "4 colori LAN-WDM attorno a 1310 nm",
    },
];

/// Connessioni e giunti: valori di progetto (massimi di norma) e tipici.
pub const CONNECTOR_DESIGN_DB: f64 = 0.75;
pub const CONNECTOR_TYPICAL_DB: f64 = 0.3;
pub const SPLICE_DESIGN_DB: f64 = 0.3;
pub const SPLICE_TYPICAL_DB: f64 = 0.05;

pub fn fiber(id: &str) -> &'static Fiber {
    FIBERS.iter().find(|f| f.id == id).unwrap_or(&FIBERS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilanci() {
        let lr = MODULES.iter().find(|m| m.pn == "SFP-10G-LR").unwrap();
        assert!((lr.budget() - 6.2).abs() < 1e-9);
        let zx = MODULES.iter().find(|m| m.pn == "GLC-ZX-SMD").unwrap();
        assert!((zx.budget() - 23.0).abs() < 1e-9);
        assert_eq!(lr.reach_on("OS2"), Some(10_000.0));
        assert_eq!(lr.reach_on("OM3"), None);
    }

    #[test]
    fn attenuazione_di_progetto() {
        assert_eq!(fiber("OS2").cabled_at(1550.0), 0.3);
        assert_eq!(fiber("OM4").cabled_at(850.0), 3.0);
    }
}
