//! Gli standard radio e le bande libere (europee) da cui parte il progetto: frequenze,
//! modi di trasmissione (modulazione, bit rate, banda) e limiti di potenza.
//!
//! I limiti sono quelli della raccomandazione ERC 70-03 e delle norme armonizzate ETSI
//! per l'Europa; in altri paesi cambiano (FCC parte 15 negli Stati Uniti).

use electron_rf::modulation::{Analog, Digital};

/// La modulazione di un modo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modulation {
    Digital(Digital),
    /// Analogica: `w` è la banda del messaggio (Hz).
    Analog(Analog, f64),
}

impl Modulation {
    pub fn label(&self) -> String {
        match self {
            Modulation::Digital(d) => d.label(),
            Modulation::Analog(a, _) => a.label(),
        }
    }

    pub fn is_analog(&self) -> bool {
        matches!(self, Modulation::Analog(..))
    }
}

/// Un modo di trasmissione dello standard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mode {
    pub id: &'static str,
    pub name: &'static str,
    pub modulation: Modulation,
    /// Bit al secondo utili (dopo la codifica). Per le analogiche, 0.
    pub rate: f64,
    /// Banda di rumore del ricevitore (Hz).
    pub bandwidth: f64,
    /// Quanto la codifica di canale (o la rivelazione coerente, o l'elaborazione) abbassa
    /// l'Eb/N0 richiesto rispetto alla modulazione nuda, stimato.
    pub coding_gain_db: f64,
    /// La qualità a cui i costruttori danno la sensibilità: la BER (digitali) o l'SNR in
    /// uscita in dB (analogiche, SINAD 12 dB).
    pub reference: f64,
    pub note: &'static str,
}

/// Uno standard o una banda.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standard {
    pub id: &'static str,
    pub name: &'static str,
    pub f_lo: f64,
    pub f_hi: f64,
    /// La frequenza tipica di lavoro.
    pub f0: f64,
    pub modes: &'static [Mode],
    /// Potenza massima irradiata (EIRP, dBm).
    pub eirp_max_dbm: f64,
    pub regulation: &'static str,
    /// Ciclo di lavoro massimo (0,01 = 1 %), se la banda lo impone.
    pub duty_cycle: Option<f64>,
    /// Se l'antenna deve essere integrata nell'apparato (non sostituibile).
    pub integral_antenna: bool,
    pub uses: &'static str,
}

impl std::fmt::Display for Standard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl Standard {
    pub fn mode(&self, id: &str) -> Option<&'static Mode> {
        self.modes.iter().find(|m| m.id == id)
    }

    pub fn contains(&self, f: f64) -> bool {
        f >= self.f_lo - 1.0 && f <= self.f_hi + 1.0
    }
}

#[allow(clippy::too_many_arguments)]
const fn digital(
    id: &'static str,
    name: &'static str,
    d: Digital,
    rate: f64,
    bandwidth: f64,
    coding_gain_db: f64,
    reference: f64,
    note: &'static str,
) -> Mode {
    Mode {
        id,
        name,
        modulation: Modulation::Digital(d),
        rate,
        bandwidth,
        coding_gain_db,
        reference,
        note,
    }
}

/// Un modo OFDM del Wi-Fi: un flusso spaziale, intervallo di guardia di 0,8 µs.
const fn ofdm(
    id: &'static str,
    name: &'static str,
    m: u32,
    rate: f64,
    bandwidth: f64,
    coding_gain_db: f64,
) -> Mode {
    digital(
        id,
        name,
        Digital::Ofdm(m),
        rate,
        bandwidth,
        coding_gain_db,
        1e-5,
        "",
    )
}

