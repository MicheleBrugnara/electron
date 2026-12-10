//! La procedura guidata per un collegamento in fibra ottica: dal bit rate e dalla
//! distanza al tipo di fibra (monomodale o multimodale), ai moduli SFP veri, al bilancio
//! di potenza e alla dispersione.

pub mod parts;
pub mod physics;
pub mod site;

use crate::{num, Check, Status, StepInfo};
use parts::{fiber, Fiber, Module, CONNECTOR_DESIGN_DB, CONNECTOR_TYPICAL_DB, MODULES};
use parts::{SPLICE_DESIGN_DB, SPLICE_TYPICAL_DB};

pub const STEPS: [StepInfo; 8] = [
    StepInfo {
        title: "Che cosa colleghi",
        subtitle: "velocità, distanza, connessioni e giunti",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Fibra",
        subtitle: "monomodale o multimodale, e quale",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Moduli",
        subtitle: "i ricetrasmettitori SFP che arrivano fin là",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Bilancio di potenza",
        subtitle: "trasmesso − perdite ≥ sensibilità + margine",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Dispersione",
        subtitle: "quanto si allargano gli impulsi",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Cavo e posa",
        subtitle: "da esterno, nel tubo, con le fibre di scorta",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Apparati e alimentazione",
        subtitle: "media converter, switch PoE, alimentatore",
        sheet: "fibra-ottica",
    },
    StepInfo {
        title: "Riepilogo",
        subtitle: "il collegamento completo e la distinta",
        sheet: "fibra-ottica",
    },
];

/// La velocità del collegamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    G1,
    G10,
    G25,
    G100,
}

impl Rate {
    pub const ALL: [Rate; 4] = [Rate::G1, Rate::G10, Rate::G25, Rate::G100];

    pub fn label(&self) -> &'static str {
        match self {
            Rate::G1 => "1 Gbit/s",
            Rate::G10 => "10 Gbit/s",
            Rate::G25 => "25 Gbit/s",
            Rate::G100 => "100 Gbit/s",
        }
    }

    /// Il bit rate di linea di una corsia (bit/s).
    pub fn lane_rate(&self) -> f64 {
        match self {
            Rate::G1 => 1.25e9,
            Rate::G10 => 10.3125e9,
            Rate::G25 | Rate::G100 => 25.78125e9,
        }
    }

    fn port_rate(&self) -> f64 {
        match self {
            Rate::G1 => 1.25e9,
            Rate::G10 => 10.3125e9,
            Rate::G25 => 25.78125e9,
            Rate::G100 => 103.125e9,
        }
    }
}

impl std::fmt::Display for Rate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Specs {
    pub rate: Rate,
    /// Lunghezza del percorso (m).
    pub distance: f64,
    /// Coppie di connettori lungo il percorso (pannelli di permutazione), esclusi i moduli.
    pub connectors: u32,
    /// Giunti a fusione.
    pub splices: u32,
    /// Margine di sistema per le monomodali (riparazioni, invecchiamento).
    pub margin_db: f64,
    /// C'è una sola fibra libera.
    pub single_fiber: bool,
    /// Fibra fissata dall'utente (id), o `None` per la scelta automatica.
    pub fiber: Option<&'static str>,
    /// Modulo fissato (indice nel catalogo).
    pub module: Option<usize>,
    /// La posa e il capo remoto.
    pub site: site::Site,
}

/// Una coppia fibra + modulo valutata.
#[derive(Debug, Clone, PartialEq)]
pub struct Option_ {
    pub fiber: &'static Fiber,
    pub module_index: usize,
    pub module: &'static Module,
    pub reach: f64,
    pub loss_fiber: f64,
    pub loss_conn: f64,
    pub loss_splice: f64,
    pub margin: f64,
    pub required_margin: f64,
    /// Dispersione accumulata (ps/nm) e quella tollerata, per le monomodali.
    pub dispersion: f64,
    pub dispersion_max: f64,
    /// Allargamento modale RMS (ps) e quello ammesso (T/4), per le multimodali.
    pub modal_ps: f64,
    pub modal_max_ps: f64,
    /// Potenza in ricezione con il trasmettitore più forte e le perdite tipiche (dBm).
    pub rx_hot: f64,
    pub cost: f64,
    pub fits: bool,
    pub why_not: String,
}

impl Option_ {
    pub fn loss(&self) -> f64 {
        self.loss_fiber + self.loss_conn + self.loss_splice
    }

    /// L'attenuatore che serve per non saturare il ricevitore (dB), arrotondato ai valori
    /// in commercio (5, 10, 15 dB).
    pub fn attenuator(&self) -> Option<f64> {
        let over = self.rx_hot - self.module.rx.1;
        (over > 0.0).then(|| ((over / 5.0).ceil() * 5.0).max(5.0))
    }
}

