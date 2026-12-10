//! La procedura guidata per una linea di trasmissione: dal "che cosa collego, a che
//! frequenza, quanto lontano" al cavo, ai connettori e alle verifiche di perdita, potenza
//! e riflessioni, con cavi veri presi dai datasheet.
//!
//! Tre applicazioni:
//! - **radio**: la discesa tra una radio e la sua antenna (50 Ω);
//! - **TV e satellite**: dall'antenna o dall'LNB alla presa (75 Ω), con i livelli in dBµV;
//! - **Ethernet**: un canale in rame a 4 coppie (100 Ω), con le categorie TIA-568.

pub mod cables;

use crate::{num, Check, Status, StepInfo};
use cables::{connector_for, Cable, CableKind, Connector, CABLES};
use electron_rf::tline;

pub const STEPS: [StepInfo; 6] = [
    StepInfo {
        title: "Che cosa colleghi",
        subtitle: "applicazione, frequenza, lunghezza, potenza",
        sheet: "linee-trasmissione",
    },
    StepInfo {
        title: "Impedenza",
        subtitle: "perché 50, 75 o 100 Ω e come la fa la geometria",
        sheet: "linee-trasmissione",
    },
    StepInfo {
        title: "Cavo e perdite",
        subtitle: "quanti dB si perdono e quale cavo basta",
        sheet: "linee-trasmissione",
    },
    StepInfo {
        title: "Potenza e posa",
        subtitle: "riscaldamento, connettori, esterno e curve",
        sheet: "linee-trasmissione",
    },
    StepInfo {
        title: "Riflessioni",
        subtitle: "carico non adattato: VSWR, return loss, potenza persa",
        sheet: "linee-trasmissione",
    },
    StepInfo {
        title: "Riepilogo",
        subtitle: "la linea completa e la distinta",
        sheet: "linee-trasmissione",
    },
];

/// Che cosa collega la linea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    Radio,
    Tv,
    Ethernet,
}

impl App {
    pub const ALL: [App; 3] = [App::Radio, App::Tv, App::Ethernet];

    pub fn label(&self) -> &'static str {
        match self {
            App::Radio => "Radio → antenna (50 Ω)",
            App::Tv => "TV e satellite (75 Ω)",
            App::Ethernet => "Rete Ethernet (100 Ω)",
        }
    }

    pub fn z0(&self) -> f64 {
        match self {
            App::Radio => 50.0,
            App::Tv => 75.0,
            App::Ethernet => 100.0,
        }
    }
}

impl std::fmt::Display for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// La velocità di una rete Ethernet in rame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    G1,
    G2_5,
    G5,
    G10,
}

impl Speed {
    pub const ALL: [Speed; 4] = [Speed::G1, Speed::G2_5, Speed::G5, Speed::G10];

    pub fn label(&self) -> &'static str {
        match self {
            Speed::G1 => "1000BASE-T · 1 Gbit/s",
            Speed::G2_5 => "2.5GBASE-T · 2,5 Gbit/s",
            Speed::G5 => "5GBASE-T · 5 Gbit/s",
            Speed::G10 => "10GBASE-T · 10 Gbit/s",
        }
    }

    /// La banda che il canale deve garantire (Hz).
    pub fn bandwidth(&self) -> f64 {
        match self {
            Speed::G1 | Speed::G2_5 => 100e6,
            Speed::G5 => 250e6,
            Speed::G10 => 500e6,
        }
    }

    /// Fino a che lunghezza un cavo di quella categoria regge la velocità (m), o `None`.
    pub fn reach(&self, cable: &Cable) -> Option<f64> {
        let bw = cable.f_max;
        match self {
            Speed::G1 | Speed::G2_5 => (bw >= 100e6).then_some(100.0),
            Speed::G5 => (bw >= 250e6).then_some(100.0),
            Speed::G10 => {
                if bw >= 500e6 {
                    Some(100.0)
                } else if bw >= 250e6 {
                    // TIA TSB-155: Cat 6 fino a 55 m.
                    Some(55.0)
                } else {
                    None
                }
            }
        }
    }
}