// Tutte le combinazioni di larghezza di canale e MCS (802.11n/ac, un flusso). La banda di
// rumore è quella delle sottoportanti occupate (52 su 64 a 20 MHz, 108 a 40, 234 a 80);
// a 10 MHz il clock è dimezzato. I ponti airMAX accettano anche MCS9 a 10 e 20 MHz.
const WIFI5_MODES: &[Mode] = &[
    ofdm(
        "ac10mcs0",
        "10 MHz · MCS0 · BPSK 1/2 · 3,25 Mbit/s",
        2,
        3250000.0,
        8300000.0,
        3.0,
    ),
    ofdm(
        "ac10mcs1",
        "10 MHz · MCS1 · QPSK 1/2 · 6,5 Mbit/s",
        4,
        6500000.0,
        8300000.0,
        3.0,
    ),
    ofdm(
        "ac10mcs2",
        "10 MHz · MCS2 · QPSK 3/4 · 9,75 Mbit/s",
        4,
        9750000.0,
        8300000.0,
        2.5,
    ),
    ofdm(
        "ac10mcs3",
        "10 MHz · MCS3 · 16-QAM 1/2 · 13 Mbit/s",
        16,
        13000000.0,
        8300000.0,
        3.0,
    ),
    ofdm(
        "ac10mcs4",
        "10 MHz · MCS4 · 16-QAM 3/4 · 19,5 Mbit/s",
        16,
        19500000.0,
        8300000.0,
        2.5,
    ),
    ofdm(
        "ac10mcs5",
        "10 MHz · MCS5 · 64-QAM 2/3 · 26 Mbit/s",
        64,
        26000000.0,
        8300000.0,
        2.7,
    ),
    ofdm(
        "ac10mcs6",
        "10 MHz · MCS6 · 64-QAM 3/4 · 29,2 Mbit/s",
        64,
        29250000.0,
        8300000.0,
        2.5,
    ),
    ofdm(
        "ac10mcs7",
        "10 MHz · MCS7 · 64-QAM 5/6 · 32,5 Mbit/s",
        64,
        32500000.0,
        8300000.0,
        2.0,
    ),
    ofdm(
        "ac10mcs8",
        "10 MHz · MCS8 · 256-QAM 3/4 · 39 Mbit/s",
        256,
        39000000.0,
        8300000.0,
        2.5,
    ),
    ofdm(
        "ac10mcs9",
        "10 MHz · MCS9 · 256-QAM 5/6 · 43,3 Mbit/s",
        256,
        43333333.3,
        8300000.0,
        2.0,
    ),
    ofdm(
        "ac20mcs0",
        "20 MHz · MCS0 · BPSK 1/2 · 6,5 Mbit/s",
        2,
        6500000.0,
        16600000.0,
        3.0,
    ),
    ofdm(
        "ac20mcs1",
        "20 MHz · MCS1 · QPSK 1/2 · 13 Mbit/s",
        4,
        13000000.0,
        16600000.0,
        3.0,
    ),
    ofdm(
        "ac20mcs2",
        "20 MHz · MCS2 · QPSK 3/4 · 19,5 Mbit/s",
        4,
        19500000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "ac20mcs3",
        "20 MHz · MCS3 · 16-QAM 1/2 · 26 Mbit/s",
        16,
        26000000.0,
        16600000.0,
        3.0,
    ),
    ofdm(
        "ac20mcs4",
        "20 MHz · MCS4 · 16-QAM 3/4 · 39 Mbit/s",
        16,
        39000000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "ac20mcs5",
        "20 MHz · MCS5 · 64-QAM 2/3 · 52 Mbit/s",
        64,
        52000000.0,
        16600000.0,
        2.7,
    ),
    ofdm(
        "ac20mcs6",
        "20 MHz · MCS6 · 64-QAM 3/4 · 58,5 Mbit/s",
        64,
        58500000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "ac20mcs7",
        "20 MHz · MCS7 · 64-QAM 5/6 · 65 Mbit/s",
        64,
        65000000.0,
        16600000.0,
        2.0,
    ),
    ofdm(
        "ac20mcs8",
        "20 MHz · MCS8 · 256-QAM 3/4 · 78 Mbit/s",
        256,
        78000000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "ac20mcs9",
        "20 MHz · MCS9 · 256-QAM 5/6 · 86,7 Mbit/s",
        256,
        86666666.7,
        16600000.0,
        2.0,
    ),
    ofdm(
        "ac40mcs0",
        "40 MHz · MCS0 · BPSK 1/2 · 13,5 Mbit/s",
        2,
        13500000.0,
        35600000.0,
        3.0,
    ),
    ofdm(
        "ac40mcs1",
        "40 MHz · MCS1 · QPSK 1/2 · 27 Mbit/s",
        4,
        27000000.0,
        35600000.0,
        3.0,
    ),
    ofdm(
        "ac40mcs2",
        "40 MHz · MCS2 · QPSK 3/4 · 40,5 Mbit/s",
        4,
        40500000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "ac40mcs3",
        "40 MHz · MCS3 · 16-QAM 1/2 · 54 Mbit/s",
        16,
        54000000.0,
        35600000.0,
        3.0,
    ),
    ofdm(
        "ac40mcs4",
        "40 MHz · MCS4 · 16-QAM 3/4 · 81 Mbit/s",
        16,
        81000000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "ac40mcs5",
        "40 MHz · MCS5 · 64-QAM 2/3 · 108 Mbit/s",
        64,
        108000000.0,
        35600000.0,
        2.7,
    ),
    ofdm(
        "ac40mcs6",
        "40 MHz · MCS6 · 64-QAM 3/4 · 122 Mbit/s",
        64,
        121500000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "ac40mcs7",
        "40 MHz · MCS7 · 64-QAM 5/6 · 135 Mbit/s",
        64,
        135000000.0,
        35600000.0,
        2.0,
    ),
    ofdm(
        "ac40mcs8",
        "40 MHz · MCS8 · 256-QAM 3/4 · 162 Mbit/s",
        256,
        162000000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "ac40mcs9",
        "40 MHz · MCS9 · 256-QAM 5/6 · 180 Mbit/s",
        256,
        180000000.0,
        35600000.0,
        2.0,
    ),
    ofdm(
        "ac80mcs0",
        "80 MHz · MCS0 · BPSK 1/2 · 29,2 Mbit/s",
        2,
        29250000.0,
        75600000.0,
        3.0,
    ),
    ofdm(
        "ac80mcs1",
        "80 MHz · MCS1 · QPSK 1/2 · 58,5 Mbit/s",
        4,
        58500000.0,
        75600000.0,
        3.0,
    ),
    ofdm(
        "ac80mcs2",
        "80 MHz · MCS2 · QPSK 3/4 · 87,8 Mbit/s",
        4,
        87750000.0,
        75600000.0,
        2.5,
    ),
    ofdm(
        "ac80mcs3",
        "80 MHz · MCS3 · 16-QAM 1/2 · 117 Mbit/s",
        16,
        117000000.0,
        75600000.0,
        3.0,
    ),
    ofdm(
        "ac80mcs4",
        "80 MHz · MCS4 · 16-QAM 3/4 · 176 Mbit/s",
        16,
        175500000.0,
        75600000.0,
        2.5,
    ),
    ofdm(
        "ac80mcs5",
        "80 MHz · MCS5 · 64-QAM 2/3 · 234 Mbit/s",
        64,
        234000000.0,
        75600000.0,
        2.7,
    ),
    ofdm(
        "ac80mcs6",
        "80 MHz · MCS6 · 64-QAM 3/4 · 263 Mbit/s",
        64,
        263250000.0,
        75600000.0,
        2.5,
    ),
    ofdm(
        "ac80mcs7",
        "80 MHz · MCS7 · 64-QAM 5/6 · 292 Mbit/s",
        64,
        292500000.0,
        75600000.0,
        2.0,
    ),
    ofdm(
        "ac80mcs8",
        "80 MHz · MCS8 · 256-QAM 3/4 · 351 Mbit/s",
        256,
        351000000.0,
        75600000.0,
        2.5,
    ),
    ofdm(
        "ac80mcs9",
        "80 MHz · MCS9 · 256-QAM 5/6 · 390 Mbit/s",
        256,
        390000000.0,
        75600000.0,
        2.0,
    ),
];

