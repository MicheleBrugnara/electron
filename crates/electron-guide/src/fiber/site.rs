//! Il collegamento sul campo: il cavo da esterno e la posa (anche nello stesso tubo della
//! linea elettrica), il numero di fibre con la scorta, e gli apparati ai due capi con il
//! PoE e l'alimentazione lato remoto (telecamere, videocitofono, access point al
//! cancello).
//!
//! Prezzi e dati sono indicativi (listini e datasheet 2026), utili per confrontare.

use crate::{num, Check, Status};

use super::parts::Fiber;
use super::Rate;

/// Come si posa il cavo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Laying {
    /// In canalina o passerella dentro un edificio.
    Indoor,
    /// In un tubo interrato tutto per la fibra.
    Conduit,
    /// Nel tubo interrato dove c'è già un cavo di energia.
    PowerConduit,
    /// Direttamente nel terreno, senza tubo.
    Buried,
    /// Aereo tra pali.
    Aerial,
}

impl Laying {
    pub const ALL: [Laying; 5] = [
        Laying::Indoor,
        Laying::Conduit,
        Laying::PowerConduit,
        Laying::Buried,
        Laying::Aerial,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Laying::Indoor => "Dentro l'edificio (canalina)",
            Laying::Conduit => "In un tubo interrato tutto suo",
            Laying::PowerConduit => "Nel tubo della linea elettrica",
            Laying::Buried => "Interrato direttamente, senza tubo",
            Laying::Aerial => "Aereo, tra pali",
        }
    }

    fn in_conduit(&self) -> bool {
        matches!(self, Laying::Conduit | Laying::PowerConduit)
    }
}

impl std::fmt::Display for Laying {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Un tipo di cavo ottico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cable {
    pub name: &'static str,
    pub construction: &'static str,
    pub layings: &'static [Laying],
    /// Senza parti metalliche: niente messa a terra, niente tensioni indotte.
    pub dielectric: bool,
    pub diameter_mm: f64,
    /// Massimo tiro in posa (N).
    pub max_pull_n: f64,
    /// Classe di reazione al fuoco (CPR, EN 50575).
    pub cpr: &'static str,
    /// Prezzo indicativo della versione OS2 da 4 fibre (€/m) e di ogni fibra in più.
    pub eur_m: f64,
    pub eur_fiber_m: f64,
    pub example: &'static str,
}

pub const CABLES: &[Cable] = &[
    Cable {
        name: "Da interno, tight buffer LSZH",
        construction: "fibre con rivestimento stretto da 900 µm, filati aramidici, guaina \
                       LSZH",
        layings: &[Laying::Indoor],
        dielectric: true,
        diameter_mm: 5.5,
        max_pull_n: 600.0,
        cpr: "Cca",
        eur_m: 0.7,
        eur_fiber_m: 0.06,
        example: "cavo distribution 4 fibre OS2 LSZH",
    },
    Cable {
        name: "Esterno/interno, loose tube antiroditore LSZH",
        construction: "tubetto con gel, filati di vetro antiroditore, guaina LSZH",
        layings: &[Laying::Indoor, Laying::Conduit, Laying::PowerConduit],
        dielectric: true,
        diameter_mm: 7.0,
        max_pull_n: 1500.0,
        cpr: "B2ca",
        eur_m: 1.6,
        eur_fiber_m: 0.08,
        example: "Link, 4 fibre loose OS2 antiroditore LSZH B2ca",
    },
    Cable {
        name: "Esterno, loose tube dielettrico antiroditore",
        construction: "tubetto con gel, filati di vetro antiroditore, guaina PE nera",
        layings: &[Laying::Conduit, Laying::PowerConduit],
        dielectric: true,
        diameter_mm: 7.5,
        max_pull_n: 1500.0,
        cpr: "Fca (solo esterno)",
        eur_m: 1.2,
        eur_fiber_m: 0.06,
        example: "Link LKFIB4OS2OD, esterno dielettrico OS2 antiroditore",
    },
    Cable {
        name: "Esterno armato, nastro d'acciaio corrugato",
        construction: "tubetto con gel, nastro d'acciaio corrugato, doppia guaina PE",
        layings: &[Laying::Conduit, Laying::Buried],
        dielectric: false,
        diameter_mm: 10.0,
        max_pull_n: 2700.0,
        cpr: "Fca (solo esterno)",
        eur_m: 1.9,
        eur_fiber_m: 0.08,
        example: "cavo armato per interramento diretto, 4 fibre OS2",
    },
    Cable {
        name: "Aereo autoportante ADSS",
        construction: "tubetto con gel, elemento di tiro in aramide, guaina PE anti-UV",
        layings: &[Laying::Aerial],
        dielectric: true,
        diameter_mm: 8.0,
        max_pull_n: 2000.0,
        cpr: "Fca (solo esterno)",
        eur_m: 1.4,
        eur_fiber_m: 0.06,
        example: "mini ADSS per campate fino a 80 m",
    },
];

/// Un servizio da alimentare e collegare al capo remoto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Service {
    pub name: &'static str,
    /// Potenza riservata dallo switch secondo la classe PoE (W alla porta).
    pub class_w: f64,
    /// Consumo tipico (W), con il riscaldatore o gli IR accesi di notte.
    pub typ_w: f64,
    /// Banda tipica (Mbit/s).
    pub mbps: f64,
    pub example: &'static str,
}

