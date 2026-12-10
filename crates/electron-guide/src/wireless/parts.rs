//! Il catalogo dei componenti: ricetrasmettitori, moduli front-end (PA + LNA), LNA,
//! filtri e antenne.
//!
//! Le parti con il codice del costruttore riportano i valori tipici dei datasheet; quelle
//! segnate `generic` sono categorie di prodotto (un'antenna Yagi a 868 MHz, un pannello a
//! 2,4 GHz) con i valori tipici della categoria. Prima di comprare, controlla sempre il
//! datasheet aggiornato: le sensibilità cambiano con la revisione del chip e con la
//! configurazione (DC/DC, alimentazione, temperatura).

/// Che cosa fa la parte nella catena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Il ricetrasmettitore (o il SoC con la radio).
    Radio,
    /// Modulo front-end: PA in trasmissione, LNA in ricezione, commutatore.
    Fem,
    Lna,
    Filter,
    Antenna,
}

impl Kind {
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Radio => "Ricetrasmettitore",
            Kind::Fem => "Front-end (PA + LNA)",
            Kind::Lna => "LNA",
            Kind::Filter => "Filtro",
            Kind::Antenna => "Antenna",
        }
    }
}

/// In che verso si usa una radio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Both,
    TxOnly,
    RxOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub pn: &'static str,
    pub maker: &'static str,
    pub kind: Kind,
    pub summary: &'static str,
    pub f_lo: f64,
    pub f_hi: f64,
    /// Categoria con valori tipici, non un codice preciso.
    pub generic: bool,
    // ---- Radio ----
    pub standards: &'static [&'static str],
    pub direction: Direction,
    /// Potenza massima in uscita (dBm).
    pub tx_max_dbm: f64,
    /// Sensibilità per modo (id del modo, dBm).
    pub sens: &'static [(&'static str, f64)],
    /// Livello massimo all'ingresso prima che il ricevitore si saturi (dBm).
    pub max_input_dbm: f64,
    /// Uscita RF differenziale: serve un balun (o la rete del costruttore).
    pub balanced: bool,
    // ---- Amplificatori ----
    /// Cifra di rumore: della radio (stima), dell'LNA o del ramo di ricezione del FEM.
    pub nf_db: f64,
    /// Guadagno dell'LNA o del ramo di ricezione del FEM.
    pub gain_db: f64,
    /// Guadagno del PA (FEM).
    pub pa_gain_db: f64,
    /// Potenza massima in uscita del PA (FEM).
    pub psat_dbm: f64,
    pub iip3_dbm: Option<f64>,
    pub op1db_dbm: Option<f64>,
    // ---- Filtro ----
    pub il_db: f64,
    // ---- Antenna ----
    pub gain_dbi: f64,
    pub directional: bool,
    /// Apertura a −3 dB sul piano orizzontale (gradi).
    pub beamwidth_deg: f64,
    pub vswr: f64,
    // ---- Alimentazione ----
    pub vdd: (f64, f64),
    pub i_tx_ma: f64,
    pub i_rx_ma: f64,
    pub source: &'static str,
    /// Radio con antenna integrata: il codice dell'altra metà (la radio indica la sua
    /// antenna, l'antenna la sua radio). Vanno sempre insieme, senza cavo in mezzo.
    pub pair: &'static str,
    /// Apparato finito da esterno (radio da palo PoE): trasmette e riceve a turno dallo
    /// stesso connettore e ha già il suo front-end, quindi tra radio e antenna vanno solo
    /// cavo ed eventualmente un filtro passivo, non un LNA o un PA a una via.
    pub unit: bool,
}

impl std::fmt::Display for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.generic {
            f.write_str(self.pn)
        } else {
            write!(f, "{} {}", self.maker, self.pn)
        }
    }
}

impl Part {
    /// Le antenne con degli standard elencati sono riservate a quelli (il pannello della
    /// stazione base non va su un nodo LoRa).
    pub fn fits(&self, standard: &str) -> bool {
        self.kind != Kind::Antenna
            || self.standards.is_empty()
            || self.standards.contains(&standard)
    }

    pub fn covers(&self, f: f64) -> bool {
        f >= self.f_lo * 0.999 && f <= self.f_hi * 1.001
    }

    /// La sensibilità del datasheet per il modo. Per il Wi-Fi i costruttori danno spesso
    /// la tabella a 20 MHz: per le altre larghezze si scala con la banda di rumore
    /// (+3 dB a 40 MHz, +6 dB a 80, −3 dB a 10).
    pub fn sensitivity(&self, mode: &str) -> Option<f64> {
        if let Some((_, s)) = self.sens.iter().find(|(m, _)| *m == mode) {
            return Some(*s);
        }
        let (w, mcs) = super::standards::wifi_parts(mode)?;
        let prefix = if mode.starts_with("ac") { "ac" } else { "n" };
        let base = format!("{prefix}20mcs{mcs}");
        self.sens
            .iter()
            .find(|(m, _)| *m == base)
            .map(|(_, s)| s + 10.0 * (w as f64 / 20.0).log10())
    }

