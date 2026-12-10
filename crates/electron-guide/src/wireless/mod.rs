//! Progetto guidato di un collegamento radio.
//!
//! Si parte dalle specifiche ([`Specs`]: standard, distanza, ambiente, bit rate,
//! affidabilità) e si arriva a una catena di componenti veri ([`Chain`]) con il bilancio
//! di collegamento ([`Design`]) e le verifiche di ogni passo. Il verso calcolato è
//! dal trasmettitore (nodo A) al ricevitore (nodo B); in un collegamento simmetrico i due
//! nodi montano le stesse parti e il conto vale anche al contrario.
//!
//! I passi della procedura sono in [`STEPS`]:
//!
//! 0. Cosa e dove: standard, modo, frequenza, bit rate, i due punti (sulla mappa) e la
//!    distanza;
//! 1. Canale: modello di propagazione, zona di Fresnel, margine di evanescenza;
//! 2. Modulazione: BER contro Eb/N0, capacità di Shannon, tempo in aria;
//! 3. Componenti: radio, front-end, LNA, filtri, antenne e compatibilità;
//! 4. Bilancio: livelli lungo la catena, sensibilità, margine e portata;
//! 5. Sistema: lo schema a blocchi completo con consumi ed elenco delle parti.

pub mod parts;
pub mod standards;
pub mod terrain;

use electron_rf::cascade::{self, Cascade, Stage};
use electron_rf::modulation::{self, lin_to_db};
use electron_rf::propagation::{self, Fading, Model};

use crate::{dbm, distance, num, rate, signed, Check, Status, StepInfo};
use parts::{Kind, Part, PARTS};
use standards::{Mode, Modulation, Standard, STANDARDS};
use terrain::{PathCheck, Profile};

pub const STEPS: [StepInfo; 6] = [
    StepInfo {
        title: "Cosa e dove",
        subtitle: "Che cosa deve fare e tra quali punti",
        sheet: "collegamento-radio",
    },
    StepInfo {
        title: "Canale",
        subtitle: "Quanto si perde nel percorso",
        sheet: "collegamento-radio",
    },
    StepInfo {
        title: "Modulazione",
        subtitle: "Quanto segnale serve per i bit giusti",
        sheet: "modulazioni",
    },
    StepInfo {
        title: "Componenti",
        subtitle: "Radio, front-end, filtri, antenne",
        sheet: "collegamento-radio",
    },
    StepInfo {
        title: "Bilancio",
        subtitle: "Livelli, sensibilità e margine",
        sheet: "collegamento-radio",
    },
    StepInfo {
        title: "Sistema",
        subtitle: "Schema a blocchi ed elenco parti",
        sheet: "collegamento-radio",
    },
];

/// L'ambiente in cui viaggia il segnale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// Antenne alte e prima zona di Fresnel libera: spazio libero.
    LineOfSight,
    /// Campo aperto con antenne basse: due raggi.
    OpenField,
    Suburban,
    Urban,
    Home,
    Office,
    Factory,
}

impl Environment {
    pub const ALL: [Environment; 7] = [
        Environment::LineOfSight,
        Environment::OpenField,
        Environment::Suburban,
        Environment::Urban,
        Environment::Home,
        Environment::Office,
        Environment::Factory,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Environment::LineOfSight => "Vista libera, antenne alte",
            Environment::OpenField => "Campo aperto, antenne basse",
            Environment::Suburban => "Periferia (macrocella)",
            Environment::Urban => "Città (macrocella)",
            Environment::Home => "Dentro casa",
            Environment::Office => "Ufficio",
            Environment::Factory => "Capannone, magazzino",
        }
    }

    pub fn outdoor(&self) -> bool {
        !matches!(
            self,
            Environment::Home | Environment::Office | Environment::Factory
        )
    }

    pub fn indoor(&self) -> bool {
        !self.outdoor()
    }

    /// Lo scarto tipo dell'ombra lenta (dB).
    pub fn shadow_db(&self) -> f64 {
        match self {
            Environment::LineOfSight => 2.0,
            Environment::OpenField => 4.0,
            Environment::Suburban | Environment::Urban | Environment::Office => 8.0,
            Environment::Home => 7.0,
            Environment::Factory => 6.0,
        }
    }

    pub fn fading(&self) -> Fading {
        match self {
            Environment::LineOfSight => Fading::None,
            Environment::OpenField | Environment::Factory => Fading::Rician,
            _ => Fading::Rayleigh,
        }
    }
}

/// L'attenuazione tipica di una parete in laterizio (dB): cresce con la frequenza.
pub fn wall_loss_db(f: f64) -> f64 {
    5.0 + 2.5 * (f / 1e9).log2().max(0.0)
}

/// Che antenne si preferiscono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntennaPref {
    Omni,
    Directional,
    Any,
}

impl AntennaPref {
    pub fn label(&self) -> &'static str {
        match self {
            AntennaPref::Omni => "Omnidirezionali (nodi mobili, a stella)",
            AntennaPref::Directional => "Direttive (punto-punto, puntate)",
            AntennaPref::Any => "Indifferente: decide la procedura",
        }
    }
}

/// Le specifiche del collegamento.
#[derive(Debug, Clone, PartialEq)]
pub struct Specs {
    /// Indice in [`STANDARDS`].
    pub standard: usize,
    /// Indice nei modi dello standard.
    pub mode: usize,
    pub f: f64,
    pub distance: f64,
    /// La distanza minima tra i nodi: dà il segnale più forte che il ricevitore deve
    /// reggere.
    pub min_distance: f64,
    /// Il bit rate che serve all'applicazione.
    pub rate_needed: f64,
    pub env: Environment,
    /// Altezza dell'antenna del trasmettitore e del ricevitore (m).
    pub ht: f64,
    pub hr: f64,
    pub walls: u32,
    pub antennas: AntennaPref,
    /// Probabilità che il collegamento funzioni (0,99 = 99 %).
    pub availability: f64,
    /// BER voluta (digitali).
    pub ber: f64,
    /// SNR voluto in uscita, dB (analogiche).
    pub snr_out_db: f64,
    /// Tensione di alimentazione dei nodi (V).
    pub vdd: f64,
    /// Perdita di cavi e connettori per ogni lato (dB).
    pub cable_db: f64,
    /// Byte utili per messaggio (per il tempo in aria).
    pub payload: u32,
    /// Quota del suolo sotto le antenne A e B (m sul livello del mare).
    pub alt_a: f64,
    pub alt_b: f64,
    /// Il profilo del terreno da A a B, se importato da un file GPX o KML.
    pub profile: Option<Profile>,
    /// Modo personalizzato: velocità di simbolo (baud) e rapporto di codice (1 = nessuno).
    pub sym_rate: f64,
    pub code_rate: f64,
    /// Bilancio energetico del nodo A: batteria (Wh, 0 = alimentato da rete), temperatura
    /// minima (°C), frazione del tempo in trasmissione, ore di autonomia volute e altri
    /// carichi sullo stesso nodo (telecamera, codificatore, W).
    pub battery_wh: f64,
    pub temp_c: f64,
    pub duty_tx: f64,
    pub hours_needed: f64,
    pub extra_w: f64,
}

impl Specs {
    pub fn standard(&self) -> &'static Standard {
        &STANDARDS[self.standard.min(STANDARDS.len() - 1)]
    }

    /// Il modo scelto. Nello standard personalizzato modulazione, velocità di simbolo e
    /// codice si combinano liberamente: bit rate e banda vengono da lì.
    pub fn mode(&self) -> Mode {
        let s = self.standard();
        let mut m = s.modes[self.mode.min(s.modes.len() - 1)];
        if s.id == "custom" {
            if let Modulation::Digital(d) = m.modulation {
                let rs = self.sym_rate.max(1.0);
                let coded = !matches!(
                    d,
                    modulation::Digital::Ook
                        | modulation::Digital::Fsk
                        | modulation::Digital::Gfsk
                        | modulation::Digital::Dbpsk
                );
                let r = if coded { self.code_rate } else { 1.0 };
                m.rate = rs * d.bits() * r;
                // La banda di rumore del filtro adattato è pari alla velocità di simbolo;
                // la FSK ha due toni e ne occupa il doppio.
                m.bandwidth = if d == modulation::Digital::Fsk {
                    2.0 * rs
                } else {
                    rs
                };
                m.coding_gain_db = standards::code_gain(r);
            }
        }
        m
    }

    /// Se il modo è uno di quelli Wi-Fi a larghezza di canale e MCS combinabili.
    pub fn wifi(&self) -> bool {
        matches!(self.standard().id, "wifi24" | "wifi5")
    }

    /// Il profilo del percorso: quello importato o, senza file, il suolo in linea retta
    /// tra le due quote.
    pub fn path_profile(&self) -> Profile {
        self.profile
            .clone()
            .unwrap_or_else(|| Profile::straight(self.distance, self.alt_a, self.alt_b))
    }

    /// La geometria del percorso: distanza vera, inclinazioni e Fresnel.
    pub fn path(&self) -> PathCheck {
        terrain::analyze(&self.path_profile(), self.ht, self.hr, self.f)
    }

    /// La distanza vera tra le antenne, contando il dislivello.
    pub fn slant(&self) -> f64 {
        let dz = (self.alt_b + self.hr) - (self.alt_a + self.ht);
        (self.distance * self.distance + dz * dz).sqrt()
    }

    /// Carica un profilo: distanza e quote vengono dal file.
    pub fn set_profile(&mut self, p: Profile) {
        self.distance = p.length().round().max(1.0);
        self.alt_a = p.start_alt();
        self.alt_b = p.end_alt();
        self.profile = Some(p);
    }

    /// Il modello di propagazione dell'ambiente a questa frequenza.
    pub fn model(&self) -> Model {
        let hata_ok = (150e6..=2000e6).contains(&self.f);
        match self.env {
            Environment::LineOfSight => Model::FreeSpace,
            Environment::OpenField => Model::TwoRay {
                ht: self.ht,
                hr: self.hr,
            },
            Environment::Suburban if hata_ok => Model::Hata {
                hb: self.ht.max(self.hr).max(10.0),
                hm: self.ht.min(self.hr).clamp(1.0, 10.0),
                suburban: true,
            },
            Environment::Urban if hata_ok => Model::Hata {
                hb: self.ht.max(self.hr).max(10.0),
                hm: self.ht.min(self.hr).clamp(1.0, 10.0),
                suburban: false,
            },
            Environment::Suburban => Model::LogDistance { n: 3.0 },
            Environment::Urban => Model::LogDistance { n: 3.5 },
            Environment::Home => Model::Indoor {
                n: 28.0,
                walls: self.walls,
                wall_db: wall_loss_db(self.f),
            },
            Environment::Office => Model::Indoor {
                n: 30.0,
                walls: self.walls,
                wall_db: wall_loss_db(self.f),
            },
            Environment::Factory => Model::Indoor {
                n: 21.0,
                walls: self.walls,
                wall_db: wall_loss_db(self.f),
            },
        }
    }

    pub fn fade_margin(&self) -> f64 {
        propagation::fade_margin(self.availability, self.env.shadow_db(), self.env.fading())
    }

    /// Imposta lo standard e rimette frequenza e modo validi.
    pub fn set_standard(&mut self, i: usize) {
        self.standard = i.min(STANDARDS.len() - 1);
        let s = self.standard();
        if !s.contains(self.f) || s.id != "custom" {
            self.f = s.f0;
        }
        self.mode = self.mode.min(s.modes.len() - 1);
        if s.id != "custom" {
            self.mode = 0;
        }
    }
}

