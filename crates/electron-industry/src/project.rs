//! I progetti tipo: impianti completi da cui partire, con fotovoltaico, cabina e motori,
//! le verifiche raccolte per norma e il quadro da aprire nell'area degli schemi.

use electron_install::board::{Board, Circuit, LoadKind, Rcd, RcdClass, Supply, System};
use electron_power::cable::{Insulation, Line, Method};
use electron_power::protection::{Curve, Device, RcdKind};

use crate::drive::{self, Load, MotorFeeder, Start};
use crate::pv::{self, DcLaying, Grid, Orientation, PvDesign, INVERTERS, MODULES, SITES};
use crate::substation::{Kind, Substation};
use crate::{design_line, next_size, num, power, qty, worst, Check, Requirement, Status};

/// Un impianto completo.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub name: String,
    pub description: String,
    pub place: String,
    pub pv: Option<PvDesign>,
    pub substation: Option<Substation>,
    pub motors: Vec<MotorFeeder>,
    /// Corrente di corto sul quadro che alimenta motori e inverter, in kA.
    pub board_icc_ka: f64,
}

/// Una tabella in più nella relazione: titolo, intestazioni e righe.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Una parte del progetto, con le sue verifiche.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    /// Le norme di riferimento della parte.
    pub norms: &'static str,
    pub facts: Vec<(String, String)>,
    pub checks: Vec<Check>,
    pub requirements: Vec<Requirement>,
    pub tables: Vec<Table>,
}

impl Section {
    pub fn status(&self) -> Status {
        worst(&self.checks)
    }
}

/// Le norme citate nella relazione, con una riga che dice di che cosa parlano.
pub const NORMS: [(&str, &str); 16] = [
    (
        "CEI 64-8",
        "Impianti elettrici utilizzatori in bassa tensione (IEC 60364)",
    ),
    (
        "CEI 0-21",
        "Regola tecnica di connessione degli utenti attivi e passivi in BT",
    ),
    (
        "CEI 0-16",
        "Regola tecnica di connessione degli utenti attivi e passivi in MT e AT",
    ),
    (
        "CEI 82-25",
        "Guida alla realizzazione dei sistemi fotovoltaici connessi alla rete",
    ),
    (
        "CEI EN 62548",
        "Generatori fotovoltaici: prescrizioni di progetto (IEC 62548)",
    ),
    (
        "CEI EN 61936-1",
        "Impianti con tensione superiore a 1 kV in corrente alternata",
    ),
    (
        "CEI EN 50522",
        "Messa a terra degli impianti con tensione superiore a 1 kV (CEI 99-3)",
    ),
    ("CEI EN 60076", "Trasformatori di potenza"),
    (
        "CEI EN 61439-1/2",
        "Quadri di bassa tensione: prescrizioni e quadri di potenza",
    ),
    (
        "CEI EN 60947-2",
        "Interruttori automatici per bassa tensione",
    ),
    (
        "CEI EN 60947-4-1",
        "Contattori e avviatori, coordinamento di tipo 1 e 2",
    ),
    (
        "CEI EN 60204-1",
        "Sicurezza del macchinario: equipaggiamento elettrico delle macchine",
    ),
    (
        "CEI EN 61800-3",
        "Azionamenti a velocità variabile: compatibilità elettromagnetica",
    ),
    ("IEC 60909", "Calcolo delle correnti di corto circuito"),
    (
        "CEI EN 61643-31",
        "Limitatori di sovratensione per impianti fotovoltaici",
    ),
    (
        "DM 37/2008",
        "Realizzazione degli impianti negli edifici, progetto e dichiarazione di conformità",
    ),
];

fn rcd(idn: f64, kind: RcdKind, class: RcdClass) -> Option<Rcd> {
    Some(Rcd { idn, kind, class })
}