    /// Se il datasheet dà la sensibilità di questo modo (o della stessa MCS a 20 MHz).
    pub fn has_sensitivity(&self, mode: &str) -> bool {
        self.sensitivity(mode).is_some()
    }

    /// Se è metà di una radio con antenna integrata.
    pub fn integrated(&self) -> bool {
        !self.pair.is_empty()
    }

    /// Se la radio lavora con questo modo dello standard: lo riceve (ha la sensibilità),
    /// è solo trasmettitore dello standard, o è la radio didattica.
    pub fn supports(&self, standard: &str, mode: &str) -> bool {
        // Un modo che il datasheet non elenca si stima dagli altri (vedi
        // `wireless::core`), purché la radio sia dello standard.
        let _ = mode;
        self.kind == Kind::Radio && self.standards.contains(&standard)
    }

    pub fn can_tx(&self) -> bool {
        self.direction != Direction::RxOnly
    }

    pub fn can_rx(&self) -> bool {
        self.direction != Direction::TxOnly
    }

    pub fn supply_ok(&self, v: f64) -> bool {
        self.kind == Kind::Antenna
            || self.kind == Kind::Filter
            || (v >= self.vdd.0 - 1e-9 && v <= self.vdd.1 + 1e-9)
    }
}

const BASE: Part = Part {
    pn: "",
    maker: "",
    kind: Kind::Radio,
    summary: "",
    f_lo: 0.0,
    f_hi: 0.0,
    generic: false,
    standards: &[],
    direction: Direction::Both,
    tx_max_dbm: 0.0,
    sens: &[],
    max_input_dbm: 0.0,
    balanced: false,
    nf_db: 0.0,
    gain_db: 0.0,
    pa_gain_db: 0.0,
    psat_dbm: 0.0,
    iip3_dbm: None,
    op1db_dbm: None,
    il_db: 0.0,
    gain_dbi: 0.0,
    directional: false,
    beamwidth_deg: 360.0,
    vswr: 1.5,
    vdd: (0.0, 0.0),
    i_tx_ma: 0.0,
    i_rx_ma: 0.0,
    source: "",
    pair: "",
    unit: false,
};

const DS: &str = "valori tipici dal datasheet del costruttore";

/// La tabella di sensibilità airMAX ac (Rocket 5AC Prism, LiteBeam e PowerBeam 5AC Gen2
/// hanno la stessa, ±2 dB), riferita a 20 MHz.
const AIRMAX_AC_SENS: &[(&str, f64)] = &[
    ("ac20mcs0", -96.0),
    ("ac20mcs1", -95.0),
    ("ac20mcs2", -92.0),
    ("ac20mcs3", -90.0),
    ("ac20mcs4", -86.0),
    ("ac20mcs5", -83.0),
    ("ac20mcs6", -77.0),
    ("ac20mcs7", -74.0),
    ("ac20mcs8", -69.0),
    ("ac20mcs9", -65.0),
];
const TYP: &str = "valori tipici della categoria, non di un prodotto preciso";