impl std::fmt::Display for Speed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Le specifiche.
#[derive(Debug, Clone, PartialEq)]
pub struct Specs {
    pub app: App,
    /// Frequenza di lavoro (Hz); per Ethernet viene dalla velocità.
    pub f: f64,
    /// Lunghezza del cavo (m).
    pub len: f64,
    /// Perdita ammessa (dB) per la radio.
    pub budget_db: f64,
    /// Potenza in trasmissione (W) per la radio.
    pub power_w: f64,
    pub outdoor: bool,
    /// VSWR del carico (antenna) alla frequenza di lavoro.
    pub load_vswr: f64,
    /// Coppie di connettori lungo la linea (2 = uno per capo).
    pub joints: u32,
    pub speed: Speed,
    /// TV: livello all'uscita dell'antenna o dell'amplificatore (dBµV).
    pub src_dbuv: f64,
    /// TV: livello minimo alla presa (dBµV).
    pub min_dbuv: f64,
    /// Il cavo fissato dall'utente (indice nel catalogo), o `None` per la scelta automatica.
    pub cable: Option<usize>,
}

impl Specs {
    /// La frequenza con cui si valuta il cavo.
    pub fn f_eval(&self) -> f64 {
        match self.app {
            App::Ethernet => self.speed.bandwidth(),
            _ => self.f,
        }
    }

    /// La perdita che ci si può permettere (dB).
    pub fn budget(&self) -> f64 {
        match self.app {
            App::Radio => self.budget_db,
            App::Tv => self.src_dbuv - self.min_dbuv,
            App::Ethernet => channel_limit(self.speed),
        }
    }
}

/// Il limite di perdita del canale Ethernet alla frequenza più alta della classe
/// (TIA-568.2-D, canale di 100 m con 4 connessioni).
pub fn channel_limit(s: Speed) -> f64 {
    match s {
        Speed::G1 | Speed::G2_5 => 24.0,
        Speed::G5 => 35.9,
        Speed::G10 => 49.3,
    }
}

/// Le perdite delle connessioni di un canale dati (k·√f in MHz, dB ognuna).
fn rj45_loss(cable: &Cable, f: f64) -> f64 {
    let k = if cable.f_max >= 250e6 { 0.02 } else { 0.04 };
    k * (f / 1e6).sqrt()
}

/// Un cavo valutato con le specifiche.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub index: usize,
    pub cable: &'static Cable,
    pub connector: Option<&'static Connector>,
    pub loss_cable: f64,
    pub loss_conn: f64,
    pub p_max: Option<f64>,
    pub cost: f64,
    /// Supera perdita, potenza e posa.
    pub fits: bool,
    /// Perché no, in breve.
    pub why_not: String,
}

impl Candidate {
    pub fn loss(&self) -> f64 {
        self.loss_cable + self.loss_conn
    }
}

fn evaluate_cable(s: &Specs, index: usize) -> Option<Candidate> {
    let c = &CABLES[index];
    let f = s.f_eval();
    let right_kind = match s.app {
        App::Ethernet => c.kind == CableKind::TwistedPair,
        _ => c.kind == CableKind::Coax,
    };
    if !right_kind || c.z0 != s.app.z0() {
        return None;
    }
    let loss_cable = c.db_per_100m(f) * s.len / 100.0;
    let (connector, loss_conn) = match s.app {
        App::Ethernet => (
            cables::CONNECTORS.iter().find(|k| k.name == "RJ45"),
            4.0 * rj45_loss(c, f),
        ),
        _ => {
            let k = connector_for(c, f, s.outdoor);
            (k, k.map(|k| k.loss(f)).unwrap_or(0.0) * s.joints as f64)
        }
    };
    let p_max = c.max_power(f);
    let mut why = Vec::new();
    match s.app {
        App::Ethernet => match s.speed.reach(c) {
            None => why.push("categoria troppo bassa".to_string()),
            Some(r) if s.len > r => why.push(format!("a questa velocità solo fino a {} m", r)),
            _ => {}
        },
        _ => {
            if f > c.f_max {
                why.push("non lavora a questa frequenza".into());
            }
        }
    }
    if loss_cable + loss_conn > s.budget() {
        why.push(format!("perde {} dB", num(loss_cable + loss_conn, 1)));
    }
    if s.app == App::Radio {
        if let Some(p) = p_max {
            if s.power_w > p {
                why.push("scalda troppo".into());
            }
        }
    }
    if s.outdoor && !c.outdoor {
        why.push("guaina da interno".into());
    }
    if connector.is_none() {
        why.push("nessun connettore adatto".into());
    }
    Some(Candidate {
        index,
        cable: c,
        connector,
        loss_cable,
        loss_conn,
        p_max,
        cost: c.eur_m * s.len,
        fits: why.is_empty(),
        why_not: why.join(", "),
    })
}

