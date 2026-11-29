//! Impianto fotovoltaico connesso alla rete: generatore, inverter, protezioni e
//! connessione.
//!
//! Il percorso è quello della guida CEI 82-25 e della CEI EN 62548 (IEC 62548):
//!
//! 1. le **temperature del sito** fissano la tensione massima a vuoto (inverno, alba
//!    fredda) e la minima di lavoro (estate, cella a 60–70 °C);
//! 2. il **numero di moduli in serie** deve stare dentro la finestra MPPT e sotto la
//!    tensione massima dell'inverter e del modulo;
//! 3. le **stringhe in parallelo** non devono superare la corrente di corto ammessa
//!    dall'ingresso; da tre in su servono i fusibili di stringa;
//! 4. i **cavi solari** (H1Z2Z2-K, EN 50618) portano 1,25 Isc e perdono poco;
//! 5. sul lato c.a. linea, interruttore e differenziale, e le regole della **CEI 0-21**:
//!    monofase fino a 6 kW, protezione di interfaccia integrata fino a 11,08 kW,
//!    rincalzo oltre 20 kW, bassa tensione di norma fino a 100 kW.

use electron_power::cable::{Insulation, Line, Method, SECTIONS};
use electron_power::protection::{Curve, Device};

use crate::{design_line, num, power, qty, Check, Requirement, Status};

/// Un modulo fotovoltaico: i dati di targa in condizioni standard (STC: 1000 W/m²,
/// cella a 25 °C, AM 1,5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Module {
    pub name: &'static str,
    /// Potenza di picco, in W.
    pub pmax: f64,
    pub voc: f64,
    pub isc: f64,
    pub vmp: f64,
    pub imp: f64,
    /// Coefficienti di temperatura in %/°C: tensione a vuoto (negativo), corrente di
    /// corto (positivo), potenza (negativo).
    pub beta_voc: f64,
    pub alpha_isc: f64,
    pub gamma_p: f64,
    /// Temperatura nominale di lavoro della cella (800 W/m², aria a 20 °C, vento 1 m/s).
    pub noct: f64,
    /// Superficie del modulo, in m².
    pub area: f64,
    /// Tensione massima di sistema, in V.
    pub v_sys: f64,
    /// Massima corrente inversa (fusibile serie massimo dichiarato), in A.
    pub max_fuse: f64,
}

/// Moduli tipo, con i valori medi dei cataloghi attuali (non di una marca precisa).
pub const MODULES: [Module; 4] = [
    Module {
        name: "Monocristallino 410 W, 108 mezze celle",
        pmax: 410.0,
        voc: 37.4,
        isc: 13.9,
        vmp: 31.3,
        imp: 13.1,
        beta_voc: -0.28,
        alpha_isc: 0.048,
        gamma_p: -0.35,
        noct: 45.0,
        area: 1.94,
        v_sys: 1500.0,
        max_fuse: 25.0,
    },
    Module {
        name: "TOPCon 440 W, 108 mezze celle",
        pmax: 440.0,
        voc: 39.3,
        isc: 14.1,
        vmp: 32.9,
        imp: 13.4,
        beta_voc: -0.25,
        alpha_isc: 0.046,
        gamma_p: -0.30,
        noct: 43.0,
        area: 1.95,
        v_sys: 1500.0,
        max_fuse: 25.0,
    },
    Module {
        name: "Monocristallino 550 W, 144 mezze celle",
        pmax: 550.0,
        voc: 49.6,
        isc: 14.0,
        vmp: 41.8,
        imp: 13.2,
        beta_voc: -0.27,
        alpha_isc: 0.048,
        gamma_p: -0.34,
        noct: 45.0,
        area: 2.58,
        v_sys: 1500.0,
        max_fuse: 25.0,
    },
    Module {
        name: "Policristallino 280 W, 60 celle (impianti datati)",
        pmax: 280.0,
        voc: 38.6,
        isc: 9.4,
        vmp: 31.4,
        imp: 8.9,
        beta_voc: -0.31,
        alpha_isc: 0.05,
        gamma_p: -0.40,
        noct: 45.0,
        area: 1.63,
        v_sys: 1000.0,
        max_fuse: 15.0,
    },
];

impl Module {
    /// Tensione a vuoto alla temperatura di cella `t`.
    pub fn voc_at(&self, t: f64) -> f64 {
        self.voc * (1.0 + self.beta_voc / 100.0 * (t - 25.0))
    }

    /// Coefficiente della tensione nel punto di massima potenza: P = V·I, quindi
    /// β(Vmp) ≈ γ(P) − α(I).
    pub fn beta_vmp(&self) -> f64 {
        self.gamma_p - self.alpha_isc
    }

    pub fn vmp_at(&self, t: f64) -> f64 {
        self.vmp * (1.0 + self.beta_vmp() / 100.0 * (t - 25.0))
    }

    pub fn isc_at(&self, t: f64) -> f64 {
        self.isc * (1.0 + self.alpha_isc / 100.0 * (t - 25.0))
    }

    pub fn imp_at(&self, t: f64) -> f64 {
        self.imp * (1.0 + self.alpha_isc / 100.0 * (t - 25.0))
    }

    /// La caratteristica corrente-tensione con il modello esplicito a due costanti:
    /// I = Isc·(1 − C1·(e^(V/(C2·Voc)) − 1)), che passa per corto, massima potenza e
    /// vuoto. `t` è la temperatura di cella; restituisce `n` punti (V, I).
    pub fn iv(&self, t: f64, n: usize) -> Vec<(f64, f64)> {
        let (voc, isc, vmp, imp) = (
            self.voc_at(t),
            self.isc_at(t),
            self.vmp_at(t),
            self.imp_at(t),
        );
        let c2 = (vmp / voc - 1.0) / (1.0 - imp / isc).ln();
        let c1 = (1.0 - imp / isc) * (-vmp / (c2 * voc)).exp();
        (0..n)
            .map(|k| {
                let v = voc * k as f64 / (n - 1).max(1) as f64;
                let i = isc * (1.0 - c1 * ((v / (c2 * voc)).exp() - 1.0));
                (v, i.max(0.0))
            })
            .collect()
    }
}