pub const PARTS: &[Part] = &[
    // ---------------- Radio ----------------
    Part {
        pn: "nRF52840",
        maker: "Nordic",
        summary: "SoC Cortex-M4 con radio BLE 5 e 802.15.4",
        f_lo: 2.360e9,
        f_hi: 2.500e9,
        standards: &["ble", "zigbee"],
        tx_max_dbm: 8.0,
        sens: &[
            ("ble1m", -95.0),
            ("ble2m", -92.0),
            ("blecoded", -103.0),
            ("zb", -100.0),
        ],
        nf_db: 6.0,
        vdd: (1.7, 5.5),
        i_tx_ma: 14.8,
        i_rx_ma: 6.4,
        source: DS,
        ..BASE
    },
    Part {
        pn: "nRF5340",
        maker: "Nordic",
        summary: "SoC a due core con radio BLE 5.4 e 802.15.4",
        f_lo: 2.360e9,
        f_hi: 2.500e9,
        standards: &["ble", "zigbee"],
        tx_max_dbm: 3.0,
        sens: &[
            ("ble1m", -98.0),
            ("ble2m", -95.0),
            ("blecoded", -104.0),
            ("zb", -99.0),
        ],
        nf_db: 5.0,
        vdd: (1.7, 5.5),
        i_tx_ma: 5.1,
        i_rx_ma: 2.7,
        source: DS,
        ..BASE
    },
    Part {
        pn: "CC2652R",
        maker: "Texas Instruments",
        summary: "SoC multiprotocollo BLE, Zigbee e Thread",
        f_lo: 2.360e9,
        f_hi: 2.500e9,
        standards: &["ble", "zigbee"],
        tx_max_dbm: 5.0,
        sens: &[
            ("ble1m", -97.0),
            ("ble2m", -92.0),
            ("blecoded", -105.0),
            ("zb", -100.0),
        ],
        nf_db: 6.0,
        balanced: true,
        vdd: (1.8, 3.8),
        i_tx_ma: 9.6,
        i_rx_ma: 6.9,
        source: DS,
        ..BASE
    },
    Part {
        pn: "ESP32-C3",
        maker: "Espressif",
        summary: "SoC RISC-V con Wi-Fi 4 e BLE 5",
        f_lo: 2.412e9,
        f_hi: 2.484e9,
        standards: &["wifi24", "ble"],
        tx_max_dbm: 19.0,
        sens: &[
            ("n20mcs0", -89.0),
            ("n20mcs2", -85.0),
            ("n20mcs4", -79.0),
            ("n20mcs7", -71.0),
            ("ble1m", -97.0),
            ("ble2m", -93.0),
            ("blecoded", -104.0),
        ],
        nf_db: 6.0,
        max_input_dbm: 5.0,
        vdd: (3.0, 3.6),
        i_tx_ma: 280.0,
        i_rx_ma: 82.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "SX1262",
        maker: "Semtech",
        summary: "Ricetrasmettitore LoRa e FSK 150–960 MHz, +22 dBm",
        f_lo: 150e6,
        f_hi: 960e6,
        standards: &["lora", "ism433"],
        tx_max_dbm: 22.0,
        sens: &[
            ("sf7", -124.0),
            ("sf9", -129.0),
            ("sf10", -132.0),
            ("sf12", -137.0),
            ("fsk1k2", -121.0),
            ("fsk38k4", -109.0),
        ],
        nf_db: 6.0,
        vdd: (1.8, 3.7),
        i_tx_ma: 118.0,
        i_rx_ma: 4.6,
        source: DS,
        ..BASE
    },
    Part {
        pn: "SX1276",
        maker: "Semtech",
        summary: "Ricetrasmettitore LoRa 137–1020 MHz, +20 dBm (PA_BOOST)",
        f_lo: 137e6,
        f_hi: 1020e6,
        standards: &["lora", "ism433"],
        tx_max_dbm: 20.0,
        sens: &[
            ("sf7", -123.0),
            ("sf9", -129.0),
            ("sf10", -132.0),
            ("sf12", -137.0),
            ("fsk1k2", -119.0),
            ("fsk38k4", -105.0),
            ("ook4k8", -110.0),
        ],
        nf_db: 6.0,
        vdd: (1.8, 3.7),
        i_tx_ma: 120.0,
        i_rx_ma: 10.8,
        source: DS,
        ..BASE
    },
    Part {
        pn: "CC1101",
        maker: "Texas Instruments",
        summary: "Ricetrasmettitore sub-GHz FSK/OOK, uscita differenziale",
        f_lo: 300e6,
        f_hi: 928e6,
        standards: &["ism433"],
        tx_max_dbm: 10.0,
        sens: &[("fsk1k2", -112.0), ("fsk38k4", -104.0), ("ook4k8", -106.0)],
        nf_db: 7.0,
        balanced: true,
        vdd: (1.8, 3.6),
        i_tx_ma: 29.2,
        i_rx_ma: 16.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "TXM-433-LR + RXM-433-LR",
        maker: "Linx (TE)",
        summary: "Coppia di moduli OOK per telecomandi: niente microcontrollore radio, solo dati in banda base fino a 10 kbit/s",
        f_lo: 433.0e6,
        f_hi: 434.8e6,
        standards: &["ism433"],
        tx_max_dbm: 4.0,
        sens: &[("ook4k8", -106.0)],
        nf_db: 9.0,
        max_input_dbm: -10.0,
        vdd: (2.7, 3.6),
        i_tx_ma: 5.1,
        i_rx_ma: 5.2,
        source: "datasheet: +4 dBm max, −112 dBm a 1,2 kbit/s (qui scalata di 6 dB per 4,8 kbit/s); 2,7–3,6 V",
        ..BASE
    },
    Part {
        pn: "DRA818U",
        maker: "Dorji",
        summary: "Modulo walkie-talkie FM 400–480 MHz, 0,5/1 W",
        f_lo: 400e6,
        f_hi: 480e6,
        standards: &["pmr446"],
        tx_max_dbm: 30.0,
        sens: &[("fm12k5", -122.0)],
        nf_db: 6.0,
        max_input_dbm: 10.0,
        vdd: (3.3, 5.5),
        i_tx_ma: 750.0,
        i_rx_ma: 60.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "Rocket 5AC Prism",
        maker: "Ubiquiti",
        summary: "Radio airMAX ac 5 GHz da palo, connettori per antenne esterne (RocketDish, settoriali)",
        f_lo: 5.150e9,
        f_hi: 5.875e9,
        standards: &["wifi5"],
        tx_max_dbm: 27.0,
        sens: AIRMAX_AC_SENS,
        nf_db: 5.0,
        max_input_dbm: -10.0,
        vdd: (18.0, 26.0),
        i_tx_ma: 354.0,
        i_rx_ma: 250.0,
        source: "datasheet ±2 dB: −96 dBm BPSK 1/2, −86 dBm 16-QAM 3/4, −65 dBm 256-QAM 5/6 a 27/22 dBm; la tabella non dice la larghezza di canale: presa a 20 MHz, +3 dB a 40 e +6 dB a 80 MHz. Alimentazione PoE 24 V, 8,5 W",
        unit: true,
        ..BASE
    },
    Part {
        pn: "LiteBeam 5AC Gen2",
        maker: "Ubiquiti",
        summary: "Radio airMAX ac 5 GHz con parabola integrata da 23 dBi: si monta sul palo e basta un cavo di rete",
        f_lo: 5.150e9,
        f_hi: 5.875e9,
        standards: &["wifi5"],
        tx_max_dbm: 25.0,
        sens: AIRMAX_AC_SENS,
        nf_db: 5.0,
        max_input_dbm: -10.0,
        vdd: (22.0, 27.0),
        i_tx_ma: 292.0,
        i_rx_ma: 200.0,
        source: "datasheet LBE-5AC-Gen2: 25 dBm fino a 16-QAM, 23 dBi, 7 W massimi con PoE passivo 24 V (292 mA); la corrente in ricezione è stimata",
        pair: "LiteBeam 5AC Gen2 · parabola integrata",
        ..BASE
    },
    Part {
        pn: "PowerBeam 5AC Gen2",
        maker: "Ubiquiti",
        summary: "Radio airMAX ac 5 GHz con parabola integrata da 25 dBi (400 mm)",
        f_lo: 5.150e9,
        f_hi: 5.875e9,
        standards: &["wifi5"],
        tx_max_dbm: 24.0,
        sens: AIRMAX_AC_SENS,
        nf_db: 5.0,
        max_input_dbm: -10.0,
        vdd: (20.0, 27.0),
        i_tx_ma: 354.0,
        i_rx_ma: 250.0,
        source: "datasheet PBE-5AC-Gen2: 24 dBm fino a 16-QAM, 25 dBi, 8,5 W massimi con PoE passivo 24 V (354 mA); la corrente in ricezione è stimata",
        pair: "PowerBeam 5AC Gen2 · parabola integrata",
        ..BASE
    },
    Part {
        pn: "nRF9160",
        maker: "Nordic",
        summary: "SiP LTE-M / NB-IoT con GNSS, classe di potenza 3",
        f_lo: 699e6,
        f_hi: 2200e6,
        standards: &["ltem"],
        direction: Direction::TxOnly,
        tx_max_dbm: 23.0,
        vdd: (3.0, 5.5),
        i_tx_ma: 250.0,
        i_rx_ma: 46.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "Stazione radio base LTE (eNodeB, tipica)",
        maker: "",
        summary: "Il ricevitore dell'operatore: NF 3 dB, sul traliccio",
        f_lo: 791e6,
        f_hi: 862e6,
        generic: true,
        standards: &["ltem"],
        direction: Direction::RxOnly,
        sens: &[("ltem-ul", -106.8)],
        nf_db: 3.0,
        max_input_dbm: -25.0,
        vdd: (0.0, 1000.0),
        source: "sensibilità di riferimento 3GPP TS 36.104 (stazione Wide Area, 1,4 MHz)",
        ..BASE
    },
    Part {
        pn: "Radio didattica ideale",
        maker: "",
        summary: "Per gli esperimenti: fa qualsiasi modulazione, con la sensibilità della teoria",
        f_lo: 1e6,
        f_hi: 100e9,
        generic: true,
        standards: &["custom"],
        tx_max_dbm: 10.0,
        nf_db: 6.0,
        max_input_dbm: 0.0,
        vdd: (1.8, 5.5),
        i_tx_ma: 20.0,
        i_rx_ma: 10.0,
        source: "radio ideale: nessuna perdita di realizzazione",
        ..BASE
    },
    // ---------------- Front-end ----------------
    Part {
        pn: "nRF21540",
        maker: "Nordic",
        kind: Kind::Fem,
        summary: "Front-end 2,4 GHz: PA fino a +21 dBm, LNA 13 dB",
        f_lo: 2.360e9,
        f_hi: 2.500e9,
        pa_gain_db: 20.0,
        psat_dbm: 21.0,
        gain_db: 13.0,
        nf_db: 2.7,
        vdd: (1.7, 3.6),
        i_tx_ma: 115.0,
        i_rx_ma: 2.9,
        source: DS,
        ..BASE
    },
    Part {
        pn: "SKY66112-11",
        maker: "Skyworks",
        kind: Kind::Fem,
        summary: "Front-end 2,4 GHz per BLE e Zigbee: PA +20 dBm, LNA",
        f_lo: 2.400e9,
        f_hi: 2.4835e9,
        pa_gain_db: 22.0,
        psat_dbm: 20.0,
        gain_db: 11.0,
        nf_db: 2.0,
        vdd: (1.8, 3.6),
        i_tx_ma: 120.0,
        i_rx_ma: 6.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "SE2435L",
        maker: "Skyworks",
        kind: Kind::Fem,
        summary: "Front-end 860–930 MHz: PA +30 dBm, LNA 16 dB",
        f_lo: 860e6,
        f_hi: 930e6,
        pa_gain_db: 28.0,
        psat_dbm: 30.0,
        gain_db: 16.0,
        nf_db: 2.0,
        vdd: (2.0, 4.8),
        i_tx_ma: 450.0,
        i_rx_ma: 7.0,
        source: DS,
        ..BASE
    },
    // ---------------- LNA ----------------
    Part {
        pn: "SKY66122-11",
        maker: "Skyworks",
        kind: Kind::Fem,
        summary: "Front-end 863–928 MHz (Wi-SUN, LoRa): PA fino a +30 dBm, LNA 16 dB",
        f_lo: 863e6,
        f_hi: 928e6,
        pa_gain_db: 33.0,
        psat_dbm: 30.0,
        gain_db: 16.0,
        nf_db: 2.6,
        iip3_dbm: Some(-1.5),
        vdd: (3.0, 5.0),
        i_tx_ma: 640.0,
        i_rx_ma: 6.5,
        source: "datasheet: +30 dBm a 5 V (640 mA), ricezione 16 dB, NF 2,6 dB, IIP3 −1,5 dBm",
        ..BASE
    },
    Part {
        pn: "SKY85712-11",
        maker: "Skyworks",
        kind: Kind::Fem,
        summary: "Front-end Wi-Fi 5,15–5,85 GHz: PA lineare +17 dBm in 802.11ac MCS9, LNA 12 dB",
        f_lo: 5.15e9,
        f_hi: 5.85e9,
        pa_gain_db: 27.0,
        psat_dbm: 20.0,
        gain_db: 12.0,
        nf_db: 2.7,
        iip3_dbm: Some(8.0),
        vdd: (3.0, 3.6),
        i_tx_ma: 280.0,
        i_rx_ma: 13.0,
        source: "datasheet: guadagno TX 27 dB, +17 dBm a EVM 1,8 % (MCS9 HT80), 280 mA a +20 dBm; RX 12 dB, NF 2,7 dB, IIP3 +8 dBm",
        ..BASE
    },
    Part {
        pn: "SKY65405-21",
        maker: "Skyworks",
        kind: Kind::Lna,
        summary: "LNA 2,4 GHz: 15 dB, NF 1,1 dB",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        gain_db: 15.0,
        nf_db: 1.1,
        iip3_dbm: Some(9.0),
        op1db_dbm: Some(15.0),
        vdd: (2.8, 5.0),
        i_rx_ma: 12.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "PSA4-5043+",
        maker: "Mini-Circuits",
        kind: Kind::Lna,
        summary: "LNA a larga banda 0,05–4 GHz: 18 dB, NF 0,75 dB",
        f_lo: 50e6,
        f_hi: 4e9,
        gain_db: 18.4,
        nf_db: 0.75,
        iip3_dbm: Some(15.1),
        op1db_dbm: Some(18.8),
        vdd: (3.0, 5.0),
        i_rx_ma: 58.0,
        source: DS,
        ..BASE
    },
    Part {
        pn: "QPL9547",
        maker: "Qorvo",
        kind: Kind::Lna,
        summary: "LNA 0,1–6 GHz ad altissima linearità: NF 0,3 dB a 1,9 GHz",
        f_lo: 100e6,
        f_hi: 6e9,
        gain_db: 19.5,
        nf_db: 0.3,
        iip3_dbm: Some(19.5),
        op1db_dbm: Some(21.0),
        vdd: (3.3, 5.0),
        i_rx_ma: 65.0,
        source: "valori tipici dal datasheet a 1,9 GHz (a 5 GHz guadagno più basso)",
        ..BASE
    },
    // ---------------- Filtri ----------------
    Part {
        pn: "2450BP14E0100",
        maker: "Johanson",
        kind: Kind::Filter,
        summary: "Passa-banda ceramico 2,4–2,5 GHz, 0603",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        il_db: 2.5,
        source: "perdita massima dal datasheet",
        ..BASE
    },
    Part {
        pn: "5515BP15B725",
        maker: "Johanson",
        kind: Kind::Filter,
        summary: "Passa-banda ceramico 5,15–5,875 GHz, 0805",
        f_lo: 5.150e9,
        f_hi: 5.875e9,
        il_db: 1.5,
        source: "perdita massima dal datasheet",
        ..BASE
    },
    Part {
        pn: "B39871B2600P810",
        maker: "Qualcomm (ex TDK/EPCOS)",
        kind: Kind::Filter,
        summary: "Filtro SAW 862–876 MHz",
        f_lo: 862e6,
        f_hi: 876e6,
        il_db: 1.6,
        source: DS,
        ..BASE
    },
    Part {
        pn: "B39431B3760Z810",
        maker: "Qualcomm RF360 (EPCOS)",
        kind: Kind::Filter,
        summary: "Filtro SAW 433,92 MHz per telecomandi, banda 360 kHz",
        f_lo: 433.74e6,
        f_hi: 434.10e6,
        il_db: 1.9,
        source: DS,
        ..BASE
    },
    Part {
        pn: "BPF5800A",
        maker: "L-com",
        kind: Kind::Filter,
        summary: "Filtro a cavità 4 poli 5,8 GHz da esterno, banda 150 MHz, connettori N",
        f_lo: 5.725e9,
        f_hi: 5.875e9,
        il_db: 0.5,
        source: "datasheet: perdita d'inserzione 0,5 dB nominale",
        ..BASE
    },
    // ---------------- Antenne ----------------
    Part {
        pn: "Dipolo λ/2 (didattico)",
        maker: "",
        kind: Kind::Antenna,
        summary: "Il dipolo dei libri, a qualsiasi frequenza",
        f_lo: 1e6,
        f_hi: 100e9,
        generic: true,
        gain_dbi: 2.15,
        vswr: 1.5,
        source: "valore teorico",
        ..BASE
    },
    Part {
        pn: "Antenna direttiva 15 dBi (didattica)",
        maker: "",
        kind: Kind::Antenna,
        summary: "Una direttiva qualsiasi, a qualsiasi frequenza",
        f_lo: 1e6,
        f_hi: 100e9,
        generic: true,
        gain_dbi: 15.0,
        directional: true,
        beamwidth_deg: 30.0,
        source: "valore didattico",
        ..BASE
    },
    Part {
        pn: "2450AT18A100",
        maker: "Johanson",
        kind: Kind::Antenna,
        summary: "Antenna chip 2,4 GHz, 3,2 × 1,6 mm",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        gain_dbi: 0.5,
        vswr: 2.0,
        source: "guadagno di picco dal datasheet; dipende dal piano di massa",
        ..BASE
    },
    Part {
        pn: "Antenna a F invertita stampata (IFA)",
        maker: "",
        kind: Kind::Antenna,
        summary:
            "Una pista sul circuito stampato, dalle note applicative di TI e Nordic: costo zero",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        generic: true,
        gain_dbi: 0.0,
        vswr: 2.0,
        source: "valori tipici dei progetti di riferimento; dipende dal piano di massa",
        ..BASE
    },
    Part {
        pn: "FXP73.07.0100A",
        maker: "Taoglas",
        kind: Kind::Antenna,
        summary: "Antenna flessibile adesiva 2,4 GHz, cavo 1,13 mm da 100 mm, efficienza 50 %",
        f_lo: 2.400e9,
        f_hi: 2.4835e9,
        gain_dbi: 3.0,
        vswr: 2.0,
        source: "guadagno di picco in spazio libero dal datasheet (tipico 2,5 dBi)",
        ..BASE
    },
    Part {
        pn: "ANT-2.4-CW-CT-SMA",
        maker: "Linx (TE)",
        kind: Kind::Antenna,
        summary: "Stilo a dipolo 2,4 GHz con SMA, 113 mm",
        f_lo: 2.375e9,
        f_hi: 2.525e9,
        gain_dbi: 2.8,
        vswr: 1.9,
        source: "guadagno di picco dal datasheet",
        ..BASE
    },
    Part {
        pn: "HG2409P",
        maker: "L-com",
        kind: Kind::Antenna,
        summary: "Pannello patch 2,4 GHz 8 dBi da parete, connettore N",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        gain_dbi: 8.0,
        directional: true,
        beamwidth_deg: 75.0,
        vswr: 1.5,
        source: "datasheet: 8 dBi, apertura 75° orizzontale e 65° verticale",
        ..BASE
    },
    Part {
        pn: "HG2415EG-1-NM",
        maker: "L-com",
        kind: Kind::Antenna,
        summary: "Griglia leggera 2,4 GHz 15 dBi, connettore N maschio",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        gain_dbi: 15.0,
        directional: true,
        beamwidth_deg: 16.0,
        vswr: 1.5,
        source: "datasheet: 15 dBi, apertura 16° × 21°",
        ..BASE
    },
    Part {
        pn: "HG2424EG-1-NM",
        maker: "L-com",
        kind: Kind::Antenna,
        summary: "Griglia 2,4 GHz 24 dBi per collegamenti di chilometri, connettore N",
        f_lo: 2.400e9,
        f_hi: 2.500e9,
        gain_dbi: 24.0,
        directional: true,
        beamwidth_deg: 12.0,
        vswr: 1.5,
        source: "datasheet: 24 dBi, apertura 12° × 14°",
        ..BASE
    },
    Part {
        pn: "AM-5G17-90",
        maker: "Ubiquiti",
        kind: Kind::Antenna,
        summary: "Settoriale airMAX 5 GHz 17 dBi, 90°, doppia polarizzazione",
        f_lo: 4.90e9,
        f_hi: 5.85e9,
        gain_dbi: 16.1,
        directional: true,
        beamwidth_deg: 72.0,
        vswr: 1.5,
        source: "datasheet: 16,1–17,1 dBi sulla banda (preso il minimo), apertura a −6 dB 72°",
        ..BASE
    },
    Part {
        pn: "LiteBeam 5AC Gen2 · parabola integrata",
        maker: "Ubiquiti",
        kind: Kind::Antenna,
        summary: "L'antenna della LiteBeam: non si stacca dalla radio",
        f_lo: 5.15e9,
        f_hi: 5.875e9,
        standards: &["wifi5"],
        gain_dbi: 23.0,
        directional: true,
        beamwidth_deg: 12.0,
        vswr: 1.0,
        source: "datasheet: 23 dBi; l'apertura non è dichiarata, stimata dal guadagno (circa 12°)",
        pair: "LiteBeam 5AC Gen2",
        ..BASE
    },
    Part {
        pn: "PowerBeam 5AC Gen2 · parabola integrata",
        maker: "Ubiquiti",
        kind: Kind::Antenna,
        summary: "La parabola da 400 mm della PowerBeam: non si stacca dalla radio",
        f_lo: 5.15e9,
        f_hi: 5.875e9,
        standards: &["wifi5"],
        gain_dbi: 25.0,
        directional: true,
        beamwidth_deg: 10.0,
        vswr: 1.0,
        source: "datasheet: 25 dBi; l'apertura non è dichiarata, stimata dal guadagno (circa 10°)",
        pair: "PowerBeam 5AC Gen2",
        ..BASE
    },
    Part {
        pn: "RD-5G30",
        maker: "Ubiquiti",
        kind: Kind::Antenna,
        summary: "Parabola RocketDish 5 GHz 30 dBi per ponti punto-punto",
        f_lo: 5.10e9,
        f_hi: 5.90e9,
        gain_dbi: 30.0,
        directional: true,
        beamwidth_deg: 5.0,
        vswr: 1.7,
        source: "datasheet: 30 dBi, apertura 5°, ROS massimo 1,7",
        ..BASE
    },
    Part {
        pn: "0868AT43A0020",
        maker: "Johanson",
        kind: Kind::Antenna,
        summary: "Antenna chip 868 MHz, 7 × 2 mm: vuole la rete d'adattamento",
        f_lo: 858e6,
        f_hi: 878e6,
        gain_dbi: -1.0,
        vswr: 2.0,
        source: "guadagno di picco sulla scheda di valutazione (medio −4 dBi)",
        ..BASE
    },
    Part {
        pn: "ANT-868-CW-HW-SMA",
        maker: "Linx (TE)",
        kind: Kind::Antenna,
        summary: "Stilo a dipolo 868 MHz con SMA, 135 mm: non vuole piano di massa",
        f_lo: 855e6,
        f_hi: 880e6,
        gain_dbi: 0.0,
        vswr: 2.0,
        source: "guadagno di picco dal datasheet",
        ..BASE
    },
    Part {
        pn: "OMB.868.B08F21",
        maker: "Taoglas",
        kind: Kind::Antenna,
        summary: "Collineare in vetroresina 868 MHz 8 dBi per gateway, 1,47 m, connettore N",
        f_lo: 860e6,
        f_hi: 870e6,
        gain_dbi: 8.0,
        vswr: 1.5,
        source: "datasheet: 8 dBi, apertura verticale 13°",
        ..BASE
    },
    Part {
        pn: "YAGI-868/915A",
        maker: "LPRS",
        kind: Kind::Antenna,
        summary: "Yagi 824–960 MHz 13 dBi per raggiungere un gateway lontano",
        f_lo: 824e6,
        f_hi: 960e6,
        gain_dbi: 13.0,
        directional: true,
        beamwidth_deg: 40.0,
        vswr: 1.5,
        source: "datasheet: 13 dBi a 900 MHz, avanti/indietro > 15 dB; apertura stimata",
        ..BASE
    },
    Part {
        pn: "FXUB63.07.0150C",
        maker: "Taoglas",
        kind: Kind::Antenna,
        summary:
            "Antenna flessibile LTE/5G adesiva, cavo 1,37 mm da 150 mm (qui la banda 824–960 MHz)",
        f_lo: 824e6,
        f_hi: 960e6,
        gain_dbi: 3.8,
        vswr: 2.5,
        source: "datasheet, banda 824–960 MHz: picco 3,8 dBi, medio −2,4 dBi, efficienza 57 %",
        ..BASE
    },
    Part {
        pn: "Antenna settoriale LTE 800 MHz 15 dBi (65°)",
        maker: "",
        kind: Kind::Antenna,
        standards: &["ltem"],
        direction: Direction::RxOnly,
        summary: "Il pannello sul traliccio dell'operatore",
        f_lo: 790e6,
        f_hi: 960e6,
        generic: true,
        gain_dbi: 15.0,
        directional: true,
        beamwidth_deg: 65.0,
        vswr: 1.4,
        source: TYP,
        ..BASE
    },
    Part {
        pn: "ANT-433-CW-HD-SMA",
        maker: "Linx (TE)",
        kind: Kind::Antenna,
        summary: "Stilo 433 MHz con SMA, 88 mm",
        f_lo: 420e6,
        f_hi: 445e6,
        gain_dbi: 0.7,
        vswr: 2.0,
        source: "guadagno di picco dal datasheet",
        ..BASE
    },
    Part {
        pn: "0433AT62A0020",
        maker: "Johanson",
        kind: Kind::Antenna,
        summary: "Antenna chip 433 MHz, 25 × 5 mm: piccola, ma rende poco",
        f_lo: 423e6,
        f_hi: 443e6,
        gain_dbi: -4.0,
        vswr: 2.0,
        source: "guadagno di picco sulla scheda di valutazione (montaggio 1)",
        ..BASE
    },
    Part {
        pn: "Antenna elicoidale integrata 446 MHz",
        maker: "",
        kind: Kind::Antenna,
        summary: "Quella fissa dei walkie-talkie PMR446",
        f_lo: 440e6,
        f_hi: 450e6,
        generic: true,
        gain_dbi: -2.0,
        vswr: 1.8,
        source: TYP,
        ..BASE
    },
];