impl Default for Specs {
    fn default() -> Self {
        scenarios()[0].specs.clone()
    }
}

/// Un esempio da cui partire.
#[derive(Debug, Clone)]
pub struct Scenario {
    pub name: &'static str,
    pub specs: Specs,
}

fn std_index(id: &str) -> usize {
    STANDARDS.iter().position(|s| s.id == id).unwrap_or(0)
}

/// L'indice di un modo nel suo standard.
pub fn mode_index(standard: &str, mode: &str) -> usize {
    STANDARDS[std_index(standard)]
        .modes
        .iter()
        .position(|m| m.id == mode)
        .unwrap_or(0)
}

/// Gli esempi: ognuno mostra un caso tipico.
pub fn scenarios() -> Vec<Scenario> {
    let base = Specs {
        standard: 0,
        mode: 0,
        f: 2.44e9,
        distance: 20.0,
        min_distance: 0.5,
        rate_needed: 10e3,
        env: Environment::Home,
        ht: 1.2,
        hr: 1.2,
        walls: 2,
        antennas: AntennaPref::Omni,
        availability: 0.95,
        ber: 1e-3,
        snr_out_db: 20.0,
        vdd: 3.0,
        cable_db: 0.0,
        payload: 20,
        alt_a: 0.0,
        alt_b: 0.0,
        profile: None,
        sym_rate: 1e6,
        code_rate: 1.0,
        battery_wh: 0.0,
        temp_c: 20.0,
        duty_tx: 0.01,
        hours_needed: 24.0,
        extra_w: 0.0,
    };
    let s = |name, f: fn(&mut Specs)| {
        let mut sp = base.clone();
        f(&mut sp);
        Scenario { name, specs: sp }
    };
    vec![
        s("Sensore BLE in casa, 20 m e due muri", |_| {}),
        s("Domotica Zigbee in ufficio, 20 m", |sp| {
            sp.standard = std_index("zigbee");
            sp.f = 2.44e9;
            sp.distance = 20.0;
            sp.env = Environment::Office;
            sp.walls = 2;
            sp.ber = 1e-4;
            sp.rate_needed = 20e3;
        }),
        s("Contatore LoRa a 3 km in periferia", |sp| {
            sp.standard = std_index("lora");
            sp.f = 868.1e6;
            sp.mode = 2;
            sp.distance = 3000.0;
            sp.env = Environment::Suburban;
            sp.ht = 30.0;
            sp.hr = 1.5;
            sp.walls = 0;
            sp.ber = 1e-5;
            sp.rate_needed = 100.0;
            sp.antennas = AntennaPref::Any;
            sp.vdd = 3.3;
            sp.cable_db = 1.0;
            sp.min_distance = 5.0;
        }),
        s("Ponte Wi-Fi 5 GHz tra due edifici, 4 km", |sp| {
            sp.standard = std_index("wifi5");
            sp.f = 5.6e9;
            sp.mode = mode_index("wifi5", "ac80mcs4");
            sp.distance = 4000.0;
            sp.env = Environment::LineOfSight;
            sp.ht = 15.0;
            sp.hr = 15.0;
            sp.walls = 0;
            sp.ber = 1e-5;
            sp.rate_needed = 100e6;
            sp.antennas = AntennaPref::Directional;
            sp.availability = 0.999;
            sp.vdd = 24.0;
            sp.cable_db = 0.5;
            sp.min_distance = 4000.0;
        }),
        s("Telecomando 433 MHz OOK in giardino, 60 m", |sp| {
            sp.standard = std_index("ism433");
            sp.f = 433.92e6;
            sp.distance = 60.0;
            sp.env = Environment::OpenField;
            sp.ht = 1.0;
            sp.hr = 1.5;
            sp.walls = 0;
            sp.rate_needed = 1000.0;
            sp.vdd = 3.3;
            sp.availability = 0.9;
        }),
        s("Walkie-talkie PMR446 in campagna, 2 km", |sp| {
            sp.standard = std_index("pmr446");
            sp.f = 446.05e6;
            sp.distance = 2000.0;
            sp.env = Environment::OpenField;
            sp.ht = 1.5;
            sp.hr = 1.5;
            sp.walls = 0;
            sp.snr_out_db = 20.0;
            sp.vdd = 3.7;
            sp.availability = 0.9;
            sp.min_distance = 2.0;
        }),
        s("Tracker LTE-M a 2 km dalla cella", |sp| {
            sp.standard = std_index("ltem");
            sp.f = 847e6;
            sp.distance = 2000.0;
            sp.env = Environment::Suburban;
            sp.ht = 1.5;
            sp.hr = 30.0;
            sp.walls = 0;
            sp.ber = 1e-5;
            sp.rate_needed = 50e3;
            sp.antennas = AntennaPref::Any;
            sp.vdd = 3.7;
            sp.availability = 0.95;
            sp.min_distance = 200.0;
        }),
        s("Esperimento: QPSK a 10 GHz, 1 km in vista", |sp| {
            sp.standard = std_index("custom");
            sp.mode = 1;
            sp.f = 10e9;
            sp.distance = 1000.0;
            sp.env = Environment::LineOfSight;
            sp.ht = 10.0;
            sp.hr = 10.0;
            sp.walls = 0;
            sp.ber = 1e-6;
            sp.rate_needed = 1e6;
            sp.antennas = AntennaPref::Directional;
            sp.vdd = 5.0;
        }),
        s("Diretta video dalla Marzola a Pergine, 5 GHz", |sp| {
            sp.standard = std_index("wifi5");
            sp.f = 5.6e9;
            sp.mode = mode_index("wifi5", "ac20mcs0");
            sp.distance = 5230.0;
            sp.alt_a = 1726.0;
            sp.alt_b = 472.0;
            sp.env = Environment::LineOfSight;
            sp.ht = 3.0;
            sp.hr = 15.0;
            sp.walls = 0;
            sp.ber = 1e-6;
            sp.rate_needed = 4.5e6;
            sp.antennas = AntennaPref::Directional;
            sp.availability = 0.999;
            sp.vdd = 24.0;
            sp.cable_db = 0.5;
            sp.min_distance = 5000.0;
            // Una giornata di gara a settembre, con una power station portatile.
            sp.battery_wh = 300.0;
            sp.temp_c = 5.0;
            sp.duty_tx = 0.8;
            sp.hours_needed = 10.0;
            sp.extra_w = 8.0;
        }),
    ]
}

/// Le parti scelte, per indice in [`PARTS`]. Il verso è da A (trasmette) a B (riceve).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chain {
    pub tx_radio: usize,
    /// Front-end usato come PA.
    pub tx_fem: Option<usize>,
    pub tx_filter: Option<usize>,
    pub tx_ant: usize,
    pub rx_ant: usize,
    pub rx_filter: Option<usize>,
    /// LNA o front-end usato come LNA.
    pub rx_lna: Option<usize>,
    pub rx_radio: usize,
}

/// I posti della catena, nell'ordine del segnale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    TxRadio,
    TxFem,
    TxFilter,
    TxAnt,
    RxAnt,
    RxFilter,
    RxLna,
    RxRadio,
}

impl Slot {
    pub const ALL: [Slot; 8] = [
        Slot::TxRadio,
        Slot::TxFem,
        Slot::TxFilter,
        Slot::TxAnt,
        Slot::RxAnt,
        Slot::RxFilter,
        Slot::RxLna,
        Slot::RxRadio,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Slot::TxRadio => "Radio che trasmette (A)",
            Slot::TxFem => "Amplificatore di potenza (PA)",
            Slot::TxFilter => "Filtro in trasmissione",
            Slot::TxAnt => "Antenna di A",
            Slot::RxAnt => "Antenna di B",
            Slot::RxFilter => "Filtro in ricezione",
            Slot::RxLna => "Amplificatore a basso rumore (LNA)",
            Slot::RxRadio => "Radio che riceve (B)",
        }
    }

    pub fn optional(&self) -> bool {
        matches!(
            self,
            Slot::TxFem | Slot::TxFilter | Slot::RxFilter | Slot::RxLna
        )
    }

    pub fn get(&self, c: &Chain) -> Option<usize> {
        match self {
            Slot::TxRadio => Some(c.tx_radio),
            Slot::TxFem => c.tx_fem,
            Slot::TxFilter => c.tx_filter,
            Slot::TxAnt => Some(c.tx_ant),
            Slot::RxAnt => Some(c.rx_ant),
            Slot::RxFilter => c.rx_filter,
            Slot::RxLna => c.rx_lna,
            Slot::RxRadio => Some(c.rx_radio),
        }
    }

    /// Le parti che possono stare in questo posto con queste specifiche (frequenza,
    /// standard e verso; l'alimentazione si verifica dopo).
    pub fn candidates(&self, s: &Specs) -> Vec<usize> {
        let st = s.standard();
        let custom = st.id == "custom";
        let ok = |p: &Part| p.covers(s.f) && p.fits(st.id) && (custom || !parts::is_didactic(p));
        let of = |k: Kind| -> Vec<usize> {
            PARTS
                .iter()
                .enumerate()
                .filter(|(_, p)| p.kind == k && ok(p))
                .map(|(i, _)| i)
                .collect()
        };
        match self {
            Slot::TxRadio => PARTS
                .iter()
                .enumerate()
                .filter(|(_, p)| p.can_tx() && p.supports(st.id, s.mode().id) && ok(p))
                .map(|(i, _)| i)
                .collect(),
            Slot::RxRadio => PARTS
                .iter()
                .enumerate()
                .filter(|(_, p)| p.can_rx() && p.supports(st.id, s.mode().id) && ok(p))
                .map(|(i, _)| i)
                .collect(),
            Slot::TxFem => of(Kind::Fem),
            Slot::TxFilter | Slot::RxFilter => of(Kind::Filter),
            Slot::TxAnt | Slot::RxAnt => of(Kind::Antenna)
                .into_iter()
                .filter(|&i| {
                    let a = &PARTS[i];
                    let side = if *self == Slot::TxAnt {
                        a.can_tx()
                    } else {
                        a.can_rx()
                    };
                    side && (s.antennas != AntennaPref::Omni || !a.directional)
                })
                .collect(),
            Slot::RxLna => {
                let mut v = of(Kind::Lna);
                v.extend(of(Kind::Fem));
                v
            }
        }
    }
}

