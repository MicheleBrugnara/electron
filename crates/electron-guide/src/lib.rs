//! # electron-guide
//!
//! Le procedure di progetto guidate: si parte dalle specifiche (che cosa deve fare il
//! sistema, in che condizioni) e si arriva, un passo alla volta, a uno schema a blocchi
//! fatto di componenti veri, con le verifiche di compatibilità e la teoria di ogni scelta.
//!
//! Ogni procedura dichiara i suoi passi ([`StepInfo`]) e produce verifiche ([`Check`])
//! etichettate con il passo a cui appartengono: l'interfaccia ne ricava da sola la barra
//! dei passi con lo stato di ciascuno. Così una nuova procedura (alimentatore, filtro
//! attivo, catena di acquisizione…) riusa la stessa ossatura.
//!
//! - [`wireless`]: un collegamento radio, dalla frequenza e dalla distanza fino ad
//!   antenne, LNA, PA, filtri e ricetrasmettitore presi da un catalogo di parti reali.
//! - [`line`]: una linea di trasmissione (radio, TV, Ethernet) con cavi e connettori veri.
//! - [`fiber`]: un collegamento in fibra ottica con moduli SFP veri, bilancio e dispersione.

pub mod fiber;
pub mod line;
pub mod wireless;

/// L'esito di una verifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Superata.
    Ok,
    /// Funziona, ma con poco margine o contro la buona pratica.
    Warn,
    /// Così il sistema non funziona (o non è a norma).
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

    /// Il peggiore tra gli esiti.
    pub fn worst(items: impl IntoIterator<Item = Status>) -> Status {
        items.into_iter().max().unwrap_or(Status::Ok)
    }
}

/// Un passo di una procedura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepInfo {
    pub title: &'static str,
    /// Che cosa si decide in questo passo, in una riga.
    pub subtitle: &'static str,
    /// La scheda di teoria da aprire.
    pub sheet: &'static str,
}

/// Una verifica: che cosa, valore, limite, da dove viene il limite e che cosa fare.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Il passo della procedura a cui appartiene.
    pub step: usize,
    pub what: String,
    pub value: String,
    pub limit: String,
    /// La regola, la norma o il datasheet da cui viene il limite.
    pub source: &'static str,
    pub status: Status,
    /// Che cosa vuol dire, o come rimediare.
    pub note: String,
}

impl Check {
    pub fn new(
        step: usize,
        what: impl Into<String>,
        value: impl Into<String>,
        limit: impl Into<String>,
        source: &'static str,
        status: Status,
    ) -> Check {
        Check {
            step,
            what: what.into(),
            value: value.into(),
            limit: limit.into(),
            source,
            status,
            note: String::new(),
        }
    }

    pub fn note(mut self, n: impl Into<String>) -> Check {
        self.note = n.into();
        self
    }
}

/// Lo stato di ogni passo: il peggiore tra le sue verifiche.
pub fn step_status(steps: usize, checks: &[Check]) -> Vec<Status> {
    (0..steps)
        .map(|i| Status::worst(checks.iter().filter(|c| c.step == i).map(|c| c.status)))
        .collect()
}

/// Un numero con `d` decimali e la virgola, all'italiana.
pub fn num(v: f64, d: usize) -> String {
    let s = format!("{v:.d$}").replace('.', ",");
    if s == "-0" || s.starts_with("-0,") && s.trim_start_matches("-0,").chars().all(|c| c == '0') {
        s.trim_start_matches('-').to_string()
    } else {
        s
    }
}

/// Una distanza leggibile: 350 m, 2,4 km.
pub fn distance(d: f64) -> String {
    if d >= 10_000.0 {
        format!("{} km", num(d / 1000.0, 0))
    } else if d >= 1000.0 {
        format!("{} km", num(d / 1000.0, 1))
    } else if d >= 10.0 {
        format!("{} m", num(d, 0))
    } else {
        format!("{} m", num(d, 1))
    }
}

/// Una frequenza leggibile: 868 MHz, 2,44 GHz.
pub fn freq(f: f64) -> String {
    let (v, u) = if f >= 1e9 {
        (f / 1e9, "GHz")
    } else if f >= 1e6 {
        (f / 1e6, "MHz")
    } else if f >= 1e3 {
        (f / 1e3, "kHz")
    } else {
        (f, "Hz")
    };
    let s = format!("{v:.3}");
    let s = s
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",");
    format!("{s} {u}")
}

/// Un bit rate leggibile: 250 kbit/s, 6,5 Mbit/s.
pub fn rate(r: f64) -> String {
    let (v, u) = if r >= 1e6 {
        (r / 1e6, "Mbit/s")
    } else if r >= 1e3 {
        (r / 1e3, "kbit/s")
    } else {
        (r, "bit/s")
    };
    let d = if v >= 100.0 {
        0
    } else if v >= 10.0 {
        1
    } else {
        2
    };
    let s = format!("{v:.d$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    format!("{} {u}", s.replace('.', ","))
}

/// Una potenza in dBm con il valore in watt: "+20 dBm (100 mW)".
pub fn dbm(p: f64) -> String {
    let w = 10f64.powf(p / 10.0) / 1000.0;
    let lin = if w >= 1.0 {
        format!("{} W", num(w, 1))
    } else if w >= 1e-3 {
        format!("{} mW", num(w * 1e3, if w >= 0.01 { 0 } else { 1 }))
    } else if w >= 1e-6 {
        format!("{} µW", num(w * 1e6, 1))
    } else if w >= 1e-9 {
        format!("{} nW", num(w * 1e9, 1))
    } else if w >= 1e-12 {
        format!("{} pW", num(w * 1e12, 1))
    } else {
        format!("{} fW", num(w * 1e15, 1))
    };
    format!("{} dBm ({lin})", signed(p, 1))
}

/// Un numero con il segno davanti: +3,0, −7,5.
pub fn signed(v: f64, d: usize) -> String {
    let s = num(v.abs(), d);
    if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        format!("−{s}")
    } else {
        format!("+{s}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formati() {
        assert_eq!(freq(2.44e9), "2,44 GHz");
        assert_eq!(freq(868e6), "868 MHz");
        assert_eq!(rate(250e3), "250 kbit/s");
        assert_eq!(rate(6.5e6), "6,5 Mbit/s");
        assert_eq!(distance(2400.0), "2,4 km");
        assert_eq!(dbm(20.0), "+20,0 dBm (100 mW)");
        assert_eq!(signed(-7.5, 1), "−7,5");
        assert_eq!(num(-0.01, 1), "0,0");
    }

    #[test]
    fn stato_dei_passi() {
        let c = vec![
            Check::new(0, "a", "", "", "", Status::Ok),
            Check::new(0, "b", "", "", "", Status::Warn),
            Check::new(2, "c", "", "", "", Status::Fail),
        ];
        assert_eq!(
            step_status(3, &c),
            vec![Status::Warn, Status::Ok, Status::Fail]
        );
    }
}