/// Le parti di un tipo che coprono la frequenza `f`.
pub fn of_kind(kind: Kind, f: f64) -> impl Iterator<Item = (usize, &'static Part)> {
    PARTS
        .iter()
        .enumerate()
        .filter(move |(_, p)| p.kind == kind && p.covers(f))
}

/// Le parti didattiche valgono a ogni frequenza: si propongono solo per lo standard
/// personalizzato.
pub fn is_didactic(p: &Part) -> bool {
    p.f_lo <= 1e6 && p.f_hi >= 100e9
}

pub fn find(pn: &str) -> Option<usize> {
    PARTS.iter().position(|p| p.pn == pn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wireless::standards::STANDARDS;

    #[test]
    fn ogni_standard_ha_una_radio_in_entrambi_i_versi() {
        for s in STANDARDS.iter().filter(|s| s.id != "custom") {
            let tx = PARTS
                .iter()
                .any(|p| p.kind == Kind::Radio && p.can_tx() && p.standards.contains(&s.id));
            let rx = PARTS.iter().any(|p| {
                p.kind == Kind::Radio
                    && p.can_rx()
                    && s.modes.iter().any(|m| p.sensitivity(m.id).is_some())
            });
            assert!(tx && rx, "{}", s.id);
            assert!(
                of_kind(Kind::Antenna, s.f0).next().is_some(),
                "antenna per {}",
                s.id
            );
        }
    }

    #[test]
    fn le_sensibilità_appartengono_agli_standard() {
        for p in PARTS.iter().filter(|p| p.kind == Kind::Radio) {
            for (m, _) in p.sens {
                assert!(
                    STANDARDS
                        .iter()
                        .any(|s| p.standards.contains(&s.id) && s.mode(m).is_some()),
                    "{} {m}",
                    p.pn
                );
            }
        }
    }
}