/// Un inverter di rete.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inverter {
    pub name: &'static str,
    /// Potenza nominale in uscita, in W.
    pub p_ac: f64,
    /// Potenza massima del generatore collegabile, in W.
    pub p_dc_max: f64,
    /// Tensione massima in ingresso, in V.
    pub v_dc_max: f64,
    /// Finestra dell'inseguitore del punto di massima potenza (MPPT), in V.
    pub mppt_min: f64,
    pub mppt_max: f64,
    /// Corrente massima di lavoro e di corto ammessa per ogni MPPT, in A.
    pub i_max: f64,
    pub isc_max: f64,
    pub mppts: u32,
    /// Stringhe collegabili a ogni MPPT (coppie di connettori).
    pub inputs_per_mppt: u32,
    pub three_phase: bool,
    /// Rendimento europeo, in %.
    pub efficiency: f64,
}

/// Inverter tipo, con i valori medi dei cataloghi (non di una marca precisa).
pub const INVERTERS: [Inverter; 6] = [
    Inverter {
        name: "Monofase 3 kW, 1 MPPT",
        p_ac: 3000.0,
        p_dc_max: 4500.0,
        v_dc_max: 600.0,
        mppt_min: 90.0,
        mppt_max: 520.0,
        i_max: 16.0,
        isc_max: 22.0,
        mppts: 1,
        inputs_per_mppt: 1,
        three_phase: false,
        efficiency: 97.0,
    },
    Inverter {
        name: "Monofase 6 kW, 2 MPPT",
        p_ac: 6000.0,
        p_dc_max: 9000.0,
        v_dc_max: 600.0,
        mppt_min: 90.0,
        mppt_max: 560.0,
        i_max: 16.0,
        isc_max: 22.0,
        mppts: 2,
        inputs_per_mppt: 1,
        three_phase: false,
        efficiency: 97.3,
    },
    Inverter {
        name: "Trifase 10 kW, 2 MPPT",
        p_ac: 10000.0,
        p_dc_max: 15000.0,
        v_dc_max: 1100.0,
        mppt_min: 160.0,
        mppt_max: 950.0,
        i_max: 16.0,
        isc_max: 22.0,
        mppts: 2,
        inputs_per_mppt: 1,
        three_phase: true,
        efficiency: 97.8,
    },
    Inverter {
        name: "Trifase 20 kW, 2 MPPT",
        p_ac: 20000.0,
        p_dc_max: 30000.0,
        v_dc_max: 1100.0,
        mppt_min: 200.0,
        mppt_max: 1000.0,
        i_max: 32.0,
        isc_max: 40.0,
        mppts: 2,
        inputs_per_mppt: 2,
        three_phase: true,
        efficiency: 98.0,
    },
    Inverter {
        name: "Trifase 50 kW, 4 MPPT",
        p_ac: 50000.0,
        p_dc_max: 75000.0,
        v_dc_max: 1100.0,
        mppt_min: 200.0,
        mppt_max: 1000.0,
        i_max: 32.0,
        isc_max: 40.0,
        mppts: 4,
        inputs_per_mppt: 2,
        three_phase: true,
        efficiency: 98.3,
    },
    Inverter {
        name: "Trifase 100 kW, 10 MPPT",
        p_ac: 100000.0,
        p_dc_max: 150000.0,
        v_dc_max: 1100.0,
        mppt_min: 200.0,
        mppt_max: 1000.0,
        i_max: 32.0,
        isc_max: 40.0,
        mppts: 10,
        inputs_per_mppt: 2,
        three_phase: true,
        efficiency: 98.4,
    },
];

/// Il sito: temperature di progetto e producibilità.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Site {
    pub name: &'static str,
    /// Temperatura minima dell'aria (per la tensione a vuoto massima), in °C.
    pub t_min: f64,
    /// Temperatura massima dell'aria d'estate, in °C.
    pub t_max: f64,
    /// Producibilità annua con moduli a sud inclinati di 30°, perdite di sistema
    /// comprese (circa 14 %), in kWh per kWp.
    pub yield_kwh_kwp: f64,
}

/// Valori indicativi per i capoluoghi (dello stesso ordine di PVGIS e UNI 10349).
pub const SITES: [Site; 12] = [
    Site {
        name: "Bolzano",
        t_min: -12.0,
        t_max: 35.0,
        yield_kwh_kwp: 1350.0,
    },
    Site {
        name: "Milano",
        t_min: -8.0,
        t_max: 35.0,
        yield_kwh_kwp: 1250.0,
    },
    Site {
        name: "Torino",
        t_min: -8.0,
        t_max: 34.0,
        yield_kwh_kwp: 1300.0,
    },
    Site {
        name: "Venezia",
        t_min: -6.0,
        t_max: 34.0,
        yield_kwh_kwp: 1280.0,
    },
    Site {
        name: "Bologna",
        t_min: -8.0,
        t_max: 37.0,
        yield_kwh_kwp: 1300.0,
    },
    Site {
        name: "Firenze",
        t_min: -5.0,
        t_max: 37.0,
        yield_kwh_kwp: 1350.0,
    },
    Site {
        name: "Ancona",
        t_min: -4.0,
        t_max: 34.0,
        yield_kwh_kwp: 1350.0,
    },
    Site {
        name: "Roma",
        t_min: -3.0,
        t_max: 36.0,
        yield_kwh_kwp: 1450.0,
    },
    Site {
        name: "Napoli",
        t_min: 0.0,
        t_max: 36.0,
        yield_kwh_kwp: 1480.0,
    },
    Site {
        name: "Bari",
        t_min: 0.0,
        t_max: 37.0,
        yield_kwh_kwp: 1500.0,
    },
    Site {
        name: "Palermo",
        t_min: 3.0,
        t_max: 38.0,
        yield_kwh_kwp: 1580.0,
    },
    Site {
        name: "Cagliari",
        t_min: 2.0,
        t_max: 38.0,
        yield_kwh_kwp: 1570.0,
    },
];