/// Le opzioni ordinate per costo e quella scelta.
#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub options: Vec<Option_>,
    pub chosen: Option_,
    pub cable: site::CablePlan,
    pub plan: site::SitePlan,
    pub checks: Vec<Check>,
}

impl Design {
    pub fn status(&self) -> Vec<Status> {
        crate::step_status(STEPS.len(), &self.checks)
    }
}

/// La dispersione cromatica accumulata tollerata da un ricevitore NRZ senza
/// compensazione: circa 10⁵/B² ps/nm con B in Gbit/s (1000 ps/nm a 10G).
pub fn dispersion_tolerance(lane_rate: f64) -> f64 {
    let b = lane_rate / 1e9;
    1e5 / (b * b)
}

fn evaluate_option(s: &Specs, f: &'static Fiber, i: usize) -> Option<Option_> {
    let m = &MODULES[i];
    if (m.rate - s.rate.port_rate()).abs() > 1e6 {
        return None;
    }
    let reach = m.reach_on(f.id)?;
    if s.single_fiber && m.fibers != 1 {
        return None;
    }
    let km = s.distance / 1000.0;
    let alpha = f.cabled_at(m.lambda_nm);
    let loss_fiber = alpha * km;
    let loss_conn = s.connectors as f64 * CONNECTOR_DESIGN_DB;
    let loss_splice = s.splices as f64 * SPLICE_DESIGN_DB;
    let total = loss_fiber + loss_conn + loss_splice;
    let required_margin = if f.single_mode { s.margin_db } else { 0.0 };
    let margin = m.budget() - total;
    let typical = loss_fiber * 0.8
        + s.connectors as f64 * CONNECTOR_TYPICAL_DB
        + s.splices as f64 * SPLICE_TYPICAL_DB;
    let rx_hot = m.tx.1 - typical;
    let (dispersion, dispersion_max) = if f.single_mode {
        let d = physics::chromatic_dispersion(m.lambda_nm, 1312.0, 0.092).abs();
        (d * km, dispersion_tolerance(s.rate.lane_rate()))
    } else {
        (0.0, 0.0)
    };
    let (modal_ps, modal_max_ps) = if f.single_mode {
        (0.0, 0.0)
    } else {
        (
            physics::modal_spread_ps(f.emb_850, km),
            0.25 / s.rate.lane_rate() * 1e12,
        )
    };
    let mut why = Vec::new();
    if s.distance > reach {
        why.push(format!("arriva a {}", crate::distance(reach)));
    }
    if margin < required_margin {
        why.push(format!("margine {} dB", num(margin, 1)));
    }
    if f.single_mode && dispersion > dispersion_max {
        why.push("troppa dispersione".into());
    }
    let cost = 2.0 * m.eur + f.eur_m * s.distance;
    Some(Option_ {
        fiber: f,
        module_index: i,
        module: m,
        reach,
        loss_fiber,
        loss_conn,
        loss_splice,
        margin,
        required_margin,
        dispersion,
        dispersion_max,
        modal_ps,
        modal_max_ps,
        rx_hot,
        cost,
        fits: why.is_empty(),
        why_not: why.join(", "),
    })
}