/// Un circuito del quadro dimensionato: la sezione e l'interruttore più piccoli che
/// superano le verifiche.
#[allow(clippy::too_many_arguments)]
fn circuit(
    name: String,
    kind: LoadKind,
    p: f64,
    pf: f64,
    three_phase: bool,
    curve: Curve,
    rcd: Option<Rcd>,
    length: f64,
    method: Method,
) -> Circuit {
    let mut c = Circuit {
        name,
        kind,
        p,
        pf,
        three_phase,
        device: Device::Breaker {
            rating: 16.0,
            curve,
        },
        rcd,
        section: 2.5,
        length,
        insulation: Insulation::Epr,
        method,
    };
    let line = Line {
        three_phase,
        ib: c.ib(),
        pf,
        length,
        section: 1.5,
        insulation: Insulation::Epr,
        method,
        t_amb: 30.0,
        circuits: 1,
    };
    if let Some((s, d)) = design_line(&line, curve) {
        c.section = s;
        c.device = d;
    }
    c
}

/// Poteri di interruzione per il quadro, in kA.
const BOARD_ICU: [f64; 7] = [4.5, 6.0, 10.0, 15.0, 25.0, 36.0, 50.0];

impl Project {
    /// Il quadro che alimenta inverter e motori, con illuminazione e prese di servizio:
    /// lo si può aprire nell'area degli schemi per disegnarlo.
    pub fn board(&self) -> Board {
        let three_phase = !self.motors.is_empty()
            || self.pv.is_none_or(|p| p.inverter.three_phase)
            || self.substation.is_some();
        let tt = self.substation.is_none();
        let mut circuits = Vec::new();
        if let Some(p) = &self.pv {
            for k in 0..p.inverters {
                let name = if p.inverters > 1 {
                    format!("Inverter FV {}", k + 1)
                } else {
                    "Inverter FV".to_string()
                };
                let class = if p.no_dc_leakage {
                    RcdClass::A
                } else {
                    RcdClass::B
                };
                let mut c = circuit(
                    name,
                    LoadKind::Generic,
                    p.inverter.p_ac,
                    1.0,
                    p.inverter.three_phase,
                    Curve::C,
                    if tt {
                        rcd(0.3, RcdKind::General, class)
                    } else {
                        None
                    },
                    p.ac_length,
                    Method::Conduit,
                );
                // La linea dell'inverter segue il progetto FV: caduta entro l'1 %.
                if let (s, Some(d), _) = p.design_ac() {
                    c.section = s;
                    c.device = d;
                }
                circuits.push(c);
            }
        }
        for m in &self.motors {
            let d = m.data();
            let (p, pf) = match m.start {
                Start::Inverter => (d.kw * 1e3 / (d.efficiency * 0.97), 0.95),
                _ => (d.kw * 1e3 / d.efficiency, d.pf),
            };
            let mut c = circuit(
                m.name.clone(),
                LoadKind::Motor,
                p,
                pf,
                true,
                Curve::D,
                if tt {
                    rcd(
                        0.3,
                        RcdKind::General,
                        if m.start == Start::Inverter {
                            RcdClass::B
                        } else {
                            RcdClass::A
                        },
                    )
                } else {
                    None
                },
                m.length,
                Method::Tray,
            );
            // La partenza motore tiene conto anche dello spunto e del corto in fondo.
            if m.start != Start::StarDelta {
                if let Some(s) = m.report().section {
                    c.section = c.section.max(s);
                }
            }
            circuits.push(c);
        }
        circuits.push(circuit(
            "Illuminazione".into(),
            LoadKind::Lights,
            if self.substation.is_some() {
                3000.0
            } else {
                1500.0
            },
            0.95,
            false,
            Curve::C,
            rcd(0.03, RcdKind::General, RcdClass::A),
            30.0,
            Method::Conduit,
        ));
        circuits.push(circuit(
            "Prese di servizio".into(),
            LoadKind::Sockets,
            3000.0,
            0.95,
            false,
            Curve::C,
            rcd(0.03, RcdKind::General, RcdClass::A),
            25.0,
            Method::Conduit,
        ));
        let mut b = Board {
            name: if self.substation.is_some() {
                "Quadro di reparto".into()
            } else {
                "Quadro generale".into()
            },
            supply: Supply {
                three_phase,
                system: if tt { System::Tt } else { System::Tn },
                icc_ka: self.board_icc_ka,
                ra: 20.0,
            },
            main: Device::Breaker {
                rating: 63.0,
                curve: Curve::C,
            },
            main_rcd: if tt {
                rcd(0.3, RcdKind::Selective, RcdClass::A)
            } else {
                None
            },
            icu_ka: next_size(&BOARD_ICU, self.board_icc_ka).unwrap_or(50.0),
            demand: 0.8,
            circuits,
        };
        if !three_phase {
            for c in &mut b.circuits {
                c.three_phase = false;
            }
        }
        let ib = b.report().ib_main;
        b.main = Device::Breaker {
            rating: next_size(&crate::BREAKERS, ib).unwrap_or(500.0),
            curve: Curve::C,
        };
        b
    }