/// Orientamento e inclinazione dei moduli.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    South30,
    South10,
    SouthEast30,
    EastWest10,
    East30,
    Flat,
    Facade,
}

impl Orientation {
    pub const ALL: [Orientation; 7] = [
        Orientation::South30,
        Orientation::South10,
        Orientation::SouthEast30,
        Orientation::EastWest10,
        Orientation::East30,
        Orientation::Flat,
        Orientation::Facade,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Orientation::South30 => "Sud, inclinati di 30°",
            Orientation::South10 => "Sud, inclinati di 10°",
            Orientation::SouthEast30 => "Sud-est o sud-ovest, 30°",
            Orientation::EastWest10 => "Est-ovest, 10° (a vela)",
            Orientation::East30 => "Est oppure ovest, 30°",
            Orientation::Flat => "Orizzontali",
            Orientation::Facade => "Facciata a sud (90°)",
        }
    }

    /// La produzione rispetto all'orientamento migliore (sud, circa 30°).
    pub fn factor(&self) -> f64 {
        match self {
            Orientation::South30 => 1.0,
            Orientation::South10 => 0.95,
            Orientation::SouthEast30 => 0.95,
            Orientation::EastWest10 => 0.85,
            Orientation::East30 => 0.82,
            Orientation::Flat => 0.87,
            Orientation::Facade => 0.70,
        }
    }
}

/// Come sono posati i cavi solari.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcLaying {
    /// Cavo singolo in aria libera.
    FreeAir,
    /// Cavo singolo su una superficie (il tetto, la canala).
    Surface,
    /// Due cavi carichi a contatto su una superficie.
    Touching,
}

impl DcLaying {
    pub const ALL: [DcLaying; 3] = [DcLaying::FreeAir, DcLaying::Surface, DcLaying::Touching];

    pub fn label(&self) -> &'static str {
        match self {
            DcLaying::FreeAir => "In aria libera",
            DcLaying::Surface => "Su superficie",
            DcLaying::Touching => "Due cavi a contatto",
        }
    }
}

/// Sezioni dei cavi solari, in mm².
pub const DC_SECTIONS: [f64; 6] = [1.5, 2.5, 4.0, 6.0, 10.0, 16.0];

/// Portata dei cavi solari H1Z2Z2-K con 60 °C di aria e 120 °C sul conduttore (EN 50618,
/// allegato A), in A.
pub fn dc_iz(section: f64, laying: DcLaying) -> f64 {
    let i = DC_SECTIONS
        .iter()
        .position(|s| (*s - section).abs() < 1e-9)
        .unwrap_or(0);
    let t: [f64; 6] = match laying {
        DcLaying::FreeAir => [30.0, 41.0, 55.0, 70.0, 98.0, 132.0],
        DcLaying::Surface => [29.0, 39.0, 52.0, 67.0, 93.0, 125.0],
        DcLaying::Touching => [24.0, 33.0, 44.0, 57.0, 79.0, 107.0],
    };
    t[i]
}

/// Fusibili gPV (IEC 60269-6) in commercio, in A.
pub const FUSE_GPV: [f64; 8] = [10.0, 12.0, 15.0, 16.0, 20.0, 25.0, 30.0, 32.0];

/// Resistività del rame a 70 °C, in Ω·mm²/m.
const RHO70: f64 = 0.0206;

/// Potenza oltre la quale la CEI 0-21 non ammette più l'SPI integrato nell'inverter, in W.
pub const SPI_INTEGRATED_MAX: f64 = 11_080.0;
/// Oltre questa potenza serve il dispositivo di rincalzo al DDI, in W.
pub const BACKUP_DDI_MIN: f64 = 20_000.0;
/// Massima potenza di un impianto connesso in monofase, in W.
pub const SINGLE_PHASE_MAX: f64 = 6_000.0;
/// Oltre questa potenza la connessione è di norma in media tensione, in W.
pub const LV_MAX: f64 = 100_000.0;

/// Le soglie della protezione di interfaccia (SPI) per la bassa tensione, CEI 0-21: nome,
/// soglia, tempo di intervento. I valori definitivi sono nel regolamento di esercizio.
pub const SPI_SETTINGS: [(&str, &str, &str); 8] = [
    (
        "59.S1 massima tensione (media 10 min)",
        "1,10 Vn = 253 V",
        "≤ 3 s",
    ),
    ("59.S2 massima tensione", "1,15 Vn = 264,5 V", "0,2 s"),
    ("27.S1 minima tensione", "0,85 Vn = 195,5 V", "1,5 s"),
    ("27.S2 minima tensione", "0,15 Vn = 34,5 V", "0,2 s"),
    ("81>.S1 massima frequenza (restrittiva)", "50,2 Hz", "0,1 s"),
    ("81<.S1 minima frequenza (restrittiva)", "49,8 Hz", "0,1 s"),
    ("81>.S2 massima frequenza (permissiva)", "51,5 Hz", "0,1 s"),
    ("81<.S2 minima frequenza (permissiva)", "47,5 Hz", "0,1 s"),
];