const WIFI24_MODES: &[Mode] = &[
    ofdm(
        "n20mcs0",
        "20 MHz · MCS0 · BPSK 1/2 · 6,5 Mbit/s",
        2,
        6500000.0,
        16600000.0,
        3.0,
    ),
    ofdm(
        "n20mcs1",
        "20 MHz · MCS1 · QPSK 1/2 · 13 Mbit/s",
        4,
        13000000.0,
        16600000.0,
        3.0,
    ),
    ofdm(
        "n20mcs2",
        "20 MHz · MCS2 · QPSK 3/4 · 19,5 Mbit/s",
        4,
        19500000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "n20mcs3",
        "20 MHz · MCS3 · 16-QAM 1/2 · 26 Mbit/s",
        16,
        26000000.0,
        16600000.0,
        3.0,
    ),
    ofdm(
        "n20mcs4",
        "20 MHz · MCS4 · 16-QAM 3/4 · 39 Mbit/s",
        16,
        39000000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "n20mcs5",
        "20 MHz · MCS5 · 64-QAM 2/3 · 52 Mbit/s",
        64,
        52000000.0,
        16600000.0,
        2.7,
    ),
    ofdm(
        "n20mcs6",
        "20 MHz · MCS6 · 64-QAM 3/4 · 58,5 Mbit/s",
        64,
        58500000.0,
        16600000.0,
        2.5,
    ),
    ofdm(
        "n20mcs7",
        "20 MHz · MCS7 · 64-QAM 5/6 · 65 Mbit/s",
        64,
        65000000.0,
        16600000.0,
        2.0,
    ),
    ofdm(
        "n40mcs0",
        "40 MHz · MCS0 · BPSK 1/2 · 13,5 Mbit/s",
        2,
        13500000.0,
        35600000.0,
        3.0,
    ),
    ofdm(
        "n40mcs1",
        "40 MHz · MCS1 · QPSK 1/2 · 27 Mbit/s",
        4,
        27000000.0,
        35600000.0,
        3.0,
    ),
    ofdm(
        "n40mcs2",
        "40 MHz · MCS2 · QPSK 3/4 · 40,5 Mbit/s",
        4,
        40500000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "n40mcs3",
        "40 MHz · MCS3 · 16-QAM 1/2 · 54 Mbit/s",
        16,
        54000000.0,
        35600000.0,
        3.0,
    ),
    ofdm(
        "n40mcs4",
        "40 MHz · MCS4 · 16-QAM 3/4 · 81 Mbit/s",
        16,
        81000000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "n40mcs5",
        "40 MHz · MCS5 · 64-QAM 2/3 · 108 Mbit/s",
        64,
        108000000.0,
        35600000.0,
        2.7,
    ),
    ofdm(
        "n40mcs6",
        "40 MHz · MCS6 · 64-QAM 3/4 · 122 Mbit/s",
        64,
        121500000.0,
        35600000.0,
        2.5,
    ),
    ofdm(
        "n40mcs7",
        "40 MHz · MCS7 · 64-QAM 5/6 · 135 Mbit/s",
        64,
        135000000.0,
        35600000.0,
        2.0,
    ),
];