    /// Le parti del progetto con le verifiche: fotovoltaico, cabina, motori, quadro.
    pub fn sections(&self) -> Vec<Section> {
        let mut out = Vec::new();
        if let Some(p) = &self.pv {
            out.push(pv_section(p));
        }
        if let Some(s) = &self.substation {
            out.push(substation_section(s));
        }
        for m in &self.motors {
            out.push(motor_section(m));
        }
        out.push(board_section(&self.board()));
        out
    }

    /// Quante verifiche superate, da guardare e non superate.
    pub fn tally(&self) -> (usize, usize, usize) {
        let mut t = (0, 0, 0);
        for s in self.sections() {
            for c in s.checks {
                match c.status {
                    Status::Ok => t.0 += 1,
                    Status::Warn => t.1 += 1,
                    Status::Fail => t.2 += 1,
                }
            }
        }
        t
    }

    /// I motori prendono la corrente di corto del quadro del progetto.
    pub fn sync_icc(&mut self) {
        for m in &mut self.motors {
            m.icc_ka = self.board_icc_ka;
        }
    }
}

fn pv_section(p: &PvDesign) -> Section {
    let r = p.report();
    let facts = vec![
        ("Sito".to_string(), p.site.name.to_string()),
        (
            "Orientamento".into(),
            format!(
                "{} (resa {} %)",
                p.orientation.label(),
                num(p.orientation.factor() * 100.0, 0)
            ),
        ),
        ("Potenza di picco".into(), power(r.p_dc)),
        ("Potenza degli inverter".into(), power(r.p_ac)),
        (
            "Generatore".into(),
            format!(
                "{} moduli, {} stringhe da {}",
                r.modules, r.strings, p.series
            ),
        ),
        ("Superficie dei moduli".into(), qty(r.area, "m²")),
        (
            "Temperature di progetto".into(),
            format!(
                "aria {} … {} °C, cella fino a {} °C",
                num(p.site.t_min, 0),
                num(p.site.t_max, 0),
                num(r.values.t_cell_max, 0)
            ),
        ),
        (
            "Produzione attesa".into(),
            format!(
                "{} kWh/anno ({} kWh/kWp)",
                num(r.energy_kwh, 0),
                num(r.energy_kwh / (r.p_dc / 1000.0), 0)
            ),
        ),
        (
            "Connessione".into(),
            match p.grid {
                Grid::Lv => "Bassa tensione, CEI 0-21".into(),
                Grid::Mv => "Media tensione, CEI 0-16 (rete interna dello stabilimento)".into(),
            },
        ),
    ];
    let mut tables = vec![Table {
        title: "Tensioni e correnti di un ingresso MPPT".into(),
        headers: vec!["Grandezza".into(), "Valore".into(), "Condizione".into()],
        rows: vec![
            vec![
                "Tensione a vuoto massima".into(),
                qty(r.values.voc_max, "V"),
                format!("cella a {} °C", num(r.values.t_cell_min, 0)),
            ],
            vec![
                "Tensione MPP minima".into(),
                qty(r.values.vmp_min, "V"),
                format!("cella a {} °C", num(r.values.t_cell_max, 0)),
            ],
            vec![
                "Tensione MPP massima".into(),
                qty(r.values.vmp_max, "V"),
                format!("cella a {} °C", num(r.values.t_cell_min, 0)),
            ],
            vec![
                "Corrente di corto".into(),
                qty(r.values.isc_mppt, "A"),
                format!("cella a {} °C", num(r.values.t_cell_max, 0)),
            ],
        ],
    }];
    if p.grid == Grid::Lv {
        tables.push(Table {
            title: "Soglie della protezione di interfaccia (CEI 0-21)".into(),
            headers: vec!["Funzione".into(), "Soglia".into(), "Tempo".into()],
            rows: pv::SPI_SETTINGS
                .iter()
                .map(|(a, b, c)| vec![a.to_string(), b.to_string(), c.to_string()])
                .collect(),
        });
    }
    Section {
        title: "Impianto fotovoltaico".into(),
        norms: "CEI 82-25, CEI EN 62548, CEI 64-8 sez. 712, CEI 0-21 / CEI 0-16",
        facts,
        checks: r.checks,
        requirements: r.requirements,
        tables,
    }
}

