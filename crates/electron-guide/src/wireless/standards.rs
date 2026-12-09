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
    name: "Wi-Fi 2,4 GHz (802.11n, 20 MHz)",
    f_lo: 2.400e9,
    f_hi: 2.4835e9,
    f0: 2.437e9,
    modes: &[
        digital(
            "mcs0",
            "MCS0 · BPSK 1/2 · 6,5 Mbit/s",
            Digital::Ofdm(2),
            6.5e6,
            16.6e6,
            3.0,
            1e-5,
            "Il modo più robusto: quello che resta ai bordi della copertura.",
        ),
        digital(
            "mcs2",
            "MCS2 · QPSK 3/4 · 19,5 Mbit/s",
            Digital::Ofdm(4),
            19.5e6,
            16.6e6,
            2.5,
            1e-5,
            "",
        ),
        digital(
            "mcs4",
            "MCS4 · 16-QAM 3/4 · 39 Mbit/s",
            Digital::Ofdm(16),
            39e6,
            16.6e6,
            2.5,
            1e-5,
            "",
        ),
        digital(
            "mcs7",
            "MCS7 · 64-QAM 5/6 · 65 Mbit/s",
            Digital::Ofdm(64),
            65e6,
            16.6e6,
            2.0,
            1e-5,
            "Il più veloce a 20 MHz con un flusso: chiede circa 25 dB di SNR.",
        ),
    ],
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
    modes: &[
        digital(
            "ac20mcs0",
            "20 MHz · MCS0 · BPSK 1/2 · 6,5 Mbit/s",
            Digital::Ofdm(2),
            6.5e6,
            16.6e6,
            3.0,
            1e-5,
            "",
        ),
        digital(
            "ac80mcs4",
            "80 MHz · MCS4 · 16-QAM 3/4 · 175 Mbit/s",
            Digital::Ofdm(16),
            175.5e6,
            76e6,
            2.5,
            1e-5,
            "",
        ),
        digital(
            "ac80mcs9",
            "80 MHz · MCS9 · 256-QAM 5/6 · 390 Mbit/s",
            Digital::Ofdm(256),
            390e6,
            76e6,
            2.0,
            1e-5,
            "Serve un SNR di oltre 30 dB: solo con antenne direttive e vista libera.",
        ),
    ],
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