const ERP_TO_EIRP: f64 = 2.15;

pub const BLE: Standard = Standard {
    id: "ble",
    name: "Bluetooth LE (2,4 GHz)",
    f_lo: 2.400e9,
    f_hi: 2.4835e9,
    f0: 2.44e9,
    modes: &[
        digital(
            "ble1m",
            "LE 1M · 1 Mbit/s",
            Digital::Gfsk,
            1e6,
            1e6,
            0.0,
            1e-3,
            "Il modo di base: tutti i dispositivi lo hanno.",
        ),
        digital(
            "ble2m",
            "LE 2M · 2 Mbit/s",
            Digital::Gfsk,
            2e6,
            2e6,
            0.0,
            1e-3,
            "Doppia velocità, circa 3 dB in meno di sensibilità.",
        ),
        digital(
            "blecoded",
            "LE Coded S=8 · 125 kbit/s",
            Digital::Gfsk,
            125e3,
            1e6,
            0.0,
            1e-3,
            "Ogni bit diventa 8 simboli (codice convoluzionale e ripetizione): circa 4 volte la portata.",
        ),
    ],
    eirp_max_dbm: 20.0,
    regulation: "ETSI EN 300 328: 100 mW EIRP nella banda 2,4 GHz",
    duty_cycle: None,
    integral_antenna: false,
    uses: "Sensori a batteria, indossabili, telefoni, posizionamento indoor (AoA).",
};