pub fn evaluate(s: &Specs) -> Option<Design> {
    let fibers: Vec<&'static Fiber> = match s.fiber {
        Some(id) => vec![fiber(id)],
        None => ["OM3", "OM4", "OS2"].iter().map(|id| fiber(id)).collect(),
    };
    let mut options: Vec<Option_> = fibers
        .iter()
        .flat_map(|f| (0..MODULES.len()).filter_map(move |i| evaluate_option(s, f, i)))
        .collect();
    if options.is_empty() {
        return None;
    }
    options.sort_by(|a, b| {
        (!a.fits, a.cost)
            .partial_cmp(&(!b.fits, b.cost))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let chosen = match s
        .module
        .and_then(|i| options.iter().find(|o| o.module_index == i))
    {
        Some(o) => o.clone(),
        None => {
            if options.iter().any(|o| o.fits) {
                options[0].clone()
            } else {
                // Nessuna va: la più vicina (portata più lunga, poi margine migliore).
                options
                    .iter()
                    .max_by(|a, b| {
                        (a.reach.min(s.distance), a.margin)
                            .partial_cmp(&(b.reach.min(s.distance), b.margin))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .cloned()?
            }
        }
    };
    let cable = site::plan_cable(&s.site, chosen.fiber, chosen.module.fibers, s.distance);
    let plan = site::plan_site(&s.site, s.rate);
    let mut d = Design {
        options,
        chosen,
        cable,
        plan,
        checks: Vec::new(),
    };
    d.checks = checks(s, &d);
    Some(d)
}

fn checks(s: &Specs, d: &Design) -> Vec<Check> {
    let o = &d.chosen;
    let f = o.fiber;
    let m = o.module;
    let mut v = Vec::new();
    // ---- 0 ----
    v.push(
        Check::new(
            0,
            "Distanza",
            crate::distance(s.distance),
            if s.distance <= 100.0 {
                "≤ 100 m: basterebbe anche il rame"
            } else {
                "> 100 m: oltre il limite del rame"
            },
            "IEEE 802.3",
            Status::Ok,
        )
        .note(""),
    );
    // ---- 1 ----
    v.push(
        Check::new(
            1,
            format!("Fibra {}", f.id),
            if f.single_mode {
                "monomodale"
            } else {
                "multimodale"
            },
            format!("nucleo {} µm, guaina {}", num(f.core_um, 1), f.jacket),
            f.source,
            if !f.single_mode && s.distance > 300.0 {
                Status::Warn
            } else {
                Status::Ok
            },
        )
        .note(
            "Oltre qualche centinaio di metri la multimodale è al limite: se posi un cavo nuovo \
             tra edifici conviene la monomodale, che regge qualsiasi velocità futura.",
        ),
    );
    // ---- 2 ----
    v.push(
        Check::new(
            2,
            format!("Portata di {}", m.pn),
            crate::distance(s.distance),
            format!("≤ {} su {}", crate::distance(o.reach), f.id),
            "datasheet Cisco, IEEE 802.3",
            if s.distance <= o.reach {
                Status::Ok
            } else {
                Status::Fail
            },
        )
        .note("Serve un modulo a portata più lunga (LR → ER → ZR) o una fibra migliore."),
    );
    if s.single_fiber {
        v.push(Check::new(
            2,
            "Una sola fibra",
            format!("{} fibre usate", m.fibers),
            "1 (BiDi)",
            "",
            if m.fibers == 1 {
                Status::Ok
            } else {
                Status::Fail
            },
        ));
    }
    // ---- 3 ----
    v.push(
        Check::new(
            3,
            "Margine del bilancio",
            format!(
                "{} dB ({} disponibili − {} di perdite)",
                num(o.margin, 1),
                num(m.budget(), 1),
                num(o.loss(), 1)
            ),
            format!("≥ {} dB", num(o.required_margin, 1)),
            if f.single_mode {
                "buona pratica: 3 dB per riparazioni e invecchiamento"
            } else {
                "IEEE 802.3: il bilancio delle multimodali include già le penalità"
            },
            if o.margin >= o.required_margin + 1.0 || (!f.single_mode && o.margin >= 0.5) {
                Status::Ok
            } else if o.margin >= o.required_margin {
                Status::Warn
            } else {
                Status::Fail
            },
        )
        .note(
            "Meno connessioni (un pannello in meno, giunti a fusione invece dei connettori) o \
             un modulo con più potenza.",
        ),
    );
    match o.attenuator() {
        Some(a) => v.push(
            Check::new(
                3,
                "Saturazione del ricevitore",
                format!("fino a {} dBm in arrivo", num(o.rx_hot, 1)),
                format!("≤ {} dBm", num(m.rx.1, 1)),
                "datasheet del modulo",
                Status::Warn,
            )
            .note(format!(
                "Il collegamento è troppo corto per questo modulo: metti un attenuatore LC da \
                 {} dB in ricezione.",
                num(a, 0)
            )),
        ),
        None => v.push(Check::new(
            3,
            "Saturazione del ricevitore",
            format!("fino a {} dBm in arrivo", num(o.rx_hot, 1)),
            format!("≤ {} dBm", num(m.rx.1, 1)),
            "datasheet del modulo",
            Status::Ok,
        )),
    }
    // ---- 4 ----
    if f.single_mode {
        v.push(
            Check::new(
                4,
                "Dispersione cromatica accumulata",
                format!("{} ps/nm", num(o.dispersion, 0)),
                format!(
                    "≤ {} ps/nm a {}",
                    num(o.dispersion_max, 0),
                    crate::rate(s.rate.lane_rate())
                ),
                "stima NRZ senza compensazione (≈ 10⁵/B²)",
                if o.dispersion <= o.dispersion_max * 0.7 {
                    Status::Ok
                } else if o.dispersion <= o.dispersion_max {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note(
                "A 1310 nm la G.652 non ha quasi dispersione: per i 25G si resta lì anche sulle \
                 lunghe distanze.",
            ),
        );
    } else {
        v.push(
            Check::new(
                4,
                "Dispersione modale",
                format!("σ ≈ {} ps", num(o.modal_ps, 0)),
                format!("≤ {} ps (T/4)", num(o.modal_max_ps, 0)),
                "banda modale efficace EMB, TIA-492AAAD",
                if s.distance <= o.reach {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note(
                "La portata IEEE della multimodale è decisa proprio dalla dispersione modale: \
                 oltre, gli impulsi si sovrappongono.",
            ),
        );
    }
    // ---- 5, 6 ----
    v.extend(site::cable_checks(5, &s.site, &d.cable, s.distance));
    v.extend(site::site_checks(6, &s.site, &d.plan, s.rate));
    v
}

pub struct Scenario {
    pub name: &'static str,
    pub specs: Specs,
}

pub fn scenarios() -> Vec<Scenario> {
    let base = Specs {
        rate: Rate::G10,
        distance: 150.0,
        connectors: 2,
        splices: 0,
        margin_db: 3.0,
        single_fiber: false,
        fiber: None,
        module: None,
        site: site::Site::indoor(),
    };
    let s = |name, f: fn(&mut Specs)| {
        let mut sp = base.clone();
        f(&mut sp);
        Scenario { name, specs: sp }
    };
    vec![
        s("Dorsale tra piani, 10 Gbit/s, 150 m", |_| {}),
        s("Armadi di un data center, 25 Gbit/s, 60 m", |s| {
            s.rate = Rate::G25;
            s.distance = 60.0;
        }),
        s("Tra due capannoni, 10 Gbit/s, 600 m", |s| {
            s.distance = 600.0;
            s.splices = 2;
        }),
        s("Campus universitario, 1 Gbit/s, 2 km", |s| {
            s.rate = Rate::G1;
            s.distance = 2000.0;
            s.splices = 2;
        }),
        s("Comune ↔ ripetitore in montagna, 1 Gbit/s, 25 km", |s| {
            s.rate = Rate::G1;
            s.distance = 25_000.0;
            s.splices = 8;
        }),
        s("Collegamento geografico, 10 Gbit/s, 35 km", |s| {
            s.distance = 35_000.0;
            s.splices = 10;
        }),
        s("Una sola fibra libera, 1 Gbit/s, 8 km", |s| {
            s.rate = Rate::G1;
            s.distance = 8000.0;
            s.splices = 4;
            s.single_fiber = true;
        }),
        s("Data center, 100 Gbit/s, 500 m", |s| {
            s.rate = Rate::G100;
            s.distance = 500.0;
        }),
        s(
            "Cancello del maso: telecamera e videocitofono, 500 m",
            |s| {
                s.rate = Rate::G1;
                s.distance = 500.0;
                s.splices = 2;
                s.site = site::Site {
                    laying: site::Laying::PowerConduit,
                    conduit_mm: 52.0,
                    other_cable_mm: 20.0,
                    cameras: 1,
                    ptz: 0,
                    intercoms: 1,
                    access_points: 0,
                    t_min: -20.0,
                };
            },
        ),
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
            assert!(d.chosen.fits, "{}: {}", sc.name, d.chosen.why_not);
        }
    }

    #[test]
    fn dorsale_corta_anche_in_multimodale() {
        let d = design(0);
        assert!(d
            .options
            .iter()
            .any(|o| o.fits && o.module.pn == "SFP-10G-SR" && o.fiber.id == "OM3"));
        let d = design(1);
        assert!(!d.chosen.fiber.single_mode, "{}", d.chosen.module.pn);
    }

    #[test]
    fn lunga_distanza_in_monomodale() {
        let d = design(5);
        assert!(d.chosen.fiber.single_mode);
        assert!(d.chosen.module.pn.starts_with("SFP-10G-") && d.chosen.module.lambda_nm == 1550.0);
        let d = design(2);
        assert!(d.chosen.fiber.single_mode, "{}", d.chosen.module.pn);
    }

    #[test]
    fn bidi_su_una_fibra() {
        let d = design(6);
        assert_eq!(d.chosen.module.fibers, 1);
    }

    #[test]
    fn attenuatore_sui_collegamenti_corti() {
        let mut s = scenarios()[0].specs.clone();
        s.module = MODULES.iter().position(|m| m.pn == "SFP-10G-ZR");
        s.fiber = Some("OS2");
        s.distance = 2000.0;
        let d = evaluate(&s).unwrap();
        assert!(d.chosen.attenuator().is_some());
    }

    #[test]
    fn cancello_del_maso() {
        let d = design(8);
        assert!(d.chosen.fiber.single_mode);
        assert_eq!(d.chosen.module.pn, "GLC-LH-SMD");
        assert!(d.chosen.attenuator().is_none());
        assert!(d.cable.cable.dielectric);
        assert_eq!(d.cable.fibers, 8);
        assert_eq!(d.plan.far.name, "D-Link DIS-100G-06P");
        assert!(d.checks.iter().all(|c| c.status == Status::Ok));
    }

    #[test]
    fn i_25g_restano_a_1310() {
        assert!((dispersion_tolerance(25.78125e9) - 150.0).abs() < 5.0);
        let d = design(1);
        assert_eq!(d.chosen.module.pn, "SFP-25G-SR-S");
    }
}