/// La rete a cui si collega l'impianto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    /// Utente in bassa tensione: regola tecnica CEI 0-21.
    Lv,
    /// Utente con cabina propria in media tensione: CEI 0-16.
    Mv,
}

/// Il progetto di un impianto fotovoltaico: un tipo di modulo, inverter uguali, stringhe
/// uguali.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PvDesign {
    pub module: Module,
    pub inverter: Inverter,
    pub inverters: u32,
    /// Moduli in serie in ogni stringa.
    pub series: u32,
    /// Stringhe in parallelo su ogni MPPT.
    pub strings_per_mppt: u32,
    /// MPPT usati in ogni inverter.
    pub mppts_used: u32,
    pub site: Site,
    pub orientation: Orientation,
    /// Lunghezza di una stringa fino all'inverter (sola andata), in m.
    pub dc_length: f64,
    pub dc_section: f64,
    pub dc_laying: DcLaying,
    /// Linea c.a. da ogni inverter al quadro di consegna, in m.
    pub ac_length: f64,
    /// L'inverter garantisce che non immette correnti continue di guasto (lo dichiara il
    /// costruttore): basta un differenziale di tipo A.
    pub no_dc_leakage: bool,
    pub grid: Grid,
}

/// La tensione e la corrente di un ingresso MPPT nei casi estremi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StringValues {
    /// Temperatura di cella più alta (estate, pieno sole) e più bassa, in °C.
    pub t_cell_max: f64,
    pub t_cell_min: f64,
    pub voc_max: f64,
    pub vmp_min: f64,
    pub vmp_max: f64,
    pub vmp_stc: f64,
    /// Corrente di corto e di lavoro di un MPPT.
    pub isc_mppt: f64,
    pub imp_mppt: f64,
}

/// L'esito del progetto.
#[derive(Debug, Clone, PartialEq)]
pub struct PvReport {
    pub values: StringValues,
    pub modules: u32,
    pub strings: u32,
    /// Potenza di picco del generatore e potenza nominale degli inverter, in W.
    pub p_dc: f64,
    pub p_ac: f64,
    pub dc_ac_ratio: f64,
    pub area: f64,
    /// Produzione attesa nel primo anno, in kWh.
    pub energy_kwh: f64,
    /// Fusibili di stringa: corrente nominale, se servono.
    pub string_fuse: Option<f64>,
    pub dc_drop_pct: f64,
    /// Linea c.a. di ogni inverter: corrente, sezione, interruttore, caduta.
    pub i_ac: f64,
    pub ac_section: f64,
    pub ac_breaker: Option<Device>,
    pub ac_drop_pct: f64,
    pub checks: Vec<Check>,
    pub requirements: Vec<Requirement>,
}

impl PvDesign {
    /// Temperatura di cella al sole pieno: Tc = Ta + (NOCT − 20)·G/800, con G = 1000 W/m².
    pub fn t_cell_max(&self) -> f64 {
        self.site.t_max + (self.module.noct - 20.0) * 1000.0 / 800.0
    }

    pub fn values(&self) -> StringValues {
        let m = &self.module;
        let ns = self.series as f64;
        let np = self.strings_per_mppt as f64;
        let (tmax, tmin) = (self.t_cell_max(), self.site.t_min);
        StringValues {
            t_cell_max: tmax,
            t_cell_min: tmin,
            voc_max: ns * m.voc_at(tmin),
            vmp_min: ns * m.vmp_at(tmax),
            vmp_max: ns * m.vmp_at(tmin),
            vmp_stc: ns * m.vmp,
            isc_mppt: np * m.isc_at(tmax),
            imp_mppt: np * m.imp,
        }
    }

    pub fn strings(&self) -> u32 {
        self.inverters * self.mppts_used * self.strings_per_mppt
    }

    pub fn modules(&self) -> u32 {
        self.strings() * self.series
    }

    pub fn p_dc(&self) -> f64 {
        self.modules() as f64 * self.module.pmax
    }

    pub fn p_ac(&self) -> f64 {
        self.inverters as f64 * self.inverter.p_ac
    }

    /// Il campo di moduli in serie che sta nella finestra dell'inverter.
    pub fn series_range(&self) -> (u32, u32) {
        let m = &self.module;
        let inv = &self.inverter;
        let lo = (inv.mppt_min / m.vmp_at(self.t_cell_max())).ceil() as u32;
        let hi_voc = (inv.v_dc_max.min(m.v_sys) / m.voc_at(self.site.t_min)).floor() as u32;
        let hi_mpp = (inv.mppt_max / m.vmp_at(self.site.t_min)).floor() as u32;
        (lo.max(1), hi_voc.min(hi_mpp))
    }

    /// La caratteristica di un MPPT (stringhe in parallelo) alla temperatura di cella `t`.
    pub fn iv_mppt(&self, t: f64, n: usize) -> Vec<(f64, f64)> {
        let ns = self.series as f64;
        let np = self.strings_per_mppt as f64;
        self.module
            .iv(t, n)
            .into_iter()
            .map(|(v, i)| (v * ns, i * np))
            .collect()
    }

    fn ac_line(&self, section: f64) -> Line {
        let i = self.i_ac();
        Line {
            three_phase: self.inverter.three_phase,
            ib: i,
            pf: 1.0,
            length: self.ac_length,
            section,
            insulation: Insulation::Epr,
            method: Method::Conduit,
            t_amb: 30.0,
            circuits: 1,
        }
    }

    /// Corrente di uscita di un inverter a potenza nominale e cos φ = 1.
    pub fn i_ac(&self) -> f64 {
        if self.inverter.three_phase {
            self.inverter.p_ac / (3f64.sqrt() * 400.0)
        } else {
            self.inverter.p_ac / 230.0
        }
    }