pub const ZIGBEE: Standard = Standard {
    id: "zigbee",
    name: "Zigbee / Thread (IEEE 802.15.4)",
    f_lo: 2.405e9,
    f_hi: 2.480e9,
    f0: 2.44e9,
    modes: &[digital(
        "zb",
        "O-QPSK DSSS · 250 kbit/s",
        Digital::Orthogonal(16),
        250e3,
        2e6,
        0.0,
        1e-4,
        "4 bit diventano una di 16 sequenze di 32 chip a 2 Mchip/s: in teoria basterebbe poco SNR, ma i ricevitori reali demodulano i chip uno per uno e perdono parecchio.",
    )],
    eirp_max_dbm: 20.0,
    regulation: "ETSI EN 300 328: 100 mW EIRP nella banda 2,4 GHz",
    duty_cycle: None,
    integral_antenna: false,
    uses: "Domotica a maglia (mesh): luci, prese, sensori, Matter su Thread.",
};

pub const WIFI24: Standard = Standard {
    id: "wifi24",
    name: "Wi-Fi 2,4 GHz (802.11n)",
    f_lo: 2.400e9,
    f_hi: 2.4835e9,
    f0: 2.437e9,
    modes: WIFI24_MODES,
    eirp_max_dbm: 20.0,
    regulation: "ETSI EN 300 328: 100 mW EIRP nella banda 2,4 GHz",
    duty_cycle: None,
    integral_antenna: false,
    uses: "Rete locale, dispositivi IoT con Internet, telecamere.",
};

pub const WIFI5: Standard = Standard {
    id: "wifi5",
    name: "Wi-Fi 5 GHz (802.11ac)",
    f_lo: 5.470e9,
    f_hi: 5.725e9,
    f0: 5.6e9,
    modes: WIFI5_MODES,
    eirp_max_dbm: 30.0,
    regulation: "ETSI EN 301 893: 1 W EIRP tra 5470 e 5725 MHz, con DFS e TPC",
    duty_cycle: None,
    integral_antenna: false,
    uses: "Ponti radio punto-punto tra edifici, reti locali veloci.",
};

/// LoRa nella sottobanda g1 a 868 MHz.
pub const LORA: Standard = Standard {
    id: "lora",
    name: "LoRa 868 MHz (EU868)",
    f_lo: 868.0e6,
    f_hi: 868.6e6,
    f0: 868.1e6,
    modes: &[
        digital(
            "sf7",
            "SF7 · 125 kHz · 5,5 kbit/s",
            Digital::Orthogonal(128),
            5468.75,
            125e3,
            0.0,
            1e-5,
            "",
        ),
        digital(
            "sf9",
            "SF9 · 125 kHz · 1,8 kbit/s",
            Digital::Orthogonal(512),
            1757.8,
            125e3,
            0.0,
            1e-5,
            "",
        ),
        digital(
            "sf10",
            "SF10 · 125 kHz · 977 bit/s",
            Digital::Orthogonal(1024),
            976.6,
            125e3,
            0.0,
            1e-5,
            "",
        ),
        digital(
            "sf12",
            "SF12 · 125 kHz · 293 bit/s",
            Digital::Orthogonal(4096),
            293.0,
            125e3,
            0.0,
            1e-5,
            "Il più lento e robusto: lavora 20 dB sotto il rumore, ma ogni pacchetto dura più di un secondo.",
        ),
    ],
    eirp_max_dbm: 14.0 + ERP_TO_EIRP,
    regulation: "ERC 70-03 banda g1 (868,0–868,6 MHz): 25 mW ERP, ciclo di lavoro 1 %",
    duty_cycle: Some(0.01),
    integral_antenna: false,
    uses: "Sensori a lunga distanza (chilometri) con pochi byte all'ora: contatori, agricoltura.",
};