pub const CAMERA: Service = Service {
    name: "Telecamera IP fissa con IR",
    class_w: 15.4,
    typ_w: 7.0,
    mbps: 6.0,
    example: "4 MP, H.265, PoE 802.3af classe 0",
};
pub const PTZ: Service = Service {
    name: "Telecamera PTZ con IR",
    class_w: 30.0,
    typ_w: 20.0,
    mbps: 8.0,
    example: "4 MP, zoom 25×, PoE+ 802.3at classe 4",
};
pub const INTERCOM: Service = Service {
    name: "Videocitofono IP (posto esterno)",
    class_w: 15.4,
    typ_w: 6.0,
    mbps: 4.0,
    example: "SIP, PoE 802.3af classe 3",
};
pub const ACCESS_POINT: Service = Service {
    name: "Access point Wi-Fi da esterno",
    class_w: 30.0,
    typ_w: 12.0,
    mbps: 100.0,
    example: "Wi-Fi 6, IP67, PoE+ 802.3at",
};

/// Un apparato a un capo del collegamento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Device {
    pub name: &'static str,
    pub kind: &'static str,
    pub sfp: u32,
    pub rj45: u32,
    pub poe_ports: u32,
    pub poe_budget_w: f64,
    /// Consumo proprio (W).
    pub own_w: f64,
    /// Temperatura di funzionamento (°C).
    pub t_min: f64,
    pub t_max: f64,
    pub sfp_rates: &'static str,
    pub supply: &'static str,
    pub mounting: &'static str,
    pub eur: f64,
}

pub const MEDIA_CONVERTER: Device = Device {
    name: "TP-Link MC220L",
    kind: "media converter",
    sfp: 1,
    rj45: 1,
    poe_ports: 0,
    poe_budget_w: 0.0,
    own_w: 3.0,
    t_min: 0.0,
    t_max: 40.0,
    sfp_rates: "1 Gbit/s",
    supply: "alimentatore 9 V incluso",
    mounting: "da tavolo, al chiuso",
    eur: 30.0,
};
pub const INDUSTRIAL_POE: Device = Device {
    name: "D-Link DIS-100G-06P",
    kind: "switch industriale PoE+",
    sfp: 2,
    rj45: 4,
    poe_ports: 4,
    poe_budget_w: 120.0,
    own_w: 10.0,
    t_min: -40.0,
    t_max: 75.0,
    sfp_rates: "1 Gbit/s",
    supply: "48–55 V DC, doppio ingresso",
    mounting: "barra DIN, IP40",
    eur: 230.0,
};
pub const RACK_SWITCH: Device = Device {
    name: "Switch con porte SFP",
    kind: "switch di rete",
    sfp: 2,
    rj45: 24,
    poe_ports: 0,
    poe_budget_w: 0.0,
    own_w: 20.0,
    t_min: 0.0,
    t_max: 45.0,
    sfp_rates: "secondo il modello",
    supply: "230 V",
    mounting: "armadio rack",
    eur: 0.0,
};