/// Il progetto: il cavo scelto, i numeri e le verifiche.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub candidates: Vec<Candidate>,
    pub chosen: Candidate,
    /// |Γ| del carico, e quello visto all'ingresso attraverso le perdite.
    pub gamma_load: f64,
    pub gamma_in: f64,
    pub vswr_in: f64,
    pub mismatch_db: f64,
    /// Potenza che arriva al carico (W), per la radio.
    pub p_load_w: f64,
    /// Livello alla presa (dBµV), per la TV.
    pub out_dbuv: f64,
    pub delay_ns: f64,
    /// Lunghezza in lunghezze d'onda sulla linea.
    pub wavelengths: f64,
    pub checks: Vec<Check>,
}

impl Design {
    pub fn status(&self) -> Vec<Status> {
        crate::step_status(STEPS.len(), &self.checks)
    }
}

pub fn evaluate(s: &Specs) -> Option<Design> {
    let mut candidates: Vec<Candidate> = (0..CABLES.len())
        .filter_map(|i| evaluate_cable(s, i))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let chosen = match s
        .cable
        .and_then(|i| candidates.iter().find(|c| c.index == i))
    {
        Some(c) => c.clone(),
        None => {
            // Il più economico tra quelli che stanno nel budget con un po' di margine
            // (15 %), poi tra quelli che ci stanno appena.
            let cheapest = |margin: f64| {
                candidates
                    .iter()
                    .filter(|c| c.fits && c.loss() <= s.budget() * margin)
                    .min_by(|a, b| a.cost.total_cmp(&b.cost))
            };
            match cheapest(0.85).or_else(|| cheapest(1.0)) {
                Some(c) => c.clone(),
                None => candidates
                    .iter()
                    .min_by(|a, b| a.loss().total_cmp(&b.loss()))
                    .cloned()?,
            }
        }
    };
    candidates.sort_by(|a, b| a.loss().total_cmp(&b.loss()));
    let f = s.f_eval();
    let loss = chosen.loss();
    let gamma_load = if s.app == App::Ethernet {
        0.0
    } else {
        ((s.load_vswr - 1.0) / (s.load_vswr + 1.0)).max(0.0)
    };
    let gamma_in = tline::gamma_through(gamma_load, loss);
    let vswr_in = tline::vswr(gamma_in);
    let mismatch_db = tline::mismatch_loss(gamma_load);
    let p_load_w = s.power_w * 10f64.powf(-(loss + mismatch_db) / 10.0);
    let out_dbuv = s.src_dbuv - loss;
    let c = chosen.cable;
    let delay_ns = s.len * tline::delay_per_m(c.vf) * 1e9;
    let wavelengths = s.len / tline::wavelength(f, c.vf);
    let mut d = Design {
        candidates,
        chosen,
        gamma_load,
        gamma_in,
        vswr_in,
        mismatch_db,
        p_load_w,
        out_dbuv,
        delay_ns,
        wavelengths,
        checks: Vec::new(),
    };
    d.checks = checks(s, &d);
    Some(d)
}

