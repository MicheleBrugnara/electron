//! # electron-industry
//!
//! Gli impianti industriali e fotovoltaici di ElectrON, con le verifiche delle norme e i
//! progetti tipo da cui partire:
//!
//! - [`pv`]: impianto fotovoltaico connesso alla rete. Stringhe e finestra MPPT con le
//!   temperature del sito (CEI EN 62548, guida CEI 82-25), fusibili di stringa, cavi
//!   solari, lato c.a. e regole di connessione della CEI 0-21;
//! - [`substation`]: cabina di trasformazione MT/BT di un utente (CEI 0-16): scelta del
//!   trasformatore, corto circuito sulle sbarre BT, protezione generale, rifasamento e
//!   impianto di terra (CEI EN 50522);
//! - [`drive`]: partenza motore industriale: avviamento, salvamotore, contattore in AC-3,
//!   linea, caduta allo spunto e rifasamento locale (IEC 60947-4-1, CEI 64-8);
//! - [`project`]: i progetti tipo, che mettono insieme le parti e producono le verifiche;
//! - [`report`]: la relazione tecnica in PDF, con cartiglio.
//!
//! I calcoli seguono i metodi delle norme in forma semplificata, adatta allo studio e al
//! progetto di massima: il progetto esecutivo resta del professionista abilitato, con i
//! dati dei costruttori e del distributore.

pub mod drive;
pub mod project;
pub mod pv;
pub mod report;
pub mod substation;

/// L'esito di una verifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Superata.
    Ok,
    /// Non vieta l'impianto ma va guardata: resa, margini, buona pratica.
    Warn,
    /// Non superata: il progetto così non è a norma (o non funziona).
    Fail,
}

impl Status {
    pub fn label(&self) -> &'static str {
        match self {
            Status::Ok => "OK",
            Status::Warn => "Attenzione",
            Status::Fail => "Non superata",
        }
    }
}

/// Una verifica con il riferimento alla norma.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub what: String,
    /// Il valore calcolato, già scritto con le unità.
    pub value: String,
    /// Il limite con cui si confronta.
    pub limit: String,
    pub norm: &'static str,
    pub status: Status,
    /// Che cosa vuol dire, o come rimediare.
    pub note: String,
}

impl Check {
    pub fn new(
        what: impl Into<String>,
        value: impl Into<String>,
        limit: impl Into<String>,
        norm: &'static str,
        status: Status,
        note: impl Into<String>,
    ) -> Check {
        Check {
            what: what.into(),
            value: value.into(),
            limit: limit.into(),
            norm,
            status,
            note: note.into(),
        }
    }

    /// Una verifica superata o no.
    pub fn pass(
        ok: bool,
        what: impl Into<String>,
        value: impl Into<String>,
        limit: impl Into<String>,
        norm: &'static str,
        note: impl Into<String>,
    ) -> Check {
        Check::new(
            what,
            value,
            limit,
            norm,
            if ok { Status::Ok } else { Status::Fail },
            note,
        )
    }
}

/// Un apparecchio da prevedere, con la sua specifica (per la distinta e la relazione).
#[derive(Debug, Clone, PartialEq)]
pub struct Requirement {
    pub item: String,
    pub spec: String,
    pub norm: &'static str,
}

impl Requirement {
    pub fn new(item: impl Into<String>, spec: impl Into<String>, norm: &'static str) -> Self {
        Requirement {
            item: item.into(),
            spec: spec.into(),
            norm,
        }
    }
}

/// L'esito peggiore di un elenco di verifiche.
pub fn worst(checks: &[Check]) -> Status {
    if checks.iter().any(|c| c.status == Status::Fail) {
        Status::Fail
    } else if checks.iter().any(|c| c.status == Status::Warn) {
        Status::Warn
    } else {
        Status::Ok
    }
}

/// Un numero con `d` decimali e la virgola, all'italiana.
pub fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// Un numero con l'unità e i decimali giusti per la grandezza: 3,2 kW, 412 V, 0,85.
pub fn qty(v: f64, unit: &str) -> String {
    let a = v.abs();
    let d = if a >= 100.0 {
        0
    } else if a >= 10.0 {
        1
    } else {
        2
    };
    if unit.is_empty() {
        num(v, d)
    } else {
        format!("{} {unit}", num(v, d))
    }
}

/// La potenza in W, kW o MW.
pub fn power(w: f64) -> String {
    if w.abs() >= 1e6 {
        qty(w / 1e6, "MW")
    } else if w.abs() >= 1e3 {
        qty(w / 1e3, "kW")
    } else {
        qty(w, "W")
    }
}

/// La corrente in A o kA.
pub fn current(a: f64) -> String {
    if a.abs() >= 1e3 {
        qty(a / 1e3, "kA")
    } else {
        qty(a, "A")
    }
}

/// La prima taglia della serie che arriva almeno a `v` (l'ultima se nessuna basta).
pub fn next_size(series: &[f64], v: f64) -> Option<f64> {
    series.iter().copied().find(|s| *s >= v - 1e-9)
}

/// Correnti nominali degli interruttori: modulari fino a 63 A, scatolati oltre.
pub const BREAKERS: [f64; 19] = [
    6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0,
    250.0, 320.0, 400.0, 500.0,
];

/// La linea più piccola che supera le verifiche della CEI 64-8 (Ib ≤ In ≤ Iz, I2 ≤ 1,45
/// Iz, caduta, energia passante) con un interruttore della curva data, anche oltre i
/// modulari. Restituisce sezione e interruttore.
pub fn design_line(
    line: &electron_power::cable::Line,
    curve: electron_power::protection::Curve,
) -> Option<(f64, electron_power::protection::Device)> {
    use electron_power::cable::{Line, SECTIONS};
    use electron_power::protection::Device;
    for s in SECTIONS {
        let l = Line {
            section: s,
            ..*line
        };
        for r in BREAKERS {
            if r < line.ib {
                continue;
            }
            let d = Device::Breaker { rating: r, curve };
            let c = l.check(&d);
            if c.coordination && c.overload && c.drop_ok && c.thermal_ok {
                return Some((s, d));
            }
        }
    }
    None
}