    /// Sceglie linea e interruttore di un inverter: la sezione più piccola che supera le
    /// verifiche della CEI 64-8, aumentata finché l'innalzamento di tensione resta entro
    /// l'1 % (sopra, nelle ore di sole, la tensione al morsetto arriva alla soglia 59.S1 e
    /// l'inverter si stacca).
    pub fn design_ac(&self) -> (f64, Option<Device>, f64) {
        let Some((mut s, d)) = design_line(&self.ac_line(1.5), Curve::C) else {
            return (SECTIONS[SECTIONS.len() - 1], None, f64::NAN);
        };
        while self.ac_line(s).drop_pct() > 1.0 {
            match SECTIONS.iter().find(|x| **x > s) {
                Some(n) => s = *n,
                None => break,
            }
        }
        (s, Some(d), self.ac_line(s).drop_pct())
    }

    /// Caduta di tensione sulla stringa, andata e ritorno, alla corrente di lavoro.
    pub fn dc_drop_pct(&self) -> f64 {
        let v = self.values();
        let r = RHO70 * 2.0 * self.dc_length / self.dc_section;
        r * self.module.imp / v.vmp_stc * 100.0
    }

    /// I fusibili di stringa (CEI EN 62548): servono se la corrente inversa che le
    /// altre stringhe in parallelo mandano in una stringa guasta, (Np − 1)·1,25·Isc,
    /// supera la corrente inversa ammessa dal modulo. La taglia sta tra 1,5 e 2,4 Isc e
    /// non oltre il fusibile massimo del modulo. Restituisce (servono, taglia).
    pub fn string_fuse(&self) -> (bool, Option<f64>) {
        let m = &self.module;
        let np = self.strings_per_mppt as f64;
        let needed = np >= 3.0 && (np - 1.0) * 1.25 * m.isc > m.max_fuse;
        if !needed {
            return (false, None);
        }
        let lo = 1.5 * m.isc;
        let hi = (2.4 * m.isc).min(m.max_fuse);
        (
            true,
            FUSE_GPV.iter().copied().find(|r| *r >= lo && *r <= hi),
        )
    }

    /// La corrente che il cavo di stringa deve portare.
    pub fn dc_cable_current(&self) -> f64 {
        let m = &self.module;
        match self.string_fuse() {
            (true, Some(f)) => f,
            _ => {
                let np = self.strings_per_mppt as f64;
                1.25 * m.isc * (np - 1.0).max(1.0)
            }
        }
    }