pub const ISM433: Standard = Standard {
    id: "ism433",
    name: "SRD 433 MHz (telecomandi, sensori)",
    f_lo: 433.05e6,
    f_hi: 434.79e6,
    f0: 433.92e6,
    modes: &[
        digital(
            "ook4k8",
            "OOK · 4,8 kbit/s",
            Digital::Ook,
            4800.0,
            100e3,
            0.0,
            1e-3,
            "La più semplice: il trasmettitore si accende e si spegne. Ricevitori economici a banda larga.",
        ),
        digital(
            "fsk1k2",
            "2-FSK · 1,2 kbit/s",
            Digital::Fsk,
            1200.0,
            58e3,
            0.0,
            1e-3,
            "",
        ),
        digital(
            "fsk38k4",
            "2-FSK · 38,4 kbit/s",
            Digital::Fsk,
            38400.0,
            100e3,
            0.0,
            1e-3,
            "",
        ),
    ],
    eirp_max_dbm: 10.0 + ERP_TO_EIRP,
    regulation: "ERC 70-03 banda 433,05–434,79 MHz: 10 mW ERP, ciclo di lavoro 10 %",
    duty_cycle: Some(0.10),
    integral_antenna: false,
    uses: "Telecomandi di cancelli, stazioni meteo, sensori di allarme.",
};

pub const PMR446: Standard = Standard {
    id: "pmr446",
    name: "PMR446 (walkie-talkie FM)",
    f_lo: 446.0e6,
    f_hi: 446.2e6,
    f0: 446.05e6,
    modes: &[Mode {
        id: "fm12k5",
        name: "FM a banda stretta · canale 12,5 kHz",
        modulation: Modulation::Analog(Analog::Fm { beta: 0.83 }, 3000.0),
        rate: 0.0,
        bandwidth: 11e3,
        coding_gain_db: 0.0,
        reference: 12.0,
        note: "Deviazione 2,5 kHz su una voce di 3 kHz (β ≈ 0,83): banda di Carson 11 kHz.",
    }],
    eirp_max_dbm: 27.0 + ERP_TO_EIRP,
    regulation: "ERC 70-03 / ETSI EN 303 405: 500 mW ERP, antenna integrata",
    duty_cycle: None,
    integral_antenna: true,
    uses: "Ricetrasmettitori portatili a uso libero, senza licenza.",
};

pub const LTEM: Standard = Standard {
    id: "ltem",
    name: "LTE-M (banda 20, 800 MHz)",
    f_lo: 832e6,
    f_hi: 862e6,
    f0: 847e6,
    modes: &[digital(
        "ltem-ul",
        "Uplink · QPSK · 1,08 MHz · 375 kbit/s",
        Digital::Ofdm(4),
        375e3,
        1.08e6,
        5.0,
        1e-5,
        "Dal terminale alla stazione base: è il verso che limita la copertura (il terminale ha 23 dBm, la stazione 46).",
    )],
    eirp_max_dbm: 25.0,
    regulation: "3GPP TS 36.101: terminale in classe di potenza 3, 23 dBm ±2 dB",
    duty_cycle: None,
    integral_antenna: false,
    uses: "Tracker, contatori e allarmi collegati alla rete cellulare.",
};