/// Una scelta imposta dall'utente per un posto della catena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Auto,
    None,
    Part(usize),
}

/// Un punto del diagramma dei livelli.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub label: String,
    /// Il segnale (dBm) dopo il blocco.
    pub signal: f64,
    /// Il rumore (dBm) nello stesso punto, solo in ricezione.
    pub noise: Option<f64>,
}

/// Il progetto calcolato.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub specs: Specs,
    pub chain: Chain,
    pub model: Model,
    pub bandwidth: f64,
    pub rate: f64,
    /// Potenza in uscita dalla radio (dBm).
    pub p_radio: f64,
    /// Potenza al connettore d'antenna di A, dopo filtro e cavo (dBm).
    pub p_tx_port: f64,
    pub eirp: f64,
    /// L'EIRP che si avrebbe con la potenza massima, se è stata ridotta per stare nel
    /// limite.
    pub eirp_unlimited: Option<f64>,
    pub g_tx: f64,
    pub g_rx: f64,
    pub mismatch_tx: f64,
    pub mismatch_rx: f64,
    pub path_loss: f64,
    pub fade_margin: f64,
    /// Potenza (mediana) ai morsetti dell'antenna di B.
    pub p_rx: f64,
    pub stages: Vec<Stage>,
    pub cascade: Cascade,
    /// Rumore riportato all'ingresso: kTB + NF (dBm).
    pub noise_floor: f64,
    /// SNR mediano nella banda.
    pub snr: f64,
    /// Eb/N0 mediano (digitali) o γ = S/(N0·W) (analogiche), dB.
    pub ebn0: f64,
    /// SNR che la teoria chiede per la qualità voluta.
    pub snr_req: f64,
    /// Eb/N0 (o γ) che la teoria chiede, codifica compresa.
    pub ebn0_req: f64,
    /// Quanto la radio di B perde rispetto alla teoria (dB); negativo se fa meglio.
    pub impl_loss: f64,
    /// Sensibilità della radio da sola (datasheet o teoria).
    pub sens_radio: f64,
    /// Sensibilità del ricevitore completo, ai morsetti d'antenna.
    pub sensitivity: f64,
    /// Margine sulla mediana: p_rx − sensibilità.
    pub margin: f64,
    /// Margine dopo aver tolto quello di evanescenza.
    pub link_margin: f64,
    pub max_range: f64,
    /// Capacità di Shannon con il segnale al limite dell'evanescenza.
    pub capacity: f64,
    /// Segnale più forte (alla distanza minima) ai morsetti d'antenna.
    pub strongest: f64,
    pub levels_tx: Vec<Level>,
    pub levels_rx: Vec<Level>,
    pub time_on_air: Option<f64>,
    pub i_tx_ma: f64,
    pub i_rx_ma: f64,
    /// La geometria del percorso (distanza vera, inclinazioni, Fresnel lungo il profilo).
    pub path: PathCheck,
    /// Il verso di ritorno, da B ad A (le conferme, ACK): `None` se una delle due radio
    /// sa solo trasmettere o solo ricevere.
    pub reverse: Option<Reverse>,
    pub energy: Energy,
    pub checks: Vec<Check>,
}

/// Il bilancio del verso di ritorno.
#[derive(Debug, Clone, PartialEq)]
pub struct Reverse {
    pub chain: Chain,
    pub eirp: f64,
    pub p_rx: f64,
    pub sensitivity: f64,
    /// Margine dopo l'evanescenza.
    pub link_margin: f64,
}

/// Il bilancio energetico dei due nodi.
#[derive(Debug, Clone, PartialEq)]
pub struct Energy {
    /// Potenza media assorbita dal nodo A e dal nodo B (W), altri carichi compresi per A.
    pub p_a: f64,
    pub p_b: f64,
    /// Energia al giorno del nodo A (Wh).
    pub wh_day_a: f64,
    /// Frazione della capacità che la batteria dà alla temperatura minima.
    pub derate: f64,
    /// Autonomia del nodo A con la batteria (ore), se c'è una batteria.
    pub autonomy_h: Option<f64>,
    /// Se la radio resta in ascolto tra un pacchetto e l'altro (Wi-Fi) o dorme (sensori).
    pub always_on: bool,
}

/// La capacità utile di una batteria al litio alla temperatura `t` (°C), rispetto a
/// quella a 20 °C: valori tipici delle curve di scarica dei costruttori (Li-ion e LiFePO4
/// sono simili; il piombo perde un po' di più).
pub fn cold_derate(t: f64) -> f64 {
    const T: [(f64, f64); 6] = [
        (-30.0, 0.45),
        (-20.0, 0.6),
        (-10.0, 0.75),
        (0.0, 0.85),
        (10.0, 0.95),
        (20.0, 1.0),
    ];
    if t <= T[0].0 {
        return T[0].1;
    }
    for w in T.windows(2) {
        if t <= w[1].0 {
            let k = (t - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + k * (w[1].1 - w[0].1);
        }
    }
    1.0
}

/// La catena al contrario: trasmette la radio di B con la sua antenna, riceve A. Un
/// front-end (PA + LNA) lavora nei due versi; un LNA da solo no (in trasmissione si
/// scavalca con il commutatore).
pub fn reversed(c: &Chain) -> Option<Chain> {
    if !part(c.rx_radio).can_tx() || !part(c.tx_radio).can_rx() {
        return None;
    }
    let fem = |i: Option<usize>| i.filter(|&i| part(i).kind == Kind::Fem);
    Some(Chain {
        tx_radio: c.rx_radio,
        tx_fem: fem(c.rx_lna),
        tx_filter: c.rx_filter,
        tx_ant: c.rx_ant,
        rx_ant: c.tx_ant,
        rx_filter: c.tx_filter,
        rx_lna: fem(c.tx_fem),
        rx_radio: c.tx_radio,
    })
}

fn energy(s: &Specs, c: &Chain) -> Energy {
    let st = s.standard();
    let always_on = matches!(st.id, "wifi24" | "wifi5");
    let ma = |ids: &[Option<usize>], tx: bool| -> f64 {
        ids.iter()
            .flatten()
            .map(|&i| {
                let p = part(i);
                if tx {
                    p.i_tx_ma
                } else if p.can_rx() || p.kind != Kind::Radio {
                    p.i_rx_ma
                } else {
                    0.0
                }
            })
            .sum()
    };
    let a = [Some(c.tx_radio), c.tx_fem];
    let b = [Some(c.rx_radio), c.rx_lna];
    let duty = s.duty_tx.clamp(0.0, 1.0);
    let idle_a = if always_on { ma(&a, false) } else { 0.0 };
    let p_a = s.vdd * (ma(&a, true) * duty + idle_a * (1.0 - duty)) / 1000.0 + s.extra_w;
    // B ascolta sempre; con il Wi-Fi trasmette le conferme, circa un decimo del tempo
    // in aria di A.
    let duty_b = if always_on && part(c.rx_radio).can_tx() {
        0.1 * duty
    } else {
        0.0
    };
    let p_b = s.vdd * (ma(&b, false) * (1.0 - duty_b) + ma(&b, true) * duty_b) / 1000.0;
    let derate = cold_derate(s.temp_c);
    let autonomy_h = (s.battery_wh > 0.0).then(|| s.battery_wh * derate / p_a.max(1e-9));
    Energy {
        p_a,
        p_b,
        wh_day_a: p_a * 24.0,
        derate,
        autonomy_h,
        always_on,
    }
}

fn part(i: usize) -> &'static Part {
    &PARTS[i.min(PARTS.len() - 1)]
}

/// L'SNR (dB, nella banda del modo) che la teoria chiede per la qualità `q` (BER, o SNR
/// d'uscita in dB per le analogiche), con l'Eb/N0 o il γ corrispondente.
pub fn required(mode: &Mode, q: f64) -> (f64, f64) {
    match mode.modulation {
        Modulation::Digital(d) => {
            let e = d.ebn0_for(q) - mode.coding_gain_db;
            (e + lin_to_db(mode.rate / mode.bandwidth), e)
        }
        Modulation::Analog(a, w) => {
            let g = a.gamma_for(q);
            (g - lin_to_db(mode.bandwidth / w), g)
        }
    }
}

/// I numeri principali, senza verifiche: servono anche alla ricerca automatica.
struct Core {
    p_radio: f64,
    p_tx_port: f64,
    eirp: f64,
    eirp_unlimited: Option<f64>,
    mismatch_tx: f64,
    mismatch_rx: f64,
    path_loss: f64,
    p_rx: f64,
    stages: Vec<Stage>,
    cascade: Cascade,
    sens_radio: f64,
    impl_loss: f64,
    snr_req: f64,
    ebn0_req: f64,
    sensitivity: f64,
    strongest: f64,
}