    pub fn report(&self) -> PvReport {
        let m = &self.module;
        let inv = &self.inverter;
        let v = self.values();
        let mut checks = Vec::new();
        let mut req = Vec::new();
        let p_dc = self.p_dc();
        let p_ac = self.p_ac();
        let ratio = if p_ac > 0.0 { p_dc / p_ac } else { 0.0 };

        // Configurazione dell'inverter.
        checks.push(Check::pass(
            self.mppts_used <= inv.mppts && self.strings_per_mppt <= inv.inputs_per_mppt,
            "Ingressi dell'inverter",
            format!(
                "{} MPPT × {} stringhe",
                self.mppts_used, self.strings_per_mppt
            ),
            format!("{} MPPT × {} ingressi", inv.mppts, inv.inputs_per_mppt),
            "Dati del costruttore",
            "Ogni stringa ha bisogno della sua coppia di connettori sull'inverter.",
        ));
        // Tensioni.
        checks.push(Check::pass(
            v.voc_max <= inv.v_dc_max,
            "Tensione a vuoto a Tmin ≤ massima dell'inverter",
            qty(v.voc_max, "V"),
            format!("{} V", num(inv.v_dc_max, 0)),
            "CEI EN 62548 · CEI 82-25",
            format!(
                "Voc a {} °C: all'alba d'inverno la cella è fredda e la tensione sale. Oltre il \
                 limite l'inverter si guasta: togli moduli dalla stringa.",
                num(v.t_cell_min, 0)
            ),
        ));
        checks.push(Check::pass(
            v.voc_max <= m.v_sys,
            "Tensione a vuoto ≤ tensione di sistema del modulo",
            qty(v.voc_max, "V"),
            format!("{} V", num(m.v_sys, 0)),
            "CEI EN 61730",
            "L'isolamento dei moduli regge fino alla tensione massima di sistema.",
        ));
        checks.push(Check::new(
            "Tensione MPP d'estate ≥ minima MPPT",
            qty(v.vmp_min, "V"),
            format!("{} V", num(inv.mppt_min, 0)),
            "CEI 82-25",
            if v.vmp_min >= inv.mppt_min {
                Status::Ok
            } else {
                Status::Warn
            },
            format!(
                "Cella a {} °C (NOCT {} °C): sotto la finestra l'inverter non insegue più il \
                 massimo e perde produzione proprio nelle ore migliori.",
                num(v.t_cell_max, 0),
                num(m.noct, 0)
            ),
        ));
        checks.push(Check::new(
            "Tensione MPP d'inverno ≤ massima MPPT",
            qty(v.vmp_max, "V"),
            format!("{} V", num(inv.mppt_max, 0)),
            "CEI 82-25",
            if v.vmp_max <= inv.mppt_max {
                Status::Ok
            } else {
                Status::Warn
            },
            "Sopra la finestra l'inverter lavora fuori dal punto di massima potenza.",
        ));
        // Correnti.
        checks.push(Check::pass(
            v.isc_mppt <= inv.isc_max,
            "Corrente di corto per MPPT ≤ ammessa",
            qty(v.isc_mppt, "A"),
            format!("{} A", num(inv.isc_max, 0)),
            "CEI EN 62548 · dati inverter",
            "Isc delle stringhe in parallelo alla temperatura di cella più alta.",
        ));
        checks.push(Check::new(
            "Corrente di lavoro per MPPT ≤ massima",
            qty(v.imp_mppt, "A"),
            format!("{} A", num(inv.i_max, 0)),
            "Dati del costruttore",
            if v.imp_mppt <= inv.i_max {
                Status::Ok
            } else {
                Status::Warn
            },
            "Sopra la corrente massima l'inverter limita: si perde un po' di energia, senza danni.",
        ));
        // Potenze.
        checks.push(Check::new(
            "Rapporto potenza c.c./c.a.",
            num(ratio, 2),
            "tra 0,9 e 1,3",
            "Buona pratica",
            if (0.9..=1.3).contains(&ratio) {
                Status::Ok
            } else {
                Status::Warn
            },
            if ratio > 1.3 {
                "Generatore molto più grande dell'inverter: a mezzogiorno l'inverter taglia la potenza."
            } else if ratio < 0.9 {
                "Inverter sovradimensionato: lavora spesso a carico basso, con rendimento minore."
            } else {
                "Un generatore un po' più grande dell'inverter recupera le ore con poco sole."
            },
        ));
        checks.push(Check::pass(
            p_dc <= inv.p_dc_max * self.inverters as f64,
            "Potenza del generatore ≤ ammessa dagli inverter",
            power(p_dc),
            power(inv.p_dc_max * self.inverters as f64),
            "Dati del costruttore",
            "",
        ));

        // Fusibili e cavi di stringa.
        let (fuse_needed, fuse) = self.string_fuse();
        checks.push(Check::pass(
            !fuse_needed || fuse.is_some(),
            "Protezione delle stringhe dalla corrente inversa",
            match (fuse_needed, fuse) {
                (false, _) => "non serve".to_string(),
                (true, Some(f)) => format!("fusibili gPV {} A", num(f, 0)),
                (true, None) => "nessuna taglia adatta".to_string(),
            },
            format!(
                "(Np−1)·1,25·Isc = {} ≤ {} A",
                qty(
                    (self.strings_per_mppt as f64 - 1.0).max(0.0) * 1.25 * m.isc,
                    "A"
                ),
                num(m.max_fuse, 0)
            ),
            "CEI EN 62548",
            if fuse_needed {
                "Con tre o più stringhe in parallelo una stringa in corto riceve la corrente \
                 delle altre: fusibili su polo positivo e negativo, 1,5 Isc ≤ In ≤ 2,4 Isc."
            } else {
                "Con una o due stringhe per ingresso la corrente inversa resta sotto quella che il modulo regge."
            },
        ));
        let i_cable = self.dc_cable_current();
        let iz = dc_iz(self.dc_section, self.dc_laying);
        checks.push(Check::pass(
            iz >= i_cable,
            "Portata del cavo di stringa",
            format!("Iz {} A ({} mm²)", num(iz, 0), num(self.dc_section, 1)),
            format!("≥ {}", qty(i_cable, "A")),
            "CEI EN 62548 · EN 50618",
            "Cavo solare H1Z2Z2-K, 1,5 kV c.c.; deve portare 1,25 Isc (o il fusibile di stringa).",
        ));
        let drop = self.dc_drop_pct();
        checks.push(Check::new(
            "Caduta di tensione lato c.c.",
            format!("{} %", num(drop, 2)),
            "≤ 2 % (meglio ≤ 1 %)",
            "CEI 82-25",
            if drop <= 2.0 {
                Status::Ok
            } else {
                Status::Warn
            },
            "Perdita di energia sui cavi di stringa, alla corrente di massima potenza.",
        ));

        // Lato c.a.
        let i_ac = self.i_ac();
        let (ac_s, ac_b, ac_drop) = self.design_ac();
        checks.push(Check::pass(
            ac_b.is_some(),
            "Linea c.a. di ogni inverter",
            match ac_b {
                Some(d) => format!(
                    "{} mm², C{}",
                    num(ac_s, if ac_s.fract() == 0.0 { 0 } else { 1 }),
                    num(d.rating(), 0)
                ),
                None => "nessuna sezione adatta".into(),
            },
            format!("Ib {}", qty(i_ac, "A")),
            "CEI 64-8, 433 e 434",
            "Ib ≤ In ≤ Iz, energia passante e corto in fondo linea, cavo FG16 in tubo.",
        ));
        if ac_b.is_some() {
            checks.push(Check::new(
                "Innalzamento di tensione lato c.a.",
                format!("{} %", num(ac_drop, 2)),
                "≤ 1 %",
                "CEI 0-21 · buona pratica",
                if ac_drop <= 1.0 {
                    Status::Ok
                } else {
                    Status::Warn
                },
                "L'inverter alza la tensione per immettere: con cavi lunghi arriva alla soglia \
                 59.S1 (253 V) e si stacca nelle ore di massima produzione.",
            ));
        }

        // Connessione alla rete (CEI 0-21).
        let lv = self.grid == Grid::Lv;
        if lv && !inv.three_phase {
            checks.push(Check::pass(
                p_ac <= SINGLE_PHASE_MAX,
                "Connessione monofase",
                power(p_ac),
                "≤ 6 kW",
                "CEI 0-21",
                "Oltre 6 kW la produzione va distribuita sulle tre fasi.",
            ));
        }
        if lv {
            checks.push(Check::new(
                "Connessione in bassa tensione",
                power(p_ac),
                "≤ 100 kW",
                "CEI 0-21 · CEI 0-16",
                if p_ac <= LV_MAX {
                    Status::Ok
                } else {
                    Status::Warn
                },
                if p_ac <= LV_MAX {
                    "Regola tecnica per gli utenti attivi in bassa tensione."
                } else {
                    "Oltre 100 kW (fino a 200 kW a scelta del distributore) la connessione è in \
                 media tensione, con cabina e regola tecnica CEI 0-16."
                },
            ));
        }

        // Apparecchi da prevedere.
        req.push(Requirement::new(
            "Moduli",
            format!(
                "{} × {} ({}), {} stringhe da {}",
                self.modules(),
                m.name,
                power(m.pmax),
                self.strings(),
                self.series
            ),
            "CEI EN 61215 · CEI EN 61730",
        ));
        req.push(Requirement::new(
            "Inverter",
            format!(
                "{} × {} (rendimento europeo {} %)",
                self.inverters,
                inv.name,
                num(inv.efficiency, 1)
            ),
            "CEI EN 62109 · CEI 0-21",
        ));
        req.push(Requirement::new(
            "Sezionatore lato c.c.",
            format!(
                "≥ {} c.c., ≥ {} per MPPT, categoria DC-PV2",
                qty(v.voc_max, "V"),
                qty(1.25 * self.strings_per_mppt as f64 * m.isc, "A")
            ),
            "CEI EN 60947-3",
        ));
        if let (true, Some(f)) = (fuse_needed, fuse) {
            req.push(Requirement::new(
                "Fusibili di stringa",
                format!("gPV {} A, 1500 V c.c., su entrambi i poli", num(f, 0)),
                "IEC 60269-6",
            ));
        }
        req.push(Requirement::new(
            "Scaricatori lato c.c.",
            format!(
                "SPD tipo 2, Ucpv ≥ {}",
                qty(v.voc_max.max(1.2 * self.series as f64 * m.voc), "V")
            ),
            "CEI EN 61643-31 · CEI 82-25",
        ));
        req.push(Requirement::new(
            "Cavi di stringa",
            format!(
                "H1Z2Z2-K {} mm², {} m per stringa (andata)",
                num(self.dc_section, 1),
                num(self.dc_length, 0)
            ),
            "EN 50618",
        ));
        if let Some(d) = ac_b {
            req.push(Requirement::new(
                "Linea e interruttore c.a. (ogni inverter)",
                format!(
                    "FG16 {}{} mm², magnetotermico C{} {}",
                    if inv.three_phase { "5G" } else { "3G" },
                    num(ac_s, if ac_s.fract() == 0.0 { 0 } else { 1 }),
                    num(d.rating(), 0),
                    if inv.three_phase { "4P" } else { "2P" }
                ),
                "CEI 64-8",
            ));
        }
        req.push(Requirement::new(
            "Differenziale",
            if self.no_dc_leakage {
                "Tipo A, 30 mA o 300 mA secondo l'impianto: l'inverter esclude correnti continue di guasto"
                    .to_string()
            } else {
                "Tipo B: l'inverter non esclude correnti di guasto continue".to_string()
            },
            "CEI 64-8, sezione 712",
        ));
        let spi = if !lv {
            "SPI esterna conforme alla CEI 0-16 (59, 27, 81, 59N), che comanda il DDI sul lato BT"
                .to_string()
        } else if p_ac <= SPI_INTEGRATED_MAX {
            "Integrata nell'inverter (ammessa fino a 11,08 kW), con DDI interno".to_string()
        } else {
            "SPI esterna certificata con DDI (contattore o interruttore con bobina di minima)"
                .to_string()
        };
        req.push(Requirement::new(
            "Protezione di interfaccia (SPI)",
            spi,
            if lv { "CEI 0-21" } else { "CEI 0-16" },
        ));
        if p_ac > BACKUP_DDI_MIN {
            req.push(Requirement::new(
                "Rincalzo al DDI",
                "Secondo dispositivo che apre se il DDI non apre (può essere il DG)",
                if lv { "CEI 0-21" } else { "CEI 0-16" },
            ));
        }
        if lv {
            req.push(Requirement::new(
                "Dispositivo generale (DG)",
                "Magnetotermico differenziale a valle del contatore di scambio",
                "CEI 0-21",
            ));
        }
        req.push(Requirement::new(
            "Misura",
            "Contatore di produzione (M2) e contatore bidirezionale di scambio (M1)",
            if lv {
                "CEI 0-21 · ARERA"
            } else {
                "CEI 0-16 · ARERA"
            },
        ));
        req.push(Requirement::new(
            "Cartellonistica",
            "Avviso di impianto fotovoltaico con doppia alimentazione su quadri e accessi",
            "Guida CEI 82-25 · VVF",
        ));

        PvReport {
            values: v,
            modules: self.modules(),
            strings: self.strings(),
            p_dc,
            p_ac,
            dc_ac_ratio: ratio,
            area: self.modules() as f64 * m.area,
            energy_kwh: p_dc / 1000.0 * self.site.yield_kwh_kwp * self.orientation.factor(),
            string_fuse: fuse,
            dc_drop_pct: drop,
            i_ac,
            ac_section: ac_s,
            ac_breaker: ac_b,
            ac_drop_pct: ac_drop,
            checks,
            requirements: req,
        }
    }