/// Uno standard libero: frequenza e modulazione a scelta.
pub const CUSTOM: Standard = Standard {
    id: "custom",
    name: "Personalizzato",
    f_lo: 1e6,
    f_hi: 100e9,
    f0: 2.44e9,
    modes: &[
        digital("c-bpsk", "BPSK", Digital::Bpsk, 1e6, 1.5e6, 0.0, 1e-5, ""),
        digital("c-qpsk", "QPSK", Digital::Qpsk, 2e6, 1.5e6, 0.0, 1e-5, ""),
        digital(
            "c-8psk",
            "8-PSK",
            Digital::Psk(8),
            3e6,
            1.5e6,
            0.0,
            1e-5,
            "",
        ),
        digital(
            "c-16qam",
            "16-QAM",
            Digital::Qam(16),
            4e6,
            1.5e6,
            0.0,
            1e-5,
            "",
        ),
        digital(
            "c-64qam",
            "64-QAM",
            Digital::Qam(64),
            6e6,
            1.5e6,
            0.0,
            1e-5,
            "",
        ),
        digital(
            "c-fsk",
            "2-FSK non coerente",
            Digital::Fsk,
            0.5e6,
            1e6,
            0.0,
            1e-5,
            "",
        ),
        digital("c-ook", "OOK", Digital::Ook, 0.5e6, 0.75e6, 0.0, 1e-5, ""),
        Mode {
            id: "c-am",
            name: "AM (voce, m = 0,8)",
            modulation: Modulation::Analog(Analog::Am { m: 0.8 }, 4000.0),
            rate: 0.0,
            bandwidth: 8000.0,
            coding_gain_db: 0.0,
            reference: 12.0,
            note: "",
        },
        Mode {
            id: "c-ssb",
            name: "SSB (voce)",
            modulation: Modulation::Analog(Analog::Ssb, 3000.0),
            rate: 0.0,
            bandwidth: 3000.0,
            coding_gain_db: 0.0,
            reference: 12.0,
            note: "",
        },
        Mode {
            id: "c-fm",
            name: "FM larga (β = 5, musica)",
            modulation: Modulation::Analog(Analog::Fm { beta: 5.0 }, 15000.0),
            rate: 0.0,
            bandwidth: 180e3,
            coding_gain_db: 0.0,
            reference: 12.0,
            note: "Come la radio FM: 75 kHz di deviazione su 15 kHz di audio.",
        },
    ],
    eirp_max_dbm: 60.0,
    regulation: "Nessun limite impostato: controlla il piano nazionale delle frequenze",
    duty_cycle: None,
    integral_antenna: false,
    uses: "Esperimenti didattici: scegli tu frequenza, modulazione e bit rate.",
};

pub const STANDARDS: [Standard; 9] = [
    BLE, ZIGBEE, WIFI24, WIFI5, LORA, ISM433, PMR446, LTEM, CUSTOM,
];

/// I rapporti di codice che si possono scegliere nel modo personalizzato: (rapporto,
/// nome, guadagno di codifica stimato in dB). Sono i codici convoluzionali del Wi-Fi
/// (vincolo 7, decodifica di Viterbi), con i guadagni usati anche nei modi dello standard.
pub const CODE_RATES: [(f64, &str, f64); 5] = [
    (1.0, "senza codice", 0.0),
    (5.0 / 6.0, "codice 5/6", 2.0),
    (0.75, "codice 3/4", 2.5),
    (2.0 / 3.0, "codice 2/3", 2.7),
    (0.5, "codice 1/2", 3.0),
];

/// Il guadagno di codifica (dB) del rapporto di codice più vicino.
pub fn code_gain(r: f64) -> f64 {
    CODE_RATES
        .iter()
        .min_by(|a, b| (a.0 - r).abs().total_cmp(&(b.0 - r).abs()))
        .map(|c| c.2)
        .unwrap_or(0.0)
}

/// Il nome del rapporto di codice più vicino.
pub fn code_name(r: f64) -> &'static str {
    CODE_RATES
        .iter()
        .min_by(|a, b| (a.0 - r).abs().total_cmp(&(b.0 - r).abs()))
        .map(|c| c.1)
        .unwrap_or("")
}

/// Il modo di un ponte Wi-Fi con larghezza di canale `w` (MHz) e indice `mcs`.
pub fn wifi_id(standard: &str, w: u32, mcs: u32) -> String {
    match standard {
        "wifi24" => format!("n{w}mcs{mcs}"),
        _ => format!("ac{w}mcs{mcs}"),
    }
}

/// Larghezza di canale (MHz) e MCS di un modo Wi-Fi (`ac80mcs4` → (80, 4)).
pub fn wifi_parts(id: &str) -> Option<(u32, u32)> {
    let rest = id.strip_prefix("ac").or_else(|| id.strip_prefix('n'))?;
    let (w, m) = rest.split_once("mcs")?;
    Some((w.parse().ok()?, m.parse().ok()?))
}

pub fn by_id(id: &str) -> Option<&'static Standard> {
    STANDARDS.iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modi_coerenti() {
        for s in &STANDARDS {
            assert!(s.f_lo < s.f_hi && s.contains(s.f0), "{}", s.id);
            assert!(!s.modes.is_empty());
            for m in s.modes {
                assert!(m.bandwidth > 0.0, "{}", m.id);
                assert!(m.modulation.is_analog() || m.rate > 0.0, "{}", m.id);
            }
        }
    }
}