fn core(s: &Specs, c: &Chain) -> Core {
    let st = s.standard();
    let mode = s.mode();
    let quality = if mode.modulation.is_analog() {
        s.snr_out_db
    } else {
        s.ber
    };
    let radio_tx = part(c.tx_radio);
    let ant_tx = part(c.tx_ant);
    let ant_rx = part(c.rx_ant);
    let mismatch_tx = cascade::mismatch_loss_db(ant_tx.vswr);
    let mismatch_rx = cascade::mismatch_loss_db(ant_rx.vswr);
    let tx_filter = c.tx_filter.map(|i| part(i).il_db).unwrap_or(0.0);
    let after_radio = tx_filter + cable_a(s, c) + mismatch_tx;

    // Potenza in trasmissione: la massima, poi ridotta se supera il limite di legge.
    let backoff = match mode.modulation {
        Modulation::Digital(d) => d.pa_backoff_db(),
        Modulation::Analog(modulation::Analog::Fm { .. }, _) => 0.0,
        Modulation::Analog(..) => 6.0,
    };
    let (mut p_radio, mut p_out) = match c.tx_fem.map(part) {
        Some(fem) => {
            let out = (radio_tx.tx_max_dbm + fem.pa_gain_db).min(fem.psat_dbm - backoff);
            (out - fem.pa_gain_db, out)
        }
        None => (radio_tx.tx_max_dbm, radio_tx.tx_max_dbm),
    };
    let eirp_max = p_out - after_radio + ant_tx.gain_dbi;
    let mut eirp_unlimited = None;
    if eirp_max > st.eirp_max_dbm + 1e-9 {
        let cut = eirp_max - st.eirp_max_dbm;
        p_out -= cut;
        p_radio -= cut;
        eirp_unlimited = Some(eirp_max);
    }
    let p_tx_port = p_out - after_radio;
    let eirp = p_tx_port + ant_tx.gain_dbi;

    let model = s.model();
    let path_loss = model.loss_db(s.f, s.slant()) + obstacle_db(s);
    let p_rx = eirp - path_loss + ant_rx.gain_dbi;

    // Catena di ricezione, dai morsetti d'antenna alla radio.
    let radio_rx = part(c.rx_radio);
    let mut stages = Vec::new();
    let feed = cable_b(s, c) + mismatch_rx;
    if feed > 0.0 {
        stages.push(Stage::passive("Cavo e disadattamento", feed));
    }
    if let Some(f) = c.rx_filter.map(part) {
        stages.push(Stage::passive(f.pn, f.il_db));
    }
    if let Some(l) = c.rx_lna.map(part) {
        stages.push(Stage::active(
            l.pn,
            l.gain_db,
            l.nf_db,
            l.iip3_dbm,
            l.op1db_dbm,
        ));
    }
    stages.push(Stage::active(radio_rx.pn, 0.0, radio_rx.nf_db, None, None));
    let cas = cascade::cascade(&stages);

    let kt_b = cascade::thermal_noise_dbm(mode.bandwidth);
    let (snr_ref, _) = required(&mode, mode.reference);
    let (snr_req, ebn0_req) = required(&mode, quality);
    let (sens_radio, impl_loss) = match radio_rx.sensitivity(mode.id) {
        Some(sens) => (sens, sens - (kt_b + radio_rx.nf_db + snr_ref)),
        None => {
            let il = estimated_impl_loss(radio_rx, st);
            (kt_b + radio_rx.nf_db + snr_ref + il, il)
        }
    };
    let sensitivity = kt_b + cas.nf_db + snr_req + impl_loss;
    let strongest =
        eirp - propagation::Model::FreeSpace.loss_db(s.f, s.min_distance) + ant_rx.gain_dbi;
    Core {
        p_radio,
        p_tx_port,
        eirp,
        eirp_unlimited,
        mismatch_tx,
        mismatch_rx,
        path_loss,
        p_rx,
        stages,
        cascade: cas,
        sens_radio,
        impl_loss,
        snr_req,
        ebn0_req,
        sensitivity,
        strongest,
    }
}

/// Il cavo tra radio e antenna di A: non c'è se l'antenna è integrata nella radio.
pub fn cable_a(s: &Specs, c: &Chain) -> f64 {
    if part(c.tx_radio).integrated() {
        0.0
    } else {
        s.cable_db
    }
}

/// Il cavo tra antenna e radio di B.
pub fn cable_b(s: &Specs, c: &Chain) -> f64 {
    if part(c.rx_radio).integrated() {
        0.0
    } else {
        s.cable_db
    }
}

/// La perdita per un ostacolo nella zona di Fresnel, solo con un profilo vero del terreno
/// (senza file il suolo tra le quote è ignoto).
pub fn obstacle_db(s: &Specs) -> f64 {
    if s.profile.is_some() {
        s.path().diffraction_db
    } else {
        0.0
    }
}