    /// Il numero di stringhe e di moduli in serie che va meglio per la potenza voluta:
    /// stringhe al centro della finestra e il generatore più vicino alla potenza chiesta.
    pub fn sized_for(mut self, p_target: f64) -> PvDesign {
        let (lo, hi) = self.series_range();
        if lo > hi {
            return self;
        }
        let mut best: Option<(f64, PvDesign)> = None;
        for inverters in 1..=20u32 {
            for mppts in 1..=self.inverter.mppts {
                for np in 1..=self.inverter.inputs_per_mppt {
                    for ns in lo..=hi {
                        let d = PvDesign {
                            inverters,
                            mppts_used: mppts,
                            strings_per_mppt: np,
                            series: ns,
                            ..self
                        };
                        let r = d.report();
                        if r.checks.iter().any(|c| c.status == Status::Fail) {
                            continue;
                        }
                        let ratio_pen = if (0.95..=1.25).contains(&r.dc_ac_ratio) {
                            0.0
                        } else {
                            0.5
                        };
                        let score = (r.p_dc - p_target).abs() / p_target + ratio_pen;
                        if best.as_ref().is_none_or(|(s, _)| score < *s) {
                            best = Some((score, d));
                        }
                    }
                }
            }
        }
        if let Some((_, d)) = best {
            self = d;
        }
        self
    }
}