fn substation_section(s: &Substation) -> Section {
    let r = s.report();
    let facts = vec![
        (
            "Rete del distributore".into(),
            format!("{} kV, Icc {} kA", num(s.mv_kv, 0), num(s.icc_mv_ka, 1)),
        ),
        (
            "Carico".into(),
            format!(
                "{} installati × {} contemporaneità + {} % riserva = {}",
                power(s.load_kw * 1e3),
                num(s.demand, 2),
                num(s.margin * 100.0, 0),
                power(r.p_design)
            ),
        ),
        (
            "Trasformatore".into(),
            format!(
                "{} kVA {}, ucc {} %, carico {} %",
                num(r.sn_kva, 0),
                s.kind.label().to_lowercase(),
                num(r.ucc_pct, 0),
                num(r.load_factor * 100.0, 0)
            ),
        ),
        (
            "Correnti nominali".into(),
            format!("MT {} · BT {}", qty(r.i1n, "A"), qty(r.i2n, "A")),
        ),
        (
            "Corto sulle sbarre BT".into(),
            format!(
                "Ik3 {} kA, picco {} kA",
                num(r.ik3 / 1e3, 1),
                num(r.ip / 1e3, 1)
            ),
        ),
        (
            "Perdite e rendimento".into(),
            format!(
                "{} al carico di progetto, η {} %, {} kWh/anno",
                power(r.loss_w),
                num(r.efficiency * 100.0, 2),
                num(r.loss_kwh_year, 0)
            ),
        ),
        (
            "Rifasamento".into(),
            format!(
                "da cos φ {} a {}: {} kvar automatici + {} kvar fissi",
                num(s.pf, 2),
                num(s.pf_target, 2),
                num(r.bank_kvar, 0),
                num(r.fixed_kvar, 1)
            ),
        ),
        (
            "Terra".into(),
            format!(
                "RE {} Ω, IE {} A, tF {} s",
                num(s.re, 2),
                num(s.ie, 0),
                num(s.tf, 1)
            ),
        ),
    ];
    Section {
        title: "Cabina di trasformazione MT/BT".into(),
        norms: "CEI 0-16, CEI EN 61936-1, CEI EN 50522, CEI EN 60076, IEC 60909",
        facts,
        checks: r.checks,
        requirements: r.requirements,
        tables: vec![Table {
            title: "Regolazioni proposte della protezione generale (PG)".into(),
            headers: vec![
                "Funzione".into(),
                "Corrente".into(),
                "Tempo".into(),
                "Nota".into(),
            ],
            rows: r
                .pg
                .iter()
                .map(|g| {
                    vec![
                        g.name.to_string(),
                        g.current.clone(),
                        g.time.clone(),
                        g.note.to_string(),
                    ]
                })
                .collect(),
        }],
    }
}