/// Alimentatore da barra DIN a 48 V (regolabile 48–55 V).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Psu {
    pub name: &'static str,
    pub watt: f64,
    pub t_min: f64,
    pub eur: f64,
}

pub const PSUS: &[Psu] = &[
    Psu {
        name: "Mean Well NDR-75-48",
        watt: 75.0,
        t_min: -20.0,
        eur: 30.0,
    },
    Psu {
        name: "Mean Well NDR-120-48",
        watt: 120.0,
        t_min: -20.0,
        eur: 40.0,
    },
    Psu {
        name: "Mean Well NDR-240-48",
        watt: 240.0,
        t_min: -20.0,
        eur: 70.0,
    },
];

/// Che cosa c'è al capo remoto e in che condizioni.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub laying: Laying,
    /// Diametro interno del tubo (mm), 0 se non c'è.
    pub conduit_mm: f64,
    /// Diametro del cavo già presente nel tubo (mm), 0 se nessuno.
    pub other_cable_mm: f64,
    pub cameras: u32,
    pub ptz: u32,
    pub intercoms: u32,
    pub access_points: u32,
    /// Temperatura minima al capo remoto (°C).
    pub t_min: f64,
}

impl Site {
    /// Un armadio in un altro edificio: niente servizi da alimentare.
    pub fn indoor() -> Site {
        Site {
            laying: Laying::Indoor,
            conduit_mm: 0.0,
            other_cable_mm: 0.0,
            cameras: 0,
            ptz: 0,
            intercoms: 0,
            access_points: 0,
            t_min: 10.0,
        }
    }