/// Gli esempi: impianto domestico e impianto su capannone.
pub fn examples() -> Vec<(&'static str, PvDesign)> {
    let home = PvDesign {
        module: MODULES[1],
        inverter: INVERTERS[1],
        inverters: 1,
        series: 7,
        strings_per_mppt: 1,
        mppts_used: 2,
        site: SITES[1],
        orientation: Orientation::South30,
        dc_length: 25.0,
        dc_section: 4.0,
        dc_laying: DcLaying::Surface,
        ac_length: 10.0,
        no_dc_leakage: true,
        grid: Grid::Lv,
    };
    let shed = PvDesign {
        module: MODULES[2],
        inverter: INVERTERS[4],
        inverters: 1,
        series: 14,
        strings_per_mppt: 2,
        mppts_used: 4,
        site: SITES[4],
        orientation: Orientation::EastWest10,
        dc_length: 45.0,
        dc_section: 6.0,
        dc_laying: DcLaying::Touching,
        ac_length: 30.0,
        no_dc_leakage: true,
        grid: Grid::Lv,
    };
    let old = PvDesign {
        module: MODULES[3],
        inverter: INVERTERS[2],
        inverters: 1,
        series: 24,
        strings_per_mppt: 1,
        mppts_used: 2,
        site: SITES[0],
        orientation: Orientation::South30,
        dc_length: 30.0,
        dc_section: 4.0,
        dc_laying: DcLaying::Surface,
        ac_length: 15.0,
        no_dc_leakage: false,
        grid: Grid::Lv,
    };
    vec![
        ("Casa a Milano, 6 kW monofase", home),
        ("Capannone a Bologna, 50 kW est-ovest", shed),
        ("Stringa troppo lunga a Bolzano (da correggere)", old),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_curva_passa_per_i_punti_di_targa() {
        let m = MODULES[1];
        let c = m.iv(25.0, 2001);
        assert!((c[0].1 - m.isc).abs() < 0.05);
        assert!(c.last().unwrap().1 < 0.2);
        let (v, i) = c
            .iter()
            .copied()
            .max_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)))
            .unwrap();
        assert!((v * i - m.pmax).abs() / m.pmax < 0.03, "{}", v * i);
        assert!((v - m.vmp).abs() < 1.5, "{v}");
    }

    #[test]
    fn il_freddo_alza_la_tensione() {
        let m = MODULES[0];
        // -10 °C: +35 K sotto i 25 °C, β = −0,28 %/K → +9,8 %.
        assert!((m.voc_at(-10.0) / m.voc - 1.098).abs() < 1e-3);
        assert!(m.vmp_at(70.0) < m.vmp * 0.85);
    }

    #[test]
    fn gli_esempi_buoni_passano() {
        for (name, d) in examples().into_iter().take(2) {
            let r = d.report();
            for c in &r.checks {
                assert_ne!(c.status, Status::Fail, "{name}: {} {}", c.what, c.value);
            }
        }
    }

    #[test]
    fn la_stringa_lunga_a_bolzano_supera_la_tensione() {
        let d = examples()[2].1;
        let r = d.report();
        assert!(r.values.voc_max > d.inverter.v_dc_max.min(d.module.v_sys));
        assert!(r
            .checks
            .iter()
            .any(|c| c.status == Status::Fail && c.what.contains("vuoto")));
        let (lo, hi) = d.series_range();
        assert!(lo <= hi && hi < d.series, "{lo}..{hi}");
    }

    #[test]
    fn tre_stringhe_in_parallelo_vogliono_i_fusibili() {
        let mut d = examples()[1].1;
        d.inverter.inputs_per_mppt = 3;
        d.inverter.isc_max = 60.0;
        d.inverter.i_max = 45.0;
        d.strings_per_mppt = 3;
        let (need, f) = d.string_fuse();
        assert!(need);
        // 1,5·14 = 21 ≤ In ≤ min(2,4·14, 25) → 25 A.
        assert_eq!(f, Some(25.0));
    }

    #[test]
    fn oltre_11_kw_serve_la_spi_esterna() {
        let r = examples()[1].1.report();
        assert!(r
            .requirements
            .iter()
            .any(|q| q.item.contains("SPI") && q.spec.contains("esterna")));
        assert!(r.requirements.iter().any(|q| q.item.contains("Rincalzo")));
        let r = examples()[0].1.report();
        assert!(r
            .requirements
            .iter()
            .any(|q| q.item.contains("SPI") && q.spec.contains("Integrata")));
    }

    #[test]
    fn il_dimensionamento_automatico_trova_un_impianto_a_norma() {
        let d = examples()[2].1.sized_for(10_000.0);
        let r = d.report();
        assert!(r.checks.iter().all(|c| c.status != Status::Fail));
        assert!((r.p_dc - 10_000.0).abs() < 2500.0, "{}", r.p_dc);
    }

    #[test]
    fn la_linea_ca_resta_entro_l_uno_per_cento() {
        let mut d = examples()[0].1;
        d.ac_length = 40.0;
        let (s, b, drop) = d.design_ac();
        assert!(b.is_some());
        assert!(drop <= 1.0, "{drop} con {s} mm²");
    }
}