fn motor_section(m: &MotorFeeder) -> Section {
    let r = m.report();
    let facts = vec![
        (
            "Motore".into(),
            format!(
                "{} kW, In {} A (assorbe {})",
                num(m.kw, if m.kw.fract() == 0.0 { 0 } else { 1 }),
                num(r.i_n, 1),
                drive::input_power(m)
            ),
        ),
        ("Carico".into(), m.load.label().to_string()),
        ("Avviamento".into(), m.start.label().to_string()),
        (
            "Allo spunto".into(),
            format!(
                "{} ({} In), coppia {} Cn",
                qty(r.i_start, "A"),
                num(r.i_start / r.i_n, 1),
                num(r.torque_start, 2)
            ),
        ),
        (
            "Linea".into(),
            format!(
                "{} m, {} mm², caduta {} % in marcia e {} % allo spunto",
                num(m.length, 0),
                r.section.map(|s| num(s, 0)).unwrap_or_else(|| "—".into()),
                num(r.drop_run, 1),
                num(r.drop_start, 1)
            ),
        ),
        (
            "Fattore di potenza".into(),
            format!("{} → {}", num(r.data.pf, 2), num(r.pf_after, 2)),
        ),
    ];
    Section {
        title: format!("Partenza motore: {}", m.name),
        norms: "CEI EN 60947-4-1, CEI EN 60204-1, CEI 64-8",
        facts,
        checks: r.checks,
        requirements: r.requirements,
        tables: Vec::new(),
    }
}

fn board_section(b: &Board) -> Section {
    let r = b.report();
    let mut checks = Vec::new();
    for (c, cr) in b.circuits.iter().zip(&r.circuits) {
        checks.push(Check::pass(
            cr.ok(),
            format!("Circuito {}", c.name),
            format!(
                "{} {} mm², Iz {}",
                match c.device {
                    Device::Breaker { rating, curve } =>
                        format!("{curve:?}{}", num(rating, 0)),
                    Device::Fuse { rating } => format!("gG {}", num(rating, 0)),
                },
                num(c.section, if c.section.fract() == 0.0 { 0 } else { 1 }),
                qty(cr.checks.iz, "A")
            ),
            format!(
                "Ib {} · ΔV {} %",
                qty(cr.ib, "A"),
                num(cr.checks.drop_pct, 1)
            ),
            "CEI 64-8",
            "Coordinamento, sovraccarico, caduta, energia passante e protezione dai contatti indiretti.",
        ));
    }
    checks.push(Check::pass(
        r.main_ok,
        "Interruttore generale del quadro",
        format!("{} A", num(b.main.rating(), 0)),
        format!("Ib {}", qty(r.ib_main, "A")),
        "CEI 64-8",
        "Con la contemporaneità del quadro, sulla fase più carica.",
    ));
    checks.push(Check::pass(
        r.icu_ok,
        "Potere di interruzione del quadro",
        format!("{} kA", num(b.icu_ka, 1)),
        format!("≥ {} kA", num(b.supply.icc_ka, 1)),
        "CEI EN 60947-2",
        "",
    ));
    let rdf = match b.circuits.len() {
        0..=3 => 0.9,
        4 | 5 => 0.8,
        6..=9 => 0.7,
        _ => 0.6,
    };
    Section {
        title: format!("{} (CEI EN 61439)", b.name),
        norms: "CEI EN 61439-1/2, CEI 64-8",
        facts: vec![
            (
                "Fornitura".into(),
                format!(
                    "{}, sistema {}, Icc {} kA",
                    if b.supply.three_phase {
                        "trifase 400 V"
                    } else {
                        "monofase 230 V"
                    },
                    match b.supply.system {
                        System::Tt => "TT",
                        System::Tn => "TN-S",
                    },
                    num(b.supply.icc_ka, 1)
                ),
            ),
            (
                "Potenza".into(),
                format!(
                    "{} installati, {} contemporanei",
                    power(r.p_installed),
                    power(r.p_demand)
                ),
            ),
            (
                "Fattore di contemporaneità nominale (RDF)".into(),
                format!(
                    "{} con {} circuiti (CEI EN 61439-2, tab. 101)",
                    num(rdf, 1),
                    b.circuits.len()
                ),
            ),
        ],
        checks,
        requirements: vec![
            Requirement::new(
                "Quadro",
                format!(
                    "Corrente nominale ≥ {} A, Icw ≥ {} kA, grado di protezione almeno IP4X sul fronte",
                    num(b.main.rating(), 0),
                    num(b.supply.icc_ka, 0)
                ),
                "CEI EN 61439-2",
            ),
            Requirement::new(
                "Verifiche del costruttore del quadro",
                "Verifica di progetto (sovratemperatura, tenuta al corto, distanze) e verifiche individuali, con targa e dichiarazione di conformità",
                "CEI EN 61439-1, 10 e 11",
            ),
        ],
        tables: Vec::new(),
    }
}