fn checks(s: &Specs, d: &Design) -> Vec<Check> {
    let mut v = Vec::new();
    let c = d.chosen.cable;
    let f = s.f_eval();
    let fq = crate::freq(f);
    // ---- 0: specifiche ----
    match s.app {
        App::Ethernet => v.push(
            Check::new(
                0,
                "Lunghezza del canale",
                format!("{} m", num(s.len, 0)),
                "≤ 100 m (90 m posati + 10 m di bretelle)",
                "IEEE 802.3, TIA-568.2-D",
                if s.len <= 100.0 {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note("Oltre i 100 m serve uno switch in mezzo, oppure la fibra ottica."),
        ),
        App::Tv => v.push(
            Check::new(
                0,
                "Margine tra sorgente e presa",
                format!("{} dB", num(s.budget(), 1)),
                "> 0 dB",
                "CEI 100-7: livelli alla presa",
                if s.budget() > 0.0 {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note("La sorgente è già sotto il minimo: serve un amplificatore da palo."),
        ),
        App::Radio => {
            v.push(
                Check::new(
                    0,
                    "Perdita ammessa",
                    format!("{} dB", num(s.budget_db, 1)),
                    "di solito 1–3 dB",
                    "buona pratica",
                    if s.budget_db <= 6.0 {
                        Status::Ok
                    } else {
                        Status::Warn
                    },
                )
                .note(
                    "Ogni 3 dB persi nel cavo dimezzano la potenza irradiata e peggiorano la \
                     cifra di rumore in ricezione: meglio avvicinare la radio all'antenna.",
                ),
            );
        }
    }
    // ---- 1: impedenza ----
    v.push(Check::new(
        1,
        "Impedenza del cavo",
        format!("{} Ω", num(c.z0, 0)),
        format!("= {} Ω di generatore e carico", num(s.app.z0(), 0)),
        match s.app {
            App::Radio => "radio e antenne: 50 Ω",
            App::Tv => "TV, satellite, video: 75 Ω",
            App::Ethernet => "coppie ritorte: 100 Ω (ISO/IEC 11801)",
        },
        Status::Ok,
    ));
    // ---- 2: cavo e perdite ----
    if s.app == App::Ethernet {
        let reach = s.speed.reach(c);
        v.push(
            Check::new(
                2,
                format!("Categoria per {}", s.speed.label()),
                c.name,
                match reach {
                    Some(r) => format!("ammessa fino a {} m", num(r, 0)),
                    None => "non ammessa".into(),
                },
                "IEEE 802.3an/bz, TIA TSB-155",
                match reach {
                    Some(r) if s.len <= r => Status::Ok,
                    _ => Status::Fail,
                },
            )
            .note("Serve una categoria più alta: Cat 6A per 10 Gbit/s su 100 m."),
        );
    } else if f > c.f_max {
        v.push(Check::new(
            2,
            "Frequenza del cavo",
            fq.clone(),
            format!("≤ {}", crate::freq(c.f_max)),
            c.source,
            Status::Fail,
        ));
    }
    let budget = s.budget();
    let loss = d.chosen.loss();
    v.push(
        Check::new(
            2,
            "Perdita della linea",
            format!(
                "{} dB ({} cavo + {} connettori)",
                num(loss, 2),
                num(d.chosen.loss_cable, 2),
                num(d.chosen.loss_conn, 2)
            ),
            format!("≤ {} dB a {}", num(budget, 1), fq),
            c.source,
            if loss <= budget * 0.85 {
                Status::Ok
            } else if loss <= budget {
                Status::Warn
            } else {
                Status::Fail
            },
        )
        .note(
            "Cavo più grosso (perde meno), tratto più corto, oppure la radio vicino \
             all'antenna e solo l'alimentazione o la rete nel cavo lungo.",
        ),
    );
    if s.app == App::Tv {
        v.push(
            Check::new(
                2,
                "Livello alla presa",
                format!("{} dBµV", num(d.out_dbuv, 1)),
                format!("≥ {} dBµV", num(s.min_dbuv, 0)),
                "CEI 100-7",
                if d.out_dbuv >= s.min_dbuv + 3.0 {
                    Status::Ok
                } else if d.out_dbuv >= s.min_dbuv {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note("Aggiungi un amplificatore da palo o un cavo a perdita più bassa."),
        );
    }
    // ---- 3: potenza e posa ----
    if s.app == App::Radio {
        match d.chosen.p_max {
            Some(p) => v.push(
                Check::new(
                    3,
                    "Potenza sopportata",
                    format!("{} W", num(s.power_w, 1)),
                    format!("≤ {} W a {}", num(p, 0), fq),
                    c.source,
                    if s.power_w <= p / 2.0 {
                        Status::Ok
                    } else if s.power_w <= p {
                        Status::Warn
                    } else {
                        Status::Fail
                    },
                )
                .note(
                    "La potenza massima del datasheet è a 40 °C e con carico adattato: con \
                     sole, cavo arrotolato o VSWR alto conviene stare sotto la metà.",
                ),
            ),
            None => v.push(Check::new(
                3,
                "Potenza sopportata",
                format!("{} W", num(s.power_w, 1)),
                "non dichiarata",
                c.source,
                Status::Warn,
            )),
        }
    }
    match d.chosen.connector {
        Some(k) => {
            v.push(
                Check::new(
                    3,
                    format!("Connettore {}", k.name),
                    format!("fino a {}", crate::freq(k.f_max)),
                    format!("cavo Ø {} mm", num(c.od_mm, 1)),
                    k.note,
                    if s.outdoor && !k.outdoor {
                        Status::Warn
                    } else {
                        Status::Ok
                    },
                )
                .note("All'aperto va protetto con nastro autoagglomerante e poi isolante."),
            );
        }
        None => v.push(Check::new(
            3,
            "Connettore",
            "nessuno adatto",
            format!("{} con cavo Ø {} mm", fq, num(c.od_mm, 1)),
            "",
            Status::Fail,
        )),
    }
    if s.outdoor {
        v.push(
            Check::new(
                3,
                "Guaina per l'esterno",
                if c.outdoor {
                    "PE o PVC anti UV"
                } else {
                    "PVC da interno"
                },
                "resistente a UV e acqua",
                c.build,
                if c.outdoor {
                    Status::Ok
                } else if s.app == App::Ethernet {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note(if s.app == App::Ethernet {
                "Usa la versione da esterno (guaina PE, gel antiumidità) della stessa categoria."
            } else {
                "Al sole il PVC da interno si crepa e l'acqua entra nello schermo: le perdite \
                 salgono in pochi mesi."
            }),
        );
    }
    // ---- 4: riflessioni ----
    if s.app != App::Ethernet {
        let rl_in = tline::return_loss(d.gamma_in.max(1e-9));
        v.push(
            Check::new(
                4,
                "VSWR del carico",
                num(s.load_vswr, 2),
                "≤ 1,5 buono · ≤ 2 accettabile",
                "datasheet dell'antenna",
                if s.load_vswr <= 1.5 {
                    Status::Ok
                } else if s.load_vswr <= 2.0 {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note(format!(
                "Si perde {} dB per disadattamento: accorda l'antenna o aggiungi una rete \
                 d'adattamento.",
                num(d.mismatch_db, 2)
            )),
        );
        v.push(
            Check::new(
                4,
                if s.app == App::Radio {
                    "VSWR visto dalla radio"
                } else {
                    "VSWR all'ingresso della linea"
                },
                format!("{} (RL {} dB)", num(d.vswr_in, 2), num(rl_in, 1)),
                "≤ 2",
                "protezione del PA",
                if d.vswr_in <= 2.0 {
                    Status::Ok
                } else if d.vswr_in <= 3.0 {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note(
                "Con VSWR alto il PA riduce la potenza o si danneggia. Attenzione: un cavo \
                 lungo migliora il VSWR misurato in basso, ma solo perché si mangia la \
                 riflessione.",
            ),
        );
    }
    v
}

/// Un esempio pronto.
pub struct Scenario {
    pub name: &'static str,
    pub specs: Specs,
}

pub fn scenarios() -> Vec<Scenario> {
    let base = Specs {
        app: App::Radio,
        f: 868e6,
        len: 15.0,
        budget_db: 3.0,
        power_w: 0.5,
        outdoor: true,
        load_vswr: 1.5,
        joints: 2,
        speed: Speed::G1,
        src_dbuv: 75.0,
        min_dbuv: 47.0,
        cable: None,
    };
    let s = |name, f: fn(&mut Specs)| {
        let mut sp = base.clone();
        f(&mut sp);
        Scenario { name, specs: sp }
    };
    vec![
        s("Gateway LoRa 868 MHz, antenna sul palo a 15 m", |_| {}),
        s("Radio Wi-Fi 5 GHz separata dall'antenna, 3 m", |s| {
            s.f = 5.5e9;
            s.len = 3.0;
            s.budget_db = 1.5;
            s.power_w = 0.5;
        }),
        s("Radioamatore VHF 144 MHz, 100 W, 30 m", |s| {
            s.f = 145e6;
            s.len = 30.0;
            s.power_w = 100.0;
            s.budget_db = 2.0;
            s.load_vswr = 1.3;
        }),
        s("Antenna Wi-Fi 2,4 GHz in casa, 10 m", |s| {
            s.f = 2.44e9;
            s.len = 10.0;
            s.outdoor = false;
            s.power_w = 0.1;
            s.load_vswr = 2.0;
        }),
        s("Antenna TV DVB-T2 sul tetto, 25 m", |s| {
            s.app = App::Tv;
            s.f = 690e6;
            s.len = 25.0;
            s.src_dbuv = 62.0;
            s.min_dbuv = 47.0;
            s.load_vswr = 1.5;
        }),
        s("Parabola: LNB → TV a 40 m (IF 2150 MHz)", |s| {
            s.app = App::Tv;
            s.f = 2150e6;
            s.len = 40.0;
            s.src_dbuv = 75.0;
            s.min_dbuv = 47.0;
        }),
        s("Ethernet 1 Gbit/s, 80 m in canalina", |s| {
            s.app = App::Ethernet;
            s.len = 80.0;
            s.outdoor = false;
        }),
        s("Ethernet 10 Gbit/s, 70 m", |s| {
            s.app = App::Ethernet;
            s.speed = Speed::G10;
            s.len = 70.0;
            s.outdoor = false;
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn design(n: usize) -> Design {
        evaluate(&scenarios()[n].specs).unwrap()
    }

    #[test]
    fn ogni_esempio_ha_un_progetto() {
        for sc in scenarios() {
            let d = evaluate(&sc.specs).unwrap();
            assert!(!d.checks.is_empty(), "{}", sc.name);
        }
    }

    #[test]
    fn lora_sceglie_un_cavo_da_esterno_che_basta() {
        let d = design(0);
        assert!(d.chosen.fits, "{:?}", d.chosen);
        assert!(d.chosen.cable.outdoor);
        assert!(d.chosen.loss() <= 3.0);
        assert_eq!(d.chosen.connector.unwrap().name, "N");
    }

    #[test]
    fn ethernet_10g_su_70m_vuole_cat6a() {
        let d = design(7);
        assert_eq!(d.chosen.cable.name, "Cat 6A U/FTP");
        let mut s = scenarios()[7].specs.clone();
        s.cable = CABLES.iter().position(|c| c.name == "Cat 6 U/UTP");
        let d = evaluate(&s).unwrap();
        assert!(d.checks.iter().any(|c| c.status == Status::Fail));
    }

    #[test]
    fn il_cavo_nasconde_la_riflessione() {
        let mut s = scenarios()[0].specs.clone();
        s.load_vswr = 3.0;
        s.cable = CABLES.iter().position(|c| c.name == "RG-58 C/U");
        let d = evaluate(&s).unwrap();
        assert!(d.vswr_in < 3.0 && d.vswr_in > 1.0);
    }

    #[test]
    fn tv_livello_alla_presa() {
        let d = design(4);
        assert!(d.out_dbuv < 62.0 && d.out_dbuv > 47.0);
    }
}