/// Quanto la radio perde rispetto alla teoria, in media sui modi che il datasheet
/// elenca: serve a stimare la sensibilità dei modi che non elenca.
fn estimated_impl_loss(radio: &Part, st: &Standard) -> f64 {
    let v: Vec<f64> = radio
        .sens
        .iter()
        .filter_map(|(id, sens)| {
            let m = st.mode(id)?;
            let (snr, _) = required(m, m.reference);
            Some(sens - (cascade::thermal_noise_dbm(m.bandwidth) + radio.nf_db + snr))
        })
        .collect();
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Una radio con antenna integrata va solo con la sua antenna, senza PA né filtri in
/// mezzo; e un'antenna integrata solo con la sua radio.
pub fn consistent(c: &Chain) -> bool {
    let side = |radio: usize, ant: usize, extra: [Option<usize>; 2]| {
        let (r, a) = (part(radio), part(ant));
        if r.integrated() {
            r.pair == a.pn && extra.iter().all(|e| e.is_none())
        } else {
            !a.integrated()
        }
    };
    side(c.tx_radio, c.tx_ant, [c.tx_fem, c.tx_filter])
        && side(c.rx_radio, c.rx_ant, [c.rx_lna, c.rx_filter])
}

/// Il livello del segnale più forte all'ingresso dell'LNA e della radio di B.
fn overload(s: &Specs, c: &Chain, strongest: f64) -> (Option<(f64, f64)>, (f64, f64)) {
    let mut p = strongest - cable_b(s, c) - cascade::mismatch_loss_db(part(c.rx_ant).vswr);
    if let Some(f) = c.rx_filter.map(part) {
        p -= f.il_db;
    }
    let lna = c.rx_lna.map(part).map(|l| {
        let ip1 = l.op1db_dbm.map(|o| o - l.gain_db + 1.0).unwrap_or(-10.0);
        (p, ip1)
    });
    if let Some(l) = c.rx_lna.map(part) {
        p += l.gain_db;
    }
    (lna, (p, part(c.rx_radio).max_input_dbm))
}

/// Calcola il progetto con le parti date.
pub fn evaluate(s: &Specs, c: &Chain) -> Design {
    let st = s.standard();
    let mode = s.mode();
    let k = core(s, c);
    let model = s.model();
    let fade = s.fade_margin();
    let analog = mode.modulation.is_analog();
    let kt_b = cascade::thermal_noise_dbm(mode.bandwidth);
    let noise_floor = kt_b + k.cascade.nf_db;
    let snr = k.p_rx - noise_floor;
    let ebn0 = match mode.modulation {
        Modulation::Digital(_) => snr + lin_to_db(mode.bandwidth / mode.rate),
        Modulation::Analog(_, w) => snr + lin_to_db(mode.bandwidth / w),
    };
    let margin = k.p_rx - k.sensitivity;
    let link_margin = margin - fade;
    let ant_tx = part(c.tx_ant);
    let ant_rx = part(c.rx_ant);
    let max_loss = k.eirp + ant_rx.gain_dbi - k.sensitivity - fade;
    let max_range = model.range_for(s.f, max_loss);
    let capacity = modulation::shannon(
        mode.bandwidth,
        modulation::db_to_lin(snr - fade - k.impl_loss),
    );

    // Livelli lungo la catena.
    let radio_tx = part(c.tx_radio);
    let mut levels_tx = vec![Level {
        label: radio_tx.pn.to_string(),
        signal: k.p_radio,
        noise: None,
    }];
    let mut p = k.p_radio;
    if let Some(f) = c.tx_fem.map(part) {
        p += f.pa_gain_db;
        levels_tx.push(Level {
            label: f.pn.to_string(),
            signal: p,
            noise: None,
        });
    }
    if let Some(f) = c.tx_filter.map(part) {
        p -= f.il_db;
        levels_tx.push(Level {
            label: f.pn.to_string(),
            signal: p,
            noise: None,
        });
    }
    levels_tx.push(Level {
        label: "EIRP".into(),
        signal: k.eirp,
        noise: None,
    });
    let mut levels_rx = vec![Level {
        label: "Antenna B".into(),
        signal: k.p_rx,
        noise: Some(kt_b),
    }];
    let mut sig = k.p_rx;
    let mut g = 0.0;
    for (i, st) in k.stages.iter().enumerate() {
        sig += st.gain_db;
        g += st.gain_db;
        levels_rx.push(Level {
            label: st.name.clone(),
            signal: sig,
            noise: Some(kt_b + k.cascade.nf_after[i] + g),
        });
    }

    let time_on_air = (st.id == "lora").then(|| {
        let sf = match mode.modulation {
            Modulation::Digital(modulation::Digital::Orthogonal(m)) => (m as f64).log2() as u32,
            _ => 7,
        };
        modulation::lora_time_on_air(sf, mode.bandwidth, s.payload, 1)
    });

    let sum = |sel: fn(&Part) -> f64, ids: &[Option<usize>]| -> f64 {
        ids.iter().flatten().map(|&i| sel(part(i))).sum::<f64>()
    };
    let i_tx_ma = sum(|p| p.i_tx_ma, &[Some(c.tx_radio), c.tx_fem]);
    let i_rx_ma = sum(|p| p.i_rx_ma, &[Some(c.rx_radio), c.rx_lna]);

    let mut d = Design {
        specs: s.clone(),
        chain: *c,
        model,
        bandwidth: mode.bandwidth,
        rate: mode.rate,
        p_radio: k.p_radio,
        p_tx_port: k.p_tx_port,
        eirp: k.eirp,
        eirp_unlimited: k.eirp_unlimited,
        g_tx: ant_tx.gain_dbi,
        g_rx: ant_rx.gain_dbi,
        mismatch_tx: k.mismatch_tx,
        mismatch_rx: k.mismatch_rx,
        path_loss: k.path_loss,
        fade_margin: fade,
        p_rx: k.p_rx,
        stages: k.stages,
        cascade: k.cascade,
        noise_floor,
        snr,
        ebn0,
        snr_req: k.snr_req,
        ebn0_req: k.ebn0_req,
        impl_loss: k.impl_loss,
        sens_radio: k.sens_radio,
        sensitivity: k.sensitivity,
        margin,
        link_margin,
        max_range,
        capacity,
        strongest: k.strongest,
        levels_tx,
        levels_rx,
        time_on_air,
        i_tx_ma,
        i_rx_ma,
        path: s.path(),
        reverse: reversed(c).map(|rc| {
            let k = core(s, &rc);
            Reverse {
                chain: rc,
                eirp: k.eirp,
                p_rx: k.p_rx,
                sensitivity: k.sensitivity,
                link_margin: k.p_rx - k.sensitivity - fade,
            }
        }),
        energy: energy(s, c),
        checks: Vec::new(),
    };
    d.checks = checks(&d, analog);
    d
}

fn checks(d: &Design, analog: bool) -> Vec<Check> {
    let s = &d.specs;
    let st = s.standard();
    let mode = s.mode();
    let c = &d.chain;
    let mut v = Vec::new();

    // ---- 0 Requisiti ----
    v.push(
        Check::new(
            0,
            "Frequenza nella banda dello standard",
            crate::freq(s.f),
            format!("{} – {}", crate::freq(st.f_lo), crate::freq(st.f_hi)),
            st.regulation,
            if st.contains(s.f) {
                Status::Ok
            } else {
                Status::Fail
            },
        )
        .note("Fuori banda la radio non è a norma: scegli una frequenza dentro i limiti."),
    );
    if !analog {
        v.push(
            Check::new(
                0,
                "Bit rate del modo rispetto a quello che serve",
                rate(mode.rate),
                format!("≥ {}", rate(s.rate_needed)),
                "requisito dell'applicazione",
                if mode.rate >= s.rate_needed {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note("Scegli un modo più veloce: costa sensibilità, quindi portata."),
        );
    }

    // ---- 1 Canale ----
    if let Some(w) = d.model.validity(s.f, s.distance) {
        v.push(
            Check::new(
                1,
                "Campo di validità del modello",
                format!("{} a {}", crate::freq(s.f), distance(s.distance)),
                w,
                d.model.label(),
                Status::Warn,
            )
            .note("Il risultato è un'estrapolazione: prendilo come ordine di grandezza."),
        );
    }
    let terrain = s.profile.is_some() || (s.alt_a - s.alt_b).abs() > 1.0;
    if s.env == Environment::LineOfSight && s.distance >= 50.0 && terrain {
        let p = &d.path;
        let (status, note) = if p.ratio >= 0.6 {
            (
                Status::Ok,
                "Il terreno resta fuori dal 60 % della prima zona di Fresnel: spazio libero."
                    .to_string(),
            )
        } else if p.ratio >= 0.0 {
            (
                Status::Warn,
                "Il terreno entra nella zona di Fresnel ma non taglia la vista: alza le \
                 antenne o conta qualche dB in più."
                    .to_string(),
            )
        } else {
            (
                Status::Fail,
                format!(
                    "Il terreno taglia la vista: la diffrazione toglie circa {} dB{}. Alza \
                     le antenne o sposta un nodo.",
                    num(p.diffraction_db, 0),
                    if s.profile.is_some() {
                        ", già contati nel percorso"
                    } else {
                        ""
                    }
                ),
            )
        };
        v.push(
            Check::new(
                1,
                if s.profile.is_some() {
                    "Zona di Fresnel lungo il profilo"
                } else {
                    "Zona di Fresnel (suolo in linea retta tra le quote)"
                },
                format!(
                    "{} m liberi a {} da A",
                    num(p.worst_clearance, 1),
                    distance(p.worst_x)
                ),
                format!(
                    "≥ {} m (60 % di r₁ = {} m, curvatura k = 4/3)",
                    num(0.6 * p.worst_r1, 1),
                    num(p.worst_r1, 1)
                ),
                "ITU-R P.530 e P.526",
                status,
            )
            .note(note),
        );
        let tilt = p.tilt_a.abs().max(p.tilt_b.abs());
        let bw = part(c.tx_ant)
            .beamwidth_deg
            .min(part(c.rx_ant).beamwidth_deg)
            .max(1.0);
        v.push(
            Check::new(
                1,
                "Inclinazione delle antenne",
                format!("A {}°, B {}°", signed(p.tilt_a, 1), signed(p.tilt_b, 1)),
                format!(
                    "distanza vera {} (in pianta {})",
                    distance(p.slant),
                    distance(p.horizontal)
                ),
                "geometria del percorso",
                if tilt * 2.0 <= bw || !part(c.tx_ant).directional {
                    Status::Ok
                } else {
                    Status::Warn
                },
            )
            .note(if tilt * 2.0 > bw && part(c.tx_ant).directional {
                format!(
                    "L'inclinazione supera metà dell'apertura ({}°): inclina le antenne sulla \
                     staffa, altrimenti si perde il centro del fascio.",
                    num(bw, 0)
                )
            } else {
                "Negativo vuol dire verso il basso. L'apertura del fascio copre il dislivello."
                    .to_string()
            }),
        );
        if let Some((az_a, az_b)) = d.path.azimuth {
            v.push(
                Check::new(
                    1,
                    "Orientamento delle antenne",
                    format!(
                        "A verso {}° ({}), B verso {}° ({})",
                        num(az_a, 1),
                        terrain::compass(az_a),
                        num(az_b, 1),
                        terrain::compass(az_b)
                    ),
                    "rispetto al nord geografico",
                    "rotta sul grande cerchio",
                    Status::Ok,
                )
                .note(
                    "Con la bussola correggi la declinazione magnetica del posto (in Italia \
                     qualche grado verso est): il nord magnetico non è quello geografico.",
                ),
            );
        }
    } else if s.env == Environment::LineOfSight && s.distance >= 50.0 {
        let r1 = propagation::fresnel_radius(s.f, s.distance / 2.0, s.distance / 2.0);
        let need = 0.6 * r1 + propagation::earth_bulge(s.distance);
        let have = s.ht.min(s.hr);
        v.push(
            Check::new(
                1,
                "Zona di Fresnel libera al 60 % a metà percorso",
                format!("antenne a {} m", num(have, 1)),
                format!(
                    "≥ {} m (r₁ = {} m, curvatura {} m)",
                    num(need, 1),
                    num(r1, 1),
                    num(propagation::earth_bulge(s.distance), 1)
                ),
                "ITU-R P.530",
                if have >= need {
                    Status::Ok
                } else {
                    Status::Warn
                },
            )
            .note(
                "Con il terreno dentro l'ellissoide di Fresnel il raggio riflesso toglie \
                 potenza: alza le antenne o conta qualche dB in più di perdita.",
            ),
        );
    }
    v.push(Check::new(
        1,
        "Margine di evanescenza",
        format!("{} dB", num(d.fade_margin, 1)),
        format!(
            "{} % del tempo, ombra σ = {} dB, echi {}",
            num(s.availability * 100.0, 1),
            num(s.env.shadow_db(), 0),
            s.env.fading().label()
        ),
        "modello lognormale composto",
        Status::Ok,
    ));

    // ---- 2 Modulazione ----
    let faded_snr = d.snr - d.fade_margin - d.impl_loss;
    if analog {
        v.push(
            Check::new(
                2,
                "SNR in uscita al limite dell'evanescenza",
                format!("γ = {} dB", num(d.ebn0 - d.fade_margin - d.impl_loss, 1)),
                format!(
                    "≥ {} dB per {} dB d'uscita",
                    num(d.ebn0_req, 1),
                    num(s.snr_out_db, 0)
                ),
                "SNR del demodulatore",
                if d.link_margin >= 0.0 {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note("Sotto la soglia la FM crolla: servono più segnale o meno rumore."),
        );
        if let Modulation::Analog(a, w) = mode.modulation {
            if let Some(th) = a.threshold_gamma_db() {
                let g = d.ebn0 - d.fade_margin - d.impl_loss;
                v.push(
                    Check::new(
                        2,
                        "Sopra la soglia della FM",
                        format!("γ = {} dB", num(g, 1)),
                        format!(
                            "≥ {} dB (CNR 10 dB in {})",
                            num(th, 1),
                            crate::freq(a.bandwidth(w))
                        ),
                        "soglia del discriminatore",
                        if g >= th { Status::Ok } else { Status::Warn },
                    )
                    .note("Vicino alla soglia si sentono i 'clic' e il fruscio cresce di colpo."),
                );
            }
        }
    } else {
        v.push(
            Check::new(
                2,
                "Eb/N0 al limite dell'evanescenza",
                format!("{} dB", num(d.ebn0 - d.fade_margin - d.impl_loss, 1)),
                format!("≥ {} dB per BER {}", num(d.ebn0_req, 1), sci(s.ber)),
                "curva BER della modulazione",
                if d.link_margin >= 0.0 {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note("Il ricevitore sbaglia troppi bit: guarda il bilancio per recuperare dB."),
        );
        v.push(
            Check::new(
                2,
                "Bit rate sotto la capacità di Shannon",
                rate(mode.rate),
                format!("C = {}", rate(d.capacity)),
                "teorema di Shannon-Hartley",
                if mode.rate <= d.capacity {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note(
                "Nessun codice può trasmettere senza errori sopra C = B·log₂(1 + SNR) con \
                 l'SNR del caso peggiore.",
            ),
        );
        let _ = faded_snr;
        if let Modulation::Digital(m) = mode.modulation {
            if m.needs_linear_pa() && c.tx_fem.is_some() {
                v.push(
                    Check::new(
                        2,
                        "PA lineare per una modulazione d'ampiezza",
                        format!("{} dB sotto la saturazione", num(m.pa_backoff_db(), 1)),
                        "back-off consigliato",
                        "buona pratica (EVM)",
                        Status::Ok,
                    )
                    .note("La potenza del PA è già stata ridotta del back-off."),
                );
            }
        }
    }
    if let (Some(t), Some(dc)) = (d.time_on_air, st.duty_cycle) {
        let per_hour = 3600.0 * dc / t;
        v.push(
            Check::new(
                2,
                format!(
                    "Messaggi all'ora con il ciclo di lavoro ({} byte)",
                    s.payload
                ),
                format!("{} ms in aria", num(t * 1000.0, 0)),
                format!("≤ {} messaggi/h", num(per_hour.floor(), 0)),
                st.regulation,
                if per_hour >= 4.0 {
                    Status::Ok
                } else {
                    Status::Warn
                },
            )
            .note("Con un SF più basso il pacchetto dura meno, ma la portata scende."),
        );
    }

    // ---- 3 Componenti ----
    for (radio, amp) in [(c.tx_radio, c.tx_fem), (c.rx_radio, c.rx_lna)] {
        let (r, Some(a)) = (part(radio), amp.map(part)) else {
            continue;
        };
        if r.unit {
            v.push(
                Check::new(
                    3,
                    format!("{} con {} esterno", r.pn, a.pn),
                    "amplificatore a una via",
                    "solo cavo (ed eventuale filtro)",
                    "architettura dell'apparato",
                    Status::Fail,
                )
                .note(
                    "È un apparato finito: trasmette e riceve a turno dallo stesso \
                     connettore, quindi un LNA o un PA esterno bloccherebbe l'altro verso \
                     (servirebbe un amplificatore bidirezionale con commutazione). Ha già \
                     il suo front-end: il margine si recupera con un'antenna più \
                     direttiva, un cavo più corto, un canale più stretto o una MCS più \
                     bassa.",
                ),
            );
        }
    }
    for slot in Slot::ALL {
        let Some(i) = slot.get(c) else { continue };
        let p = part(i);
        if !p.covers(s.f) {
            v.push(
                Check::new(
                    3,
                    format!("{}: banda", p.pn),
                    crate::freq(s.f),
                    format!("{} – {}", crate::freq(p.f_lo), crate::freq(p.f_hi)),
                    p.source,
                    Status::Fail,
                )
                .note("Il componente non lavora a questa frequenza."),
            );
        }
        if !p.supply_ok(s.vdd) {
            v.push(
                Check::new(
                    3,
                    format!("{}: alimentazione", p.pn),
                    format!("{} V", num(s.vdd, 1)),
                    format!("{} – {} V", num(p.vdd.0, 1), num(p.vdd.1, 1)),
                    p.source,
                    Status::Fail,
                )
                .note("Serve un regolatore (LDO o DC/DC) per questo componente."),
            );
        }
        if p.balanced && p.kind == Kind::Radio {
            v.push(
                Check::new(
                    3,
                    format!("{}: uscita differenziale", p.pn),
                    "bilanciata",
                    "antenna sbilanciata a 50 Ω",
                    p.source,
                    Status::Warn,
                )
                .note(
                    "Tra la radio e il resto della catena va il balun (o la rete discreta \
                     del progetto di riferimento del costruttore).",
                ),
            );
        }
    }
    let rx = part(c.rx_radio);
    if rx.sensitivity(mode.id).is_none() && st.id != "custom" && !rx.sens.is_empty() {
        v.push(
            Check::new(
                3,
                format!("{}: sensibilità di {}", rx.pn, mode.name),
                format!("stimata {}", dbm(d.sens_radio)),
                "dal datasheet",
                rx.source,
                Status::Warn,
            )
            .note(
                "Il datasheet non elenca questo modo: la sensibilità viene dalla teoria con \
                 la stessa perdita d'implementazione degli altri modi. Controlla prima di \
                 contarci.",
            ),
        );
    }
    if !part(c.tx_radio).supports(st.id, mode.id) {
        v.push(Check::new(
            3,
            format!("{}: trasmette {}", part(c.tx_radio).pn, st.name),
            "no",
            "sì",
            part(c.tx_radio).source,
            Status::Fail,
        ));
    }
    let (lna, radio_in) = overload(s, c, d.strongest);
    if let (Some((p_in, ip1)), Some(l)) = (lna, c.rx_lna.map(part)) {
        v.push(
            Check::new(
                3,
                format!(
                    "{}: segnale più forte (a {})",
                    l.pn,
                    distance(s.min_distance)
                ),
                dbm(p_in),
                format!("< {} dBm (P1dB in ingresso)", signed(ip1, 1)),
                l.source,
                if p_in < ip1 - 3.0 {
                    Status::Ok
                } else if p_in < ip1 {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note("L'LNA va in compressione: segnale deformato e guadagno che crolla."),
        );
    }
    v.push(
        Check::new(
            3,
            format!("{}: livello massimo in ingresso", rx.pn),
            dbm(radio_in.0),
            format!("≤ {} dBm", signed(radio_in.1, 0)),
            rx.source,
            if radio_in.0 <= radio_in.1 {
                Status::Ok
            } else {
                Status::Warn
            },
        )
        .note(
            "Con i nodi vicini il ricevitore si satura: meno guadagno davanti, controllo \
             automatico del guadagno o potenza ridotta in trasmissione.",
        ),
    );
    if c.rx_lna.is_some() && c.rx_filter.is_none() {
        v.push(
            Check::new(
                3,
                "Filtro davanti all'LNA",
                "assente",
                "consigliato",
                "buona pratica di coesistenza",
                Status::Warn,
            )
            .note(
                "Senza filtro l'LNA amplifica anche i trasmettitori fuori banda (LTE, Wi-Fi, \
                 telefoni) e si satura. Il filtro aggiunge la sua perdita alla cifra di \
                 rumore: è il prezzo dell'immunità.",
            ),
        );
    }
    let want_dir = s.antennas == AntennaPref::Directional;
    for (i, who) in [(c.tx_ant, "A"), (c.rx_ant, "B")] {
        let a = part(i);
        if s.antennas == AntennaPref::Omni && a.directional {
            v.push(
                Check::new(
                    3,
                    format!("Antenna di {who} omnidirezionale"),
                    format!("direttiva, {}°", num(a.beamwidth_deg, 0)),
                    "omnidirezionale",
                    "requisito",
                    Status::Warn,
                )
                .note("Una direttiva va puntata e copre solo il suo spicchio."),
            );
        }
        if want_dir && !a.directional {
            v.push(
                Check::new(
                    3,
                    format!("Antenna di {who} direttiva"),
                    "omnidirezionale",
                    "direttiva",
                    "requisito",
                    Status::Warn,
                )
                .note("Un'omnidirezionale raccoglie anche i disturbi da ogni lato."),
            );
        }
    }
    if st.integral_antenna {
        v.push(
            Check::new(
                3,
                "Antenna integrata nell'apparato",
                part(c.tx_ant).pn,
                "non sostituibile",
                st.regulation,
                if part(c.tx_ant).pn.contains("integrata") {
                    Status::Ok
                } else {
                    Status::Warn
                },
            )
            .note("La norma vieta antenne esterne o staccabili."),
        );
    }

    // ---- 4 Bilancio ----
    v.push(
        Check::new(
            4,
            "Potenza irradiata (EIRP)",
            dbm(d.eirp),
            format!("≤ {}", dbm(st.eirp_max_dbm)),
            st.regulation,
            if d.eirp <= st.eirp_max_dbm + 1e-6 {
                Status::Ok
            } else {
                Status::Fail
            },
        )
        .note(match d.eirp_unlimited {
            Some(e) => format!(
                "Alla massima potenza l'EIRP sarebbe {}: la radio va impostata più bassa.",
                dbm(e)
            ),
            None => String::new(),
        }),
    );
    if let Some(e) = d.eirp_unlimited {
        v.push(
            Check::new(
                4,
                "Potenza ridotta per stare nel limite",
                format!("−{} dB", num(e - d.eirp, 1)),
                "impostazione del registro di potenza",
                st.regulation,
                Status::Ok,
            )
            .note(
                "Il guadagno d'antenna in trasmissione conta nell'EIRP: un'antenna più \
                 grande non fa arrivare più lontano se il limite è già raggiunto. In \
                 ricezione invece è guadagno pulito.",
            ),
        );
    }
    v.push(
        Check::new(
            4,
            "Margine del collegamento (oltre l'evanescenza)",
            format!("{} dB", signed(d.link_margin, 1)),
            "≥ 0 dB (meglio ≥ 3)",
            "bilancio di collegamento",
            if d.link_margin >= 3.0 {
                Status::Ok
            } else if d.link_margin >= 0.0 {
                Status::Warn
            } else {
                Status::Fail
            },
        )
        .note(
            match (d.link_margin < 3.0)
                .then(|| fastest_closing(s, c))
                .flatten()
            {
                Some(m) => format!(
                    "Con questi componenti chiude (≥ 3 dB) al massimo con {}, {}. Altrimenti \
                 recupera dB con antenne più direttive o cavi più corti.",
                    m.name,
                    rate(m.rate)
                ),
                None => "Recupera dB con antenne più direttive, un LNA a basso rumore vicino \
                     all'antenna (non sugli apparati finiti), un modo più lento o più \
                     potenza (entro il limite)."
                    .to_string(),
            },
        ),
    );
    v.push(Check::new(
        4,
        "Portata con questo margine",
        distance(d.max_range),
        format!("≥ {}", distance(s.distance)),
        d.model.label(),
        if d.max_range >= s.distance {
            Status::Ok
        } else {
            Status::Fail
        },
    ));

    // ---- 5 Sistema ----
    v.push(
        Check::new(
            5,
            "Impedenza lungo la catena",
            "50 Ω",
            format!(
                "ROS antenne {}:1 e {}:1",
                num(part(c.tx_ant).vswr, 1),
                num(part(c.rx_ant).vswr, 1)
            ),
            "adattamento",
            if part(c.tx_ant).vswr <= 2.0 && part(c.rx_ant).vswr <= 2.0 {
                Status::Ok
            } else {
                Status::Warn
            },
        )
        .note(
            "Con un ROS alto si perde potenza: rete d'adattamento sull'antenna (carta di Smith).",
        ),
    );
    if let Some(ip3) = d.cascade.iip3_dbm {
        v.push(Check::new(
            5,
            "Dinamica libera da spurie (SFDR)",
            format!("{} dB", num(cascade::sfdr_db(ip3, d.noise_floor), 0)),
            format!("IIP3 della catena {} dBm", signed(ip3, 1)),
            "2/3·(IIP3 − rumore)",
            Status::Ok,
        ));
    }
    match &d.reverse {
        Some(r) => v.push(
            Check::new(
                4,
                "Verso di ritorno (B → A)",
                format!("{} dB di margine", signed(r.link_margin, 1)),
                "≥ 0 dB",
                "stesse parti al contrario",
                if r.link_margin >= 3.0 {
                    Status::Ok
                } else if r.link_margin >= 0.0 {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note(
                "Le conferme (ACK) e le ritrasmissioni viaggiano da B ad A: se il ritorno \
                 non chiude, il collegamento cade anche se l'andata è buona.",
            ),
        ),
        None => v.push(
            Check::new(
                4,
                "Verso di ritorno (B → A)",
                "solo andata",
                "nessuna conferma",
                "parti a senso unico",
                Status::Ok,
            )
            .note(
                "Una delle due radio sa solo trasmettere o solo ricevere: nessuna conferma, \
                 i pacchetti persi non si ritrasmettono.",
            ),
        ),
    }
    if let Some(h) = d.energy.autonomy_h {
        v.push(
            Check::new(
                5,
                "Autonomia della batteria di A",
                format!("{} h", num(h, 0)),
                format!("≥ {} h", num(s.hours_needed, 0)),
                "capacità a freddo, curve tipiche al litio",
                if h >= s.hours_needed {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note(format!(
                "{} W medi; a {} °C la batteria dà il {} % della capacità.",
                num(d.energy.p_a, 1),
                num(s.temp_c, 0),
                num(d.energy.derate * 100.0, 0)
            )),
        );
    }
    v
}

/// Una BER scritta come 10⁻⁵ quando è una potenza di dieci, altrimenti 2·10⁻⁴.
pub fn sci(x: f64) -> String {
    let e = x.log10().floor();
    let m = x / 10f64.powf(e);
    let sup = |n: i32| -> String {
        let digits = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
        let mut s = String::new();
        if n < 0 {
            s.push('⁻');
        }
        for ch in n.abs().to_string().chars() {
            s.push(digits[ch.to_digit(10).unwrap_or(0) as usize]);
        }
        s
    };
    if (m - 1.0).abs() < 1e-6 {
        format!("10{}", sup(e as i32))
    } else {
        format!("{}·10{}", num(m, 0), sup(e as i32))
    }
}

/// Il costo di una parte nella ricerca automatica: più è complicata o ingombrante, più
/// costa. Si sceglie la catena più semplice che chiude il collegamento.
fn cost(slot: Slot, p: &Part, s: &Specs) -> f64 {
    let mut c = match p.kind {
        Kind::Radio => 0.0,
        Kind::Fem => 3.0,
        Kind::Lna => 2.0,
        Kind::Filter => 1.0,
        Kind::Antenna => {
            if p.gain_dbi <= 2.5 {
                0.0
            } else if p.gain_dbi <= 8.5 {
                1.0
            } else if p.gain_dbi <= 15.5 {
                2.0
            } else {
                3.0
            }
        }
    };
    if !p.supply_ok(s.vdd) {
        c += 20.0;
    }
    if p.kind == Kind::Antenna {
        match s.antennas {
            AntennaPref::Omni if p.directional => c += 10.0,
            AntennaPref::Directional if !p.directional => c += 2.5,
            _ => {}
        }
        if s.standard().integral_antenna && !p.pn.contains("integrata") {
            c += 10.0;
        }
    }
    let _ = slot;
    c
}

/// Il modo più veloce dello standard con cui questa catena chiude con almeno 3 dB (anche
/// al ritorno), se ce n'è uno.
pub fn fastest_closing(s: &Specs, c: &Chain) -> Option<Mode> {
    let st = s.standard();
    if st.id == "custom" {
        return None;
    }
    (0..st.modes.len())
        .filter_map(|i| {
            let mut t = s.clone();
            t.mode = i;
            let m = t.mode();
            if m.modulation.is_analog()
                || !part(c.rx_radio).supports(st.id, m.id)
                || !part(c.tx_radio).supports(st.id, m.id)
            {
                return None;
            }
            let k = core(&t, c);
            let mut margin = k.p_rx - k.sensitivity - t.fade_margin();
            if let Some(rc) = reversed(c) {
                let r = core(&t, &rc);
                margin = margin.min(r.p_rx - r.sensitivity - t.fade_margin() + 3.0);
            }
            (margin >= 3.0).then_some(m)
        })
        .max_by(|a, b| a.rate.total_cmp(&b.rate))
}

/// Sceglie le parti: tra le catene possibili, la più semplice con almeno 3 dB di
/// margine; se nessuna ci arriva, quella con il margine più alto. I posti fissati da
/// `fixed` restano come sono.
pub fn propose(s: &Specs, fixed: &dyn Fn(Slot) -> Pick) -> Option<Chain> {
    let opts = |slot: Slot| -> Vec<Option<usize>> {
        match fixed(slot) {
            Pick::Part(i) => vec![Some(i)],
            Pick::None => vec![None],
            Pick::Auto => {
                let all = slot.candidates(s);
                // Le parti che non vanno con l'alimentazione restano solo se non c'è altro.
                let powered: Vec<usize> = all
                    .iter()
                    .copied()
                    .filter(|&i| part(i).supply_ok(s.vdd))
                    .collect();
                let list = if powered.is_empty() && !slot.optional() {
                    all
                } else {
                    powered
                };
                let mut v: Vec<Option<usize>> = list.into_iter().map(Some).collect();
                if slot.optional() {
                    v.insert(0, None);
                }
                // In trasmissione il filtro serve per le armoniche del PA: la ricerca
                // non lo aggiunge da sola.
                if slot == Slot::TxFilter {
                    v.truncate(1);
                }
                v
            }
        }
    };
    let tx_radios = opts(Slot::TxRadio);
    let rx_radios = opts(Slot::RxRadio);
    let fems = opts(Slot::TxFem);
    let tx_filters = opts(Slot::TxFilter);
    let tx_ants = opts(Slot::TxAnt);
    let rx_ants = opts(Slot::RxAnt);
    let rx_filters = opts(Slot::RxFilter);
    let lnas = opts(Slot::RxLna);
    if tx_radios.is_empty() || rx_radios.is_empty() || tx_ants.is_empty() || rx_ants.is_empty() {
        return None;
    }

    let mut best: Option<(bool, f64, f64, Chain)> = None; // (chiude, costo, margine)
    for (ti, tr) in tx_radios.iter().flatten().enumerate() {
        for (ri, rr) in rx_radios.iter().flatten().enumerate() {
            // Se la stessa radio fa entrambi i versi, i nodi sono uguali.
            let same = part(*tr).can_rx() && rx_radios.contains(&Some(*tr));
            if same && rr != tr && fixed(Slot::RxRadio) == Pick::Auto {
                continue;
            }
            let radio_cost = (ti + ri) as f64 * 0.6
                + cost(Slot::TxRadio, part(*tr), s)
                + cost(Slot::RxRadio, part(*rr), s);
            for fem in &fems {
                for tf in &tx_filters {
                    for ta in tx_ants.iter().flatten() {
                        for ra in rx_ants.iter().flatten() {
                            for lna in &lnas {
                                for rf in &rx_filters {
                                    let c = Chain {
                                        tx_radio: *tr,
                                        tx_fem: *fem,
                                        tx_filter: *tf,
                                        tx_ant: *ta,
                                        rx_ant: *ra,
                                        rx_filter: *rf,
                                        rx_lna: *lna,
                                        rx_radio: *rr,
                                    };
                                    if !consistent(&c) {
                                        continue;
                                    }
                                    // Su un apparato finito la ricerca non aggiunge
                                    // amplificatori esterni (vedi `Part::unit`).
                                    if (part(*tr).unit
                                        && fem.is_some()
                                        && fixed(Slot::TxFem) == Pick::Auto)
                                        || (part(*rr).unit
                                            && lna.is_some()
                                            && fixed(Slot::RxLna) == Pick::Auto)
                                    {
                                        continue;
                                    }
                                    let k = core(s, &c);
                                    let fwd = k.p_rx - k.sensitivity - s.fade_margin();
                                    // Il ritorno (ACK) deve chiudere anche lui: conta il
                                    // peggiore dei due versi.
                                    let margin = match reversed(&c) {
                                        Some(rc) => {
                                            let r = core(s, &rc);
                                            fwd.min(r.p_rx - r.sensitivity - s.fade_margin() + 3.0)
                                        }
                                        None => fwd,
                                    };
                                    let (lna_in, radio_in) = overload(s, &c, k.strongest);
                                    let overloaded = lna_in.is_some_and(|(p, ip1)| p >= ip1);
                                    let mut total = radio_cost
                                        + fem.map(|i| cost(Slot::TxFem, part(i), s)).unwrap_or(0.0)
                                        + tf.map(|i| cost(Slot::TxFilter, part(i), s))
                                            .unwrap_or(0.0)
                                        + cost(Slot::TxAnt, part(*ta), s)
                                        + cost(Slot::RxAnt, part(*ra), s)
                                        + lna.map(|i| cost(Slot::RxLna, part(i), s)).unwrap_or(0.0)
                                        + rf.map(|i| cost(Slot::RxFilter, part(i), s))
                                            .unwrap_or(0.0);
                                    if lna.is_some() && rf.is_none() {
                                        total += 1.5;
                                    }
                                    if overloaded {
                                        total += 8.0;
                                    }
                                    if radio_in.0 > radio_in.1 {
                                        total += 1.0;
                                    }
                                    let closes = margin >= 3.0;
                                    let better = match &best {
                                        None => true,
                                        Some((bc, bcost, bm, _)) => {
                                            if closes != *bc {
                                                closes
                                            } else if closes {
                                                total < *bcost - 1e-9
                                                    || ((total - *bcost).abs() < 1e-9
                                                        && margin > *bm)
                                            } else {
                                                margin > *bm + 1e-9
                                                    || ((margin - *bm).abs() < 1e-9
                                                        && total < *bcost)
                                            }
                                        }
                                    };
                                    if better {
                                        best = Some((closes, total, margin, c));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    best.map(|b| b.3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(_: Slot) -> Pick {
        Pick::Auto
    }

    #[test]
    fn modo_personalizzato_combinabile() {
        let mut sp = scenarios()[7].specs.clone();
        sp.mode = 3; // 16-QAM
        sp.sym_rate = 2e6;
        sp.code_rate = 0.75;
        let m = sp.mode();
        assert!((m.rate - 6e6).abs() < 1.0);
        assert!((m.bandwidth - 2e6).abs() < 1.0);
        assert_eq!(m.coding_gain_db, 2.5);
    }

    #[test]
    fn wifi_tutte_le_larghezze() {
        let st = standards::by_id("wifi5").unwrap();
        for w in [10, 20, 40, 80] {
            for mcs in 0..10 {
                assert!(st.mode(&standards::wifi_id("wifi5", w, mcs)).is_some());
            }
        }
        let r = &PARTS[parts::find("Rocket 5AC Prism").unwrap()];
        assert_eq!(r.sensitivity("ac20mcs5"), Some(-83.0));
        assert!((r.sensitivity("ac80mcs4").unwrap() + 80.0).abs() < 0.1);
    }

    #[test]
    fn la_litebeam_va_con_la_sua_antenna() {
        let mut sp = scenarios()[8].specs.clone();
        sp.antennas = AntennaPref::Directional;
        let lb = parts::find("LiteBeam 5AC Gen2").unwrap();
        let fixed = move |s: Slot| match s {
            Slot::TxRadio | Slot::RxRadio => Pick::Part(lb),
            _ => Pick::Auto,
        };
        let c = propose(&sp, &fixed).unwrap();
        assert!(consistent(&c));
        assert_eq!(PARTS[c.tx_ant].pair, "LiteBeam 5AC Gen2");
        let d = evaluate(&sp, &c);
        // Senza cavo: EIRP = 25 dBm + 23 dBi, ridotta a 30 dBm.
        assert!((d.eirp - 30.0).abs() < 1e-6);
        assert!(d.link_margin > 10.0, "{}", d.link_margin);
    }

    #[test]
    fn il_ritorno_con_antenne_diverse_perde() {
        let sp = scenarios()[3].specs.clone();
        let sector = parts::find("AM-5G17-90").unwrap();
        let fixed = move |s: Slot| match s {
            Slot::TxAnt => Pick::Part(sector),
            _ => Pick::Auto,
        };
        let c = propose(&sp, &fixed).unwrap();
        let d = evaluate(&sp, &c);
        let r = d.reverse.unwrap();
        // Il ritorno ha la stessa perdita, ma l'EIRP di B è limitata: perde il guadagno
        // in più della parabola.
        assert!(r.link_margin < d.link_margin);
    }

    #[test]
    fn energia_e_freddo() {
        assert_eq!(cold_derate(25.0), 1.0);
        assert!((cold_derate(-10.0) - 0.75).abs() < 1e-9);
        let sp = scenarios()[8].specs.clone();
        let c = propose(&sp, &auto).unwrap();
        let d = evaluate(&sp, &c);
        let h = d.energy.autonomy_h.unwrap();
        assert!(h > sp.hours_needed && h < 200.0, "{h}");
    }

    #[test]
    fn ogni_esempio_trova_una_catena_che_chiude() {
        for sc in scenarios() {
            let c = propose(&sc.specs, &auto).unwrap_or_else(|| panic!("{}", sc.name));
            let d = evaluate(&sc.specs, &c);
            assert!(
                d.link_margin >= 0.0,
                "{}: margine {:.1} dB",
                sc.name,
                d.link_margin
            );
            assert!(
                d.eirp <= sc.specs.standard().eirp_max_dbm + 1e-6,
                "{}: EIRP {:.1}",
                sc.name,
                d.eirp
            );
            assert!(
                !d.checks.iter().any(|c| c.status == Status::Fail),
                "{}: {:?}",
                sc.name,
                d.checks
                    .iter()
                    .filter(|c| c.status == Status::Fail)
                    .map(|c| &c.what)
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn senza_front_end_la_sensibilità_è_quella_del_datasheet() {
        let s = Specs::default();
        let i = parts::find("nRF52840").unwrap();
        let a = parts::find("2450AT18A100").unwrap();
        let c = Chain {
            tx_radio: i,
            tx_fem: None,
            tx_filter: None,
            tx_ant: a,
            rx_ant: a,
            rx_filter: None,
            rx_lna: None,
            rx_radio: i,
        };
        let mut s0 = s.clone();
        s0.cable_db = 0.0;
        // Alla BER di riferimento e senza disadattamento torna il datasheet: qui il ROS 2
        // dell'antenna chip aggiunge 0,51 dB.
        let d = evaluate(&s0, &c);
        let expected = -95.0 + cascade::mismatch_loss_db(2.0);
        assert!((d.sensitivity - expected).abs() < 0.05, "{}", d.sensitivity);
    }

    #[test]
    fn l_lna_migliora_la_sensibilità() {
        let mut s = scenarios()[2].specs.clone();
        s.cable_db = 1.0;
        let sx = parts::find("SX1262").unwrap();
        let ant = parts::find("ANT-868-CW-HW-SMA").unwrap();
        let mut c = Chain {
            tx_radio: sx,
            tx_fem: None,
            tx_filter: None,
            tx_ant: ant,
            rx_ant: ant,
            rx_filter: None,
            rx_lna: None,
            rx_radio: sx,
        };
        let a = evaluate(&s, &c).sensitivity;
        c.rx_lna = parts::find("PSA4-5043+");
        let b = evaluate(&s, &c).sensitivity;
        assert!(b < a - 4.0, "{a} → {b}");
    }

    #[test]
    fn il_limite_di_eirp_riduce_la_potenza() {
        let s = scenarios()[3].specs.clone();
        let c = propose(&s, &auto).unwrap();
        let d = evaluate(&s, &c);
        assert!(d.eirp_unlimited.is_some());
        assert!((d.eirp - 30.0).abs() < 1e-6);
    }

    #[test]
    fn sci_formato() {
        assert_eq!(sci(1e-5), "10⁻⁵");
        assert_eq!(sci(2e-4), "2·10⁻⁴");
    }
}

#[cfg(test)]
mod dump {
    use super::*;

    #[test]
    #[ignore]
    fn stampa() {
        for sc in scenarios() {
            let c = propose(&sc.specs, &|_| Pick::Auto).unwrap();
            let d = evaluate(&sc.specs, &c);
            println!("== {}", sc.name);
            for slot in Slot::ALL {
                if let Some(i) = slot.get(&c) {
                    println!("  {:?}: {}", slot, PARTS[i]);
                }
            }
            println!(
                "  eirp {:.1} PL {:.1} fade {:.1} prx {:.1} sens {:.1} (radio {:.1}, IL {:.1}, NF {:.2}) snr {:.1} req {:.1} margin {:.1} range {:.0} C {:.0}",
                d.eirp, d.path_loss, d.fade_margin, d.p_rx, d.sensitivity, d.sens_radio, d.impl_loss, d.cascade.nf_db, d.snr, d.snr_req, d.link_margin, d.max_range, d.capacity
            );
            if let Some(r) = &d.reverse {
                println!(
                    "  ritorno: eirp {:.1} prx {:.1} sens {:.1} margine {:.1}",
                    r.eirp, r.p_rx, r.sensitivity, r.link_margin
                );
            }
            println!(
                "  energia A {:.2} W B {:.2} W autonomia {:?}",
                d.energy.p_a, d.energy.p_b, d.energy.autonomy_h
            );
            println!(
                "  percorso: slant {:.0} tilt {:.1}/{:.1} ratio {:.2}",
                d.path.slant, d.path.tilt_a, d.path.tilt_b, d.path.ratio
            );
            for ch in &d.checks {
                if ch.status != Status::Ok {
                    println!(
                        "  [{:?}] {} {} / {}",
                        ch.status, ch.what, ch.value, ch.limit
                    );
                }
            }
        }
    }

    #[test]
    fn niente_lna_esterno_sul_rocket() {
        // Il caso di Michele: Rocket e RD-5G30 ai due capi, 3,3 km, 80 MHz MCS7.
        let mut sp = scenarios()[8].specs.clone();
        sp.distance = 3300.0;
        sp.mode = mode_index("wifi5", "ac80mcs7");
        let rocket = parts::find("Rocket 5AC Prism").unwrap();
        let dish = parts::find("RD-5G30").unwrap();
        let fixed = |slot: Slot| match slot {
            Slot::TxRadio | Slot::RxRadio => Pick::Part(rocket),
            Slot::TxAnt | Slot::RxAnt => Pick::Part(dish),
            _ => Pick::Auto,
        };
        let c = propose(&sp, &fixed).unwrap();
        assert_eq!(c.rx_lna, None);
        assert_eq!(c.tx_fem, None);
        let d = evaluate(&sp, &c);
        // Senza LNA non chiude con 3 dB: la procedura indica la MCS più veloce che chiude.
        if d.link_margin < 3.0 {
            let m = fastest_closing(&sp, &c).expect("un modo che chiude");
            assert!(m.rate < sp.mode().rate);
            eprintln!("margine {:.1} dB, chiude con {}", d.link_margin, m.name);
        }
        // Un LNA messo a mano su un apparato finito è segnalato.
        let mut c2 = c;
        c2.rx_lna = parts::find("QPL9547");
        let d2 = evaluate(&sp, &c2);
        assert!(d2
            .checks
            .iter()
            .any(|k| k.status == Status::Fail && k.what.contains("esterno")));
    }
}