// ---- I progetti tipo ----

fn feeder(
    name: &str,
    kw: f64,
    start: Start,
    load: Load,
    length: f64,
    correct: bool,
) -> MotorFeeder {
    MotorFeeder {
        name: name.into(),
        kw,
        start,
        load,
        soft_limit: 3.5,
        length,
        method: Method::Tray,
        icc_ka: 15.0,
        t_amb: 30.0,
        correct,
    }
}

/// I progetti tipo.
pub fn templates() -> Vec<Project> {
    let home = Project {
        name: "Villetta con fotovoltaico 6 kWp".into(),
        description: "Casa unifamiliare con fornitura monofase da 6 kW: generatore sul tetto \
                      a sud, inverter monofase con due inseguitori e protezione di interfaccia \
                      integrata, connessione in bassa tensione secondo la CEI 0-21."
            .into(),
        place: "Milano".into(),
        pv: Some(pv::examples()[0].1),
        substation: None,
        motors: Vec::new(),
        board_icc_ka: 6.0,
    };
    let workshop = Project {
        name: "Capannone artigianale con FV 50 kW e motori".into(),
        description: "Officina con fornitura trifase in bassa tensione (sistema TT): \
                      fotovoltaico est-ovest sul tetto da 50 kW in autoconsumo, \
                      compressore, pompa, ventilatore e nastro con i loro avviamenti."
            .into(),
        place: "Bologna".into(),
        pv: Some(pv::examples()[1].1),
        substation: None,
        motors: vec![
            feeder(
                "Compressore",
                15.0,
                Start::Direct,
                Load::Constant,
                25.0,
                true,
            ),
            feeder(
                "Pompa acqua di processo",
                11.0,
                Start::SoftStarter,
                Load::Quadratic,
                35.0,
                false,
            ),
            feeder(
                "Ventilatore di estrazione",
                7.5,
                Start::Direct,
                Load::Quadratic,
                30.0,
                true,
            ),
            feeder(
                "Nastro trasportatore",
                5.5,
                Start::Inverter,
                Load::Constant,
                45.0,
                false,
            ),
        ],
        board_icc_ka: 15.0,
    };
    let plant_pv = PvDesign {
        module: MODULES[2],
        inverter: INVERTERS[5],
        inverters: 1,
        series: 14,
        strings_per_mppt: 2,
        mppts_used: 7,
        site: SITES[7],
        orientation: Orientation::South10,
        dc_length: 50.0,
        dc_section: 6.0,
        dc_laying: DcLaying::Touching,
        ac_length: 40.0,
        no_dc_leakage: true,
        grid: Grid::Mv,
    };
    let factory = Project {
        name: "Stabilimento con cabina 630 kVA e FV 100 kW".into(),
        description: "Utente in media tensione a 20 kV con cabina propria: trasformatore in \
                      resina da 630 kVA, sistema TN-S, fotovoltaico da 100 kW sulla \
                      copertura collegato alla rete interna (CEI 0-16) e un quadro di reparto \
                      con i motori della linea di produzione."
            .into(),
        place: "Roma".into(),
        pv: Some(plant_pv),
        substation: Some(Substation::default()),
        motors: vec![
            feeder(
                "Pompa di rilancio",
                30.0,
                Start::StarDelta,
                Load::Quadratic,
                40.0,
                true,
            ),
            feeder(
                "Ventilatore torre evaporativa",
                45.0,
                Start::SoftStarter,
                Load::Quadratic,
                60.0,
                false,
            ),
            feeder(
                "Miscelatore",
                22.0,
                Start::Inverter,
                Load::Constant,
                30.0,
                false,
            ),
            feeder(
                "Nastro di carico",
                7.5,
                Start::Direct,
                Load::Constant,
                50.0,
                true,
            ),
        ],
        board_icc_ka: 15.0,
    };
    let process = Project {
        name: "Industria di processo con cabina 1250 kVA".into(),
        description: "Stabilimento a 15 kV con trasformatore in olio da 1250 kVA, carichi \
                      con cos φ basso da rifasare e grandi motori: pompa a velocità variabile, \
                      ventilatore con avviatore statico e pompa in stella-triangolo."
            .into(),
        place: "Bergamo".into(),
        pv: None,
        substation: Some(Substation {
            mv_kv: 15.0,
            icc_mv_ka: 16.0,
            kind: Kind::Oil,
            load_kw: 1400.0,
            demand: 0.65,
            pf: 0.75,
            pf_target: 0.95,
            margin: 0.15,
            sn_kva: None,
            ie: 60.0,
            tf: 10.5,
            re: 0.9,
            hours: 6000.0,
        }),
        motors: vec![
            feeder(
                "Pompa principale",
                110.0,
                Start::Inverter,
                Load::Quadratic,
                60.0,
                false,
            ),
            feeder(
                "Ventilatore forno",
                75.0,
                Start::SoftStarter,
                Load::Quadratic,
                45.0,
                false,
            ),
            feeder(
                "Pompa di ricircolo",
                55.0,
                Start::StarDelta,
                Load::Quadratic,
                35.0,
                true,
            ),
        ],
        board_icc_ka: 25.0,
    };
    let mut v = vec![home, workshop, factory, process];
    for p in &mut v {
        p.sync_icc();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_progetti_tipo_sono_a_norma() {
        for p in templates() {
            for s in p.sections() {
                for c in &s.checks {
                    assert_ne!(
                        c.status,
                        Status::Fail,
                        "{} / {}: {} {} ({})",
                        p.name,
                        s.title,
                        c.what,
                        c.value,
                        c.limit
                    );
                }
            }
        }
    }

    #[test]
    fn il_quadro_del_progetto_passa_le_verifiche_degli_schemi() {
        for p in templates() {
            let b = p.board();
            let r = b.report();
            for (c, cr) in b.circuits.iter().zip(&r.circuits) {
                assert!(cr.ok(), "{}: {} {cr:?}", p.name, c.name);
            }
            assert!(r.main_ok && r.icu_ok, "{}", p.name);
        }
    }

    #[test]
    fn la_villetta_e_monofase_e_tt() {
        let b = templates()[0].board();
        assert!(!b.supply.three_phase);
        assert_eq!(b.supply.system, System::Tt);
        assert!(b.main_rcd.is_some());
        let b = templates()[2].board();
        assert_eq!(b.supply.system, System::Tn);
    }
}