    pub fn services(&self) -> Vec<(Service, u32)> {
        [
            (CAMERA, self.cameras),
            (PTZ, self.ptz),
            (INTERCOM, self.intercoms),
            (ACCESS_POINT, self.access_points),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect()
    }

    pub fn poe_devices(&self) -> u32 {
        self.cameras + self.ptz + self.intercoms + self.access_points
    }
}

/// Il cavo scelto.
#[derive(Debug, Clone, PartialEq)]
pub struct CablePlan {
    pub cable: &'static Cable,
    pub fibers: u32,
    pub used: u32,
    pub eur_m: f64,
    /// Diametro interno minimo del tubo (mm).
    pub conduit_min_mm: f64,
    /// Occupazione della sezione del tubo (0–1), se c'è il tubo.
    pub fill: Option<f64>,
    /// Tratte di tiro con un pozzetto ogni 150 m al massimo.
    pub pulls: u32,
}

/// Il numero di fibre consigliato: almeno tre volte quelle usate (una coppia di scorta
/// per i guasti e una per un servizio futuro), arrotondato ai tagli in commercio.
pub fn fiber_count(used: u32) -> u32 {
    let want = (3 * used).max(4);
    [4, 8, 12, 24, 48, 96]
        .into_iter()
        .find(|n| *n >= want)
        .unwrap_or(96)
}

pub fn plan_cable(site: &Site, fiber: &Fiber, used: u32, distance: f64) -> CablePlan {
    let fibers = fiber_count(used);
    // Il prezzo del catalogo è per la OS2: le multimodali costano un po' di più.
    let scale = fiber.eur_m / 0.9;
    let price = |c: &Cable| c.eur_m * scale + c.eur_fiber_m * (fibers as f64 - 4.0);
    let cable = CABLES
        .iter()
        .filter(|c| c.layings.contains(&site.laying))
        .filter(|c| site.laying != Laying::PowerConduit || c.dielectric)
        .min_by(|a, b| price(a).total_cmp(&price(b)))
        .unwrap_or(&CABLES[0]);
    let bundle = cable.diameter_mm + site.other_cable_mm.max(0.0);
    let conduit_min_mm = 1.3 * bundle;
    let fill = (site.laying.in_conduit() && site.conduit_mm > 0.0).then(|| {
        (cable.diameter_mm.powi(2) + site.other_cable_mm.powi(2)) / site.conduit_mm.powi(2)
    });
    let pulls = if site.laying.in_conduit() {
        (distance / 150.0).ceil().max(1.0) as u32
    } else {
        1
    };
    CablePlan {
        cable,
        fibers,
        used,
        eur_m: price(cable),
        conduit_min_mm,
        fill,
        pulls,
    }
}

/// Gli apparati e l'alimentazione.
#[derive(Debug, Clone, PartialEq)]
pub struct SitePlan {
    pub near: Device,
    pub far: Device,
    pub psu: Option<Psu>,
    /// Potenza PoE riservata (per classe) e tipica (W).
    pub poe_class_w: f64,
    pub poe_typ_w: f64,
    pub mbps: f64,
    /// Potenza presa dalla rete al capo remoto: tipica e massima (W).
    pub mains_typ_w: f64,
    pub mains_max_w: f64,
}

impl SitePlan {
    pub fn eur(&self) -> f64 {
        self.near.eur + self.far.eur + self.psu.map_or(0.0, |p| p.eur)
    }
}

pub fn plan_site(site: &Site, rate: Rate) -> SitePlan {
    let services = site.services();
    let remote = !services.is_empty() || site.t_min < 0.0;
    let (near, far) = if remote {
        let near = if rate == Rate::G1 {
            MEDIA_CONVERTER
        } else {
            RACK_SWITCH
        };
        (near, INDUSTRIAL_POE)
    } else {
        (RACK_SWITCH, RACK_SWITCH)
    };
    let poe_class_w: f64 = services.iter().map(|(s, n)| s.class_w * *n as f64).sum();
    let poe_typ_w: f64 = services.iter().map(|(s, n)| s.typ_w * *n as f64).sum();
    let mbps = services.iter().map(|(s, n)| s.mbps * *n as f64).sum();
    let psu = remote.then(|| {
        let need = poe_class_w + far.own_w;
        *PSUS
            .iter()
            .find(|p| p.watt >= need)
            .unwrap_or(&PSUS[PSUS.len() - 1])
    });
    // Alimentatore con rendimento intorno al 90 %.
    let mains = |w: f64| if psu.is_some() { w / 0.9 } else { 0.0 };
    SitePlan {
        near,
        far,
        psu,
        poe_class_w,
        poe_typ_w,
        mbps,
        mains_typ_w: mains(poe_typ_w + far.own_w),
        mains_max_w: mains(poe_class_w + far.own_w),
    }
}

pub fn cable_checks(step: usize, site: &Site, c: &CablePlan, distance: f64) -> Vec<Check> {
    let mut v = Vec::new();
    let k = c.cable;
    v.push(
        Check::new(
            step,
            "Cavo",
            k.name,
            site.laying.label(),
            "datasheet del produttore",
            if k.layings.contains(&site.laying) {
                Status::Ok
            } else {
                Status::Fail
            },
        )
        .note(format!(
            "{}; Ø {} mm, tiro massimo {} N, CPR {}.",
            k.construction,
            num(k.diameter_mm, 1),
            num(k.max_pull_n, 0),
            k.cpr
        )),
    );
    v.push(
        Check::new(
            step,
            "Numero di fibre",
            format!("{} fibre", c.fibers),
            format!("≥ 3 × {} usate", c.used),
            "buona pratica: scorte per guasti e servizi futuri",
            Status::Ok,
        )
        .note(format!(
            "Ne usi {}; le altre {} costano pochi centesimi al metro e ti evitano un secondo \
             scavo.",
            c.used,
            c.fibers - c.used
        )),
    );
    if site.laying == Laying::PowerConduit {
        v.push(
            Check::new(
                step,
                "Insieme al cavo di energia",
                if k.dielectric {
                    "cavo dielettrico"
                } else {
                    "cavo con parti metalliche"
                },
                "nessuna parte metallica",
                "CEI 64-8: la separazione riguarda i circuiti elettrici",
                if k.dielectric {
                    Status::Ok
                } else {
                    Status::Fail
                },
            )
            .note(
                "Un cavo ottico senza metallo non porta tensioni né correnti indotte e non va \
                 messo a terra: può stare nel tubo della linea. Con l'armatura in acciaio no.",
            ),
        );
    }
    if site.laying.in_conduit() && site.conduit_mm > 0.0 {
        let ok = site.conduit_mm >= c.conduit_min_mm;
        v.push(
            Check::new(
                step,
                "Diametro del tubo",
                format!("Ø interno {} mm", num(site.conduit_mm, 0)),
                format!("≥ {} mm (1,3 × fascio)", num(c.conduit_min_mm, 0)),
                "CEI 64-8: tubo ≥ 1,3 volte il cerchio che racchiude i cavi",
                if ok { Status::Ok } else { Status::Fail },
            )
            .note(
                "Con il tubo troppo pieno il cavo si incastra in tiro: serve un tubo a parte \
                 o un diametro più grande.",
            ),
        );
    }
    if site.laying.in_conduit() {
        v.push(
            Check::new(
                step,
                "Tiro",
                format!("{} tratte", c.pulls),
                "≤ 150 m per tratta",
                "buona pratica di posa",
                Status::Ok,
            )
            .note(format!(
                "Su {} tira da un pozzetto intermedio ogni 150 m al massimo (e alle curve \
                 strette), con la sonda e senza superare {} N; raggio di curvatura in posa \
                 almeno {} mm (20 × Ø).",
                crate::distance(distance),
                num(k.max_pull_n, 0),
                num(20.0 * k.diameter_mm, 0)
            )),
        );
    }
    if site.laying == Laying::Buried && k.dielectric {
        v.push(Check::new(
            step,
            "Interramento diretto",
            "cavo senza armatura",
            "armato o in tubo",
            "",
            Status::Fail,
        ));
    }
    v
}

pub fn site_checks(step: usize, site: &Site, p: &SitePlan, rate: Rate) -> Vec<Check> {
    let mut v = Vec::new();
    let far = &p.far;
    v.push(
        Check::new(
            step,
            format!("Temperatura al capo remoto ({})", far.name),
            format!("fino a {} °C", num(site.t_min, 0)),
            format!("da {} a {} °C", num(far.t_min, 0), num(far.t_max, 0)),
            "datasheet dell'apparato",
            if site.t_min >= far.t_min {
                Status::Ok
            } else {
                Status::Fail
            },
        )
        .note(
            "Un media converter da ufficio lavora da 0 a 40 °C: in un quadretto all'aperto \
             d'inverno si ferma. Fuori serve un apparato industriale.",
        ),
    );
    if site.poe_devices() > 0 {
        v.push(Check::new(
            step,
            "Porte PoE",
            format!("{} apparati", site.poe_devices()),
            format!("≤ {} porte", far.poe_ports),
            "datasheet dello switch",
            if site.poe_devices() <= far.poe_ports {
                Status::Ok
            } else {
                Status::Fail
            },
        ));
        v.push(
            Check::new(
                step,
                "Budget PoE",
                format!(
                    "{} W riservati per classe ({} tipici)",
                    num(p.poe_class_w, 1),
                    num(p.poe_typ_w, 0)
                ),
                format!("≤ {} W", num(far.poe_budget_w, 0)),
                "IEEE 802.3af/at: 15,4 W per classe 0–3, 30 W per la classe 4",
                if p.poe_class_w <= far.poe_budget_w {
                    Status::Ok
                } else if p.poe_typ_w <= far.poe_budget_w {
                    Status::Warn
                } else {
                    Status::Fail
                },
            )
            .note(
                "Lo switch riserva la potenza della classe dichiarata, non quella consumata: \
                 conta la somma delle classi.",
            ),
        );
        if let Some(psu) = p.psu {
            let need = p.poe_class_w + far.own_w;
            v.push(
                Check::new(
                    step,
                    format!("Alimentatore {}", psu.name),
                    format!("{} W necessari", num(need, 0)),
                    format!("≤ {} W", num(psu.watt, 0)),
                    "datasheet Mean Well",
                    if need <= psu.watt {
                        Status::Ok
                    } else {
                        Status::Fail
                    },
                )
                .note(
                    "Regola l'uscita a 53–54 V con il trimmer: il PoE+ chiede almeno 50 V \
                     alla porta.",
                ),
            );
            v.push(
                Check::new(
                    step,
                    "Temperatura dell'alimentatore",
                    format!("fino a {} °C", num(site.t_min, 0)),
                    format!("≥ {} °C", num(psu.t_min, 0)),
                    "datasheet Mean Well",
                    if site.t_min >= psu.t_min {
                        Status::Ok
                    } else {
                        Status::Warn
                    },
                )
                .note(
                    "Sotto i −20 °C mettilo in un quadro coibentato: gli apparati accesi \
                     scaldano l'interno di qualche grado.",
                ),
            );
        }
    }
    if p.mbps > 0.0 {
        let cap = if rate == Rate::G1 { 1000.0 } else { 10_000.0 };
        v.push(
            Check::new(
                step,
                "Banda",
                format!("≈ {} Mbit/s", num(p.mbps, 0)),
                format!("≤ {} Mbit/s (metà del collegamento)", num(cap / 2.0, 0)),
                "stima con i flussi tipici",
                if p.mbps <= cap / 2.0 {
                    Status::Ok
                } else {
                    Status::Warn
                },
            )
            .note(
                "La fibra non è mai il collo di bottiglia: lo è semmai la connessione a internet.",
            ),
        );
    }
    if rate != Rate::G1 && site.poe_devices() > 0 {
        v.push(
            Check::new(
                step,
                "Velocità delle SFP",
                rate.label(),
                far.sfp_rates,
                "datasheet dello switch",
                Status::Warn,
            )
            .note("Per telecamere e citofono basta 1 Gbit/s; per 10G serve un altro switch."),
        );
    }
    if p.psu.is_some() {
        v.push(
            Check::new(
                step,
                "Dalla linea a 230 V",
                format!(
                    "≈ {} W tipici, {} W al massimo",
                    num(p.mains_typ_w, 0),
                    num(p.mains_max_w, 0)
                ),
                "da sommare agli altri carichi",
                "rendimento dell'alimentatore ≈ 90 %",
                Status::Ok,
            )
            .note(
                "Nel quadretto: interruttore magnetotermico differenziale dedicato e \
                 scaricatore di sovratensione (SPD) sulla linea che arriva da lontano.",
            ),
        );
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fiber::parts::fiber;

    #[test]
    fn scorte_di_fibre() {
        assert_eq!(fiber_count(1), 4);
        assert_eq!(fiber_count(2), 8);
        assert_eq!(fiber_count(8), 24);
    }

    #[test]
    fn nel_tubo_della_linea_solo_dielettrico() {
        let mut s = Site::indoor();
        s.laying = Laying::PowerConduit;
        s.conduit_mm = 52.0;
        s.other_cable_mm = 20.0;
        let c = plan_cable(&s, fiber("OS2"), 2, 500.0);
        assert!(c.cable.dielectric);
        assert_eq!(c.cable.cpr, "Fca (solo esterno)");
        assert!(c.conduit_min_mm < 52.0);
        assert_eq!(c.pulls, 4);
        s.laying = Laying::Buried;
        assert!(!plan_cable(&s, fiber("OS2"), 2, 500.0).cable.dielectric);
    }

    #[test]
    fn cancello_con_poe() {
        let mut s = Site::indoor();
        s.cameras = 1;
        s.intercoms = 1;
        s.t_min = -20.0;
        let p = plan_site(&s, Rate::G1);
        assert_eq!(p.far.name, INDUSTRIAL_POE.name);
        assert_eq!(p.near.name, MEDIA_CONVERTER.name);
        assert_eq!(p.psu.unwrap().name, "Mean Well NDR-75-48");
        assert!((p.poe_class_w - 30.8).abs() < 1e-9);
        let c = site_checks(6, &s, &p, Rate::G1);
        assert!(c.iter().all(|c| c.status == Status::Ok));
    }
}
