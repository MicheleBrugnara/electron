//! La partenza motore di un impianto industriale: dal quadro al motore asincrono
//! trifase, con l'avviamento, le protezioni, la linea e il rifasamento locale.
//!
//! - **avviamento**: diretto (spunto 6–8 In), stella-triangolo (un terzo della corrente
//!   e della coppia), avviatore statico (corrente limitata, coppia col quadrato) o
//!   inverter (corrente vicina alla nominale, coppia piena e regolazione di velocità);
//! - **protezioni**: interruttore salvamotore o scatolato con relè termico regolato sulla
//!   corrente del motore, contattori scelti in categoria AC-3, coordinamento di tipo 2
//!   (IEC 60947-4-1): dopo un corto il contattore può essere riusato;
//! - **linea**: portata sulla regolazione del termico, caduta in marcia entro il 4 % e
//!   allo spunto entro circa il 15 %, corto in fondo alla linea che fa scattare il
//!   magnetico (CEI 64-8).

use electron_power::cable::{Insulation, Line, Method, SECTIONS};
use electron_power::correction::{choose, THREE_PHASE_KVAR};
use electron_power::protection::{Curve, Device};

use crate::{current, next_size, num, power, qty, Check, Requirement, Status, BREAKERS};

/// Dati tipici dei motori a 4 poli IE3, 400 V 50 Hz (IEC 60034-30-1): potenza (kW),
/// rendimento (%), cos φ, corrente di spunto e corrente a vuoto in multipli di In.
pub const MOTORS: [(f64, f64, f64, f64, f64); 21] = [
    (0.75, 82.5, 0.75, 6.0, 0.60),
    (1.1, 84.1, 0.78, 6.5, 0.55),
    (1.5, 85.3, 0.79, 6.8, 0.52),
    (2.2, 86.7, 0.81, 7.0, 0.50),
    (3.0, 87.7, 0.81, 7.2, 0.48),
    (4.0, 88.6, 0.82, 7.3, 0.45),
    (5.5, 89.6, 0.83, 7.4, 0.42),
    (7.5, 90.4, 0.84, 7.5, 0.40),
    (11.0, 91.4, 0.84, 7.5, 0.38),
    (15.0, 92.1, 0.85, 7.6, 0.36),
    (18.5, 92.6, 0.85, 7.6, 0.34),
    (22.0, 93.0, 0.86, 7.6, 0.33),
    (30.0, 93.6, 0.86, 7.4, 0.32),
    (37.0, 93.9, 0.86, 7.4, 0.30),
    (45.0, 94.2, 0.86, 7.4, 0.29),
    (55.0, 94.6, 0.86, 7.4, 0.28),
    (75.0, 95.0, 0.87, 7.4, 0.27),
    (90.0, 95.2, 0.87, 7.3, 0.26),
    (110.0, 95.4, 0.87, 7.3, 0.25),
    (132.0, 95.6, 0.87, 7.2, 0.25),
    (160.0, 95.8, 0.88, 7.2, 0.24),
];

/// Contattori in commercio per categoria AC-3 a 400 V, in A.
pub const CONTACTORS: [f64; 17] = [
    9.0, 12.0, 18.0, 25.0, 32.0, 38.0, 50.0, 65.0, 80.0, 95.0, 115.0, 150.0, 185.0, 225.0, 265.0,
    300.0, 400.0,
];

/// Poteri di interruzione tipici dei salvamotori e degli scatolati, in kA.
pub const ICU: [f64; 7] = [10.0, 15.0, 25.0, 36.0, 50.0, 70.0, 100.0];

/// Corrente oltre la quale non si usa più il salvamotore ma uno scatolato con relè
/// termico separato, in A.
const MPCB_MAX: f64 = 80.0;

/// Il tipo di avviamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Direct,
    StarDelta,
    SoftStarter,
    Inverter,
}

impl Start {
    pub const ALL: [Start; 4] = [
        Start::Direct,
        Start::StarDelta,
        Start::SoftStarter,
        Start::Inverter,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Start::Direct => "Diretto",
            Start::StarDelta => "Stella-triangolo",
            Start::SoftStarter => "Avviatore statico (soft starter)",
            Start::Inverter => "Inverter (variatore di velocità)",
        }
    }
}

/// Il carico meccanico, per la coppia di spunto che chiede.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// Pompe centrifughe e ventilatori: coppia che cresce col quadrato della velocità.
    Quadratic,
    /// Nastri, compressori a pistoni, sollevamenti: coppia piena da fermo.
    Constant,
}

impl Load {
    pub const ALL: [Load; 2] = [Load::Quadratic, Load::Constant];

    pub fn label(&self) -> &'static str {
        match self {
            Load::Quadratic => "Pompa o ventilatore (coppia quadratica)",
            Load::Constant => "Nastro, compressore, sollevamento (coppia costante)",
        }
    }
}

/// I dati di targa del motore usati nei calcoli.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorData {
    pub kw: f64,
    pub efficiency: f64,
    pub pf: f64,
    pub ia_in: f64,
    pub i0_in: f64,
}

/// I dati tipici della taglia più vicina a `kw`.
pub fn motor_data(kw: f64) -> MotorData {
    let m = MOTORS
        .iter()
        .min_by(|a, b| (a.0 - kw).abs().total_cmp(&(b.0 - kw).abs()))
        .copied()
        .unwrap_or(MOTORS[0]);
    MotorData {
        kw: m.0,
        efficiency: m.1 / 100.0,
        pf: m.2,
        ia_in: m.3,
        i0_in: m.4,
    }
}

/// Una partenza motore.
#[derive(Debug, Clone, PartialEq)]
pub struct MotorFeeder {
    pub name: String,
    /// Potenza resa all'albero, in kW (una delle taglie di [`MOTORS`]).
    pub kw: f64,
    pub start: Start,
    pub load: Load,
    /// Limite di corrente dell'avviatore statico, in multipli di In.
    pub soft_limit: f64,
    /// Lunghezza della linea dal quadro al motore, in m.
    pub length: f64,
    pub method: Method,
    /// Corrente di corto trifase sul quadro, in kA.
    pub icc_ka: f64,
    pub t_amb: f64,
    /// Rifasamento a bordo motore.
    pub correct: bool,
}

/// L'esito del progetto di una partenza motore.
#[derive(Debug, Clone, PartialEq)]
pub struct FeederReport {
    pub data: MotorData,
    /// Corrente nominale del motore e assorbita dalla linea in marcia, in A.
    pub i_n: f64,
    pub i_line: f64,
    /// Corrente e coppia allo spunto (in multipli della nominale).
    pub i_start: f64,
    pub torque_start: f64,
    /// Regolazione del termico e soglia magnetica, in A.
    pub ir: f64,
    pub im: f64,
    pub breaker: f64,
    pub icu: Option<f64>,
    /// Contattori: nome e taglia AC-3 in A.
    pub contactors: Vec<(&'static str, f64)>,
    /// Linea scelta: sezione (None se nessuna va bene), portata, cadute e corto in fondo.
    pub section: Option<f64>,
    pub iz: f64,
    pub drop_run: f64,
    pub drop_start: f64,
    pub icc_end: f64,
    /// Rifasamento a bordo motore: condensatori scelti e massimo ammesso, in kvar.
    pub capacitor: Option<Vec<f64>>,
    pub capacitor_max: f64,
    pub pf_after: f64,
    pub checks: Vec<Check>,
    pub requirements: Vec<Requirement>,
}

/// Fattore di potenza tipico allo spunto del motore asincrono.
const PF_START: f64 = 0.35;
/// Limite di caduta allo spunto.
pub const START_DROP_LIMIT: f64 = 15.0;
/// La soglia magnetica dei salvamotori, in multipli della regolazione.
const IM_RATIO: f64 = 13.0;

impl MotorFeeder {
    pub fn data(&self) -> MotorData {
        motor_data(self.kw)
    }

    /// Corrente nominale: In = P / (√3·U·η·cos φ).
    pub fn i_n(&self) -> f64 {
        let d = self.data();
        d.kw * 1e3 / (3f64.sqrt() * 400.0 * d.efficiency * d.pf)
    }

    /// Corrente in linea in marcia: con l'inverter il cos φ verso la rete è circa 0,95 e
    /// si aggiunge il rendimento dell'inverter (97 %).
    pub fn i_line(&self) -> f64 {
        let d = self.data();
        match self.start {
            Start::Inverter => d.kw * 1e3 / (d.efficiency * 0.97) / (3f64.sqrt() * 400.0 * 0.95),
            _ => self.i_n(),
        }
    }

    /// Corrente e coppia allo spunto, in multipli dei valori nominali.
    pub fn start_ratios(&self) -> (f64, f64) {
        let k = self.data().ia_in;
        match self.start {
            Start::Direct => (k, 2.2),
            Start::StarDelta => (k / 3.0, 2.2 / 3.0),
            Start::SoftStarter => {
                let l = self.soft_limit.clamp(2.0, k);
                (l, 2.2 * (l / k).powi(2))
            }
            Start::Inverter => (1.2, 1.5),
        }
    }

    fn line(&self, section: f64, ib: f64, pf: f64) -> Line {
        Line {
            three_phase: true,
            ib,
            pf,
            length: self.length,
            section,
            insulation: Insulation::Epr,
            method: self.method,
            t_amb: self.t_amb,
            circuits: 1,
        }
    }

    /// La corrente che porta ogni cavo verso il motore: nello stella-triangolo i cavi
    /// sono due terne, ciascuna con la corrente di fase In/√3.
    fn cable_current(&self) -> f64 {
        match self.start {
            Start::StarDelta => self.i_n() / 3f64.sqrt(),
            _ => self.i_line(),
        }
    }

    /// Caduta allo spunto, con la reattanza della rete a monte.
    fn start_drop(&self, section: f64) -> f64 {
        let (ki, _) = self.start_ratios();
        let ia = ki * self.i_n();
        let pf = if self.start == Start::Inverter {
            0.9
        } else {
            PF_START
        };
        // Anche nella stella la corrente di linea passa tutta nella prima terna.
        let cable = self.line(section, ia, pf).drop_pct();
        let xs = 1.1 * 400.0 / (3f64.sqrt() * self.icc_ka * 1e3);
        let sin = (1.0 - pf * pf).sqrt();
        let source = 3f64.sqrt() * ia * xs * sin / 400.0 * 100.0;
        cable + source
    }

    pub fn report(&self) -> FeederReport {
        let d = self.data();
        let i_n = self.i_n();
        let i_line = self.i_line();
        let (ki, kt) = self.start_ratios();
        let i_start = ki * i_n;
        // Regolazione del termico: nello stella-triangolo il relè sta sui rami del
        // triangolo e vede In/√3.
        let ir = match self.start {
            Start::StarDelta => i_n / 3f64.sqrt(),
            _ => i_line,
        };
        let i_breaker = i_line;
        let breaker = next_size(&BREAKERS, i_breaker).unwrap_or(BREAKERS[BREAKERS.len() - 1]);
        let im = if self.start == Start::Inverter {
            10.0 * breaker
        } else {
            IM_RATIO * i_breaker
        };
        let icu = next_size(&ICU, self.icc_ka);
        let ib_cable = self.cable_current();
        let device = Device::Breaker {
            rating: next_size(&BREAKERS, ib_cable).unwrap_or(breaker),
            curve: Curve::D,
        };

        // La sezione più piccola che va bene.
        let mut chosen = None;
        for s in SECTIONS {
            let l = self.line(s, ib_cable, d.pf);
            let c = l.check(&device);
            let ok = l.iz() >= ib_cable.max(ir)
                && c.drop_ok
                && c.thermal_ok
                && self.start_drop(s) <= START_DROP_LIMIT
                && l.icc_end() >= 1.2 * im;
            if ok {
                chosen = Some(s);
                break;
            }
        }
        let s = chosen.unwrap_or(SECTIONS[SECTIONS.len() - 1]);
        let line = self.line(s, ib_cable, d.pf);
        let checks_line = line.check(&device);
        let drop_start = self.start_drop(s);
        let icc_end = line.icc_end();

        // Contattori.
        let contactors: Vec<(&'static str, f64)> = match self.start {
            Start::Direct => vec![("KM1 di linea", i_n)],
            Start::StarDelta => vec![
                ("KM1 di linea", i_n / 3f64.sqrt()),
                ("KM2 di triangolo", i_n / 3f64.sqrt()),
                ("KM3 di stella", i_n / 3.0),
            ],
            Start::SoftStarter => vec![("KM1 di bypass", i_n)],
            Start::Inverter => vec![("KM1 di linea (AC-1, facoltativo)", i_line)],
        }
        .into_iter()
        .map(|(n, i)| (n, next_size(&CONTACTORS, i).unwrap_or(400.0)))
        .collect();

        // Rifasamento a bordo motore.
        let p_el = d.kw * 1e3 / d.efficiency;
        let q = p_el * d.pf.acos().tan();
        let q_need = (q - p_el * 0.95f64.acos().tan()).max(0.0) / 1e3;
        let q0 = 3f64.sqrt() * 400.0 * d.i0_in * i_n / 1e3;
        let q_max = 0.9 * q0;
        let can_correct = matches!(self.start, Start::Direct | Start::StarDelta);
        let capacitor = (self.correct && can_correct).then(|| {
            let c = choose(q_need.min(q_max), &THREE_PHASE_KVAR);
            let mut parts = c.parts;
            while parts.iter().sum::<f64>() > q_max && !parts.is_empty() {
                // Si scende di un gradino finché si resta sotto il limite.
                let last = parts.pop().unwrap_or(0.0);
                if let Some(v) = THREE_PHASE_KVAR.iter().rev().find(|v| **v < last) {
                    parts.push(*v);
                }
            }
            parts
        });
        let qc = capacitor
            .as_ref()
            .map(|p| p.iter().sum::<f64>())
            .unwrap_or(0.0)
            * 1e3;
        let pf_after = if self.start == Start::Inverter {
            0.95
        } else {
            p_el / (p_el * p_el + (q - qc).powi(2)).sqrt()
        };

        let mut checks = Vec::new();
        checks.push(Check::pass(
            chosen.is_some(),
            "Linea dal quadro al motore",
            format!(
                "{}{} mm², Iz {}",
                if self.start == Start::StarDelta {
                    "2 × 3G"
                } else {
                    "4G"
                },
                num(s, if s.fract() == 0.0 { 0 } else { 1 }),
                qty(checks_line.iz, "A")
            ),
            format!("Iz ≥ {}", qty(ib_cable, "A")),
            "CEI 64-8, 433",
            if self.start == Start::StarDelta {
                "Due terne, ciascuna con la corrente di fase In/√3; cavo FG16 a 90 °C."
            } else {
                "Cavo FG16 a 90 °C: la portata deve superare la regolazione del termico."
            },
        ));
        checks.push(Check::pass(
            checks_line.drop_pct <= 4.0,
            "Caduta di tensione in marcia",
            format!("{} %", num(checks_line.drop_pct, 2)),
            "≤ 4 %",
            "CEI 64-8, 525",
            "",
        ));
        checks.push(Check::new(
            "Caduta di tensione allo spunto",
            format!("{} %", num(drop_start, 1)),
            format!("≤ {} %", num(START_DROP_LIMIT, 0)),
            "Buona pratica · IEC 60034-12",
            if drop_start <= START_DROP_LIMIT {
                Status::Ok
            } else {
                Status::Warn
            },
            format!(
                "Spunto {} con cos φ circa {}: la coppia cala col quadrato della tensione e le \
                 luci sullo stesso quadro sfarfallano.",
                current(i_start),
                num(
                    if self.start == Start::Inverter {
                        0.9
                    } else {
                        PF_START
                    },
                    2
                )
            ),
        ));
        checks.push(Check::pass(
            im >= 1.7 * i_start || self.start == Start::Inverter,
            "Il magnetico non scatta all'avviamento",
            format!("Im {}", current(im)),
            format!("≥ 1,7 × spunto = {}", current(1.7 * i_start)),
            "IEC 60947-4-1",
            "Il primo picco dello spunto è asimmetrico e arriva a circa 1,7 volte il valore efficace.",
        ));
        checks.push(Check::pass(
            icc_end >= 1.2 * im,
            "Corto in fondo alla linea fa scattare il magnetico",
            current(icc_end),
            format!("≥ 1,2 × Im = {}", current(1.2 * im)),
            "CEI 64-8, 411 e 434",
            "Protegge il cavo e, nel sistema TN, le persone dai contatti indiretti.",
        ));
        checks.push(Check::pass(
            checks_line.thermal_ok,
            "Energia passante sopportata dal cavo",
            format!("regge {}", qty(checks_line.withstand, "s")),
            "K²S² ≥ I²t",
            "CEI 64-8, 434.3",
            "",
        ));
        checks.push(Check::pass(
            icu.is_some(),
            "Potere di interruzione",
            match icu {
                Some(c) => format!("Icu {} kA", num(c, 0)),
                None => "fuori gamma".into(),
            },
            format!("≥ {} kA", num(self.icc_ka, 1)),
            "CEI EN 60947-2",
            "",
        ));
        if self.load == Load::Constant {
            checks.push(Check::new(
                "Coppia di spunto per un carico a coppia costante",
                format!("{} Cn", num(kt, 2)),
                "≥ 1,2 Cn",
                "Buona pratica",
                if kt >= 1.2 { Status::Ok } else { Status::Warn },
                if kt >= 1.2 {
                    "Il motore vince l'attrito di primo distacco e accelera."
                } else {
                    "Con questa coppia il motore rischia di non partire a carico: avviamento \
                     diretto o inverter, oppure partenza a vuoto."
                },
            ));
        }
        if self.correct && !can_correct {
            checks.push(Check::pass(
                false,
                "Condensatori a bordo motore",
                "con avviatore statico o inverter",
                "non ammessi",
                "CEI EN 60831 · manuali dei costruttori",
                "I condensatori ai morsetti danneggiano i semiconduttori dell'avviatore o \
                 dell'inverter: si rifasa a monte, sul quadro generale.",
            ));
        } else if let Some(parts) = &capacitor {
            let tot: f64 = parts.iter().sum();
            checks.push(Check::pass(
                tot <= q_max,
                "Rifasamento senza autoeccitazione",
                format!("{} kvar", num(tot, 1)),
                format!("≤ 0,9 · Q a vuoto = {} kvar", num(q_max, 1)),
                "CEI EN 60831",
                "Se i condensatori danno più reattiva di quella a vuoto, alla disinserzione il \
                 motore che rallenta si autoeccita e genera sovratensioni.",
            ));
        }

        let mut req = Vec::new();
        req.push(Requirement::new(
            "Motore",
            format!(
                "Asincrono trifase 4 poli IE3, {} kW, In {} A, η {} %, cos φ {}",
                num(d.kw, if d.kw.fract() == 0.0 { 0 } else { 1 }),
                num(i_n, 1),
                num(d.efficiency * 100.0, 1),
                num(d.pf, 2)
            ),
            "IEC 60034-30-1 · Reg. UE 2019/1781",
        ));
        if self.start == Start::StarDelta {
            req.push(Requirement::new(
                "Interruttore di linea e relè termico",
                format!(
                    "Salvamotore o interruttore magnetico da {} A sulla linea (Icu ≥ {} kA); \
                     relè termico sui rami del triangolo regolato a {} A (In/√3)",
                    num(i_breaker, 1),
                    num(icu.unwrap_or(100.0), 0),
                    num(ir, 1)
                ),
                "CEI EN 60947-2 · 60947-4-1",
            ));
        } else if i_breaker <= MPCB_MAX && self.start != Start::Inverter {
            req.push(Requirement::new(
                "Interruttore salvamotore",
                format!(
                    "Campo termico attorno a {} A, magnetico fisso circa 13 Ir, Icu ≥ {} kA",
                    num(ir, 1),
                    num(icu.unwrap_or(100.0), 0)
                ),
                "CEI EN 60947-2 · 60947-4-1",
            ));
        } else {
            req.push(Requirement::new(
                if self.start == Start::Inverter {
                    "Interruttore a monte dell'inverter"
                } else {
                    "Interruttore scatolato solo magnetico + relè termico"
                },
                format!(
                    "{} A, Icu ≥ {} kA{}",
                    num(breaker, 0),
                    num(icu.unwrap_or(100.0), 0),
                    if self.start == Start::Inverter {
                        " (o fusibili ultrarapidi indicati dal costruttore)".to_string()
                    } else {
                        format!(", relè termico classe 10 regolato a {} A", num(ir, 1))
                    }
                ),
                "CEI EN 60947-2",
            ));
        }
        for (n, a) in &contactors {
            req.push(Requirement::new(
                format!("Contattore {n}"),
                format!("{} A in AC-3", num(*a, 0)),
                "CEI EN 60947-4-1",
            ));
        }
        req.push(Requirement::new(
            "Coordinamento",
            "Tipo 2 tra interruttore, contattore e relè, dalle tabelle del costruttore",
            "CEI EN 60947-4-1",
        ));
        match self.start {
            Start::SoftStarter => req.push(Requirement::new(
                "Avviatore statico",
                format!(
                    "≥ {} A, limite di corrente {} In, rampa 5–15 s",
                    num(i_n, 0),
                    num(self.soft_limit, 1)
                ),
                "CEI EN 60947-4-2",
            )),
            Start::Inverter => {
                req.push(Requirement::new(
                    "Inverter",
                    format!(
                        "≥ {} kW, {} A in uscita, filtro EMC categoria C2 o C3",
                        num(d.kw, 1),
                        num(i_n * 1.1, 0)
                    ),
                    "CEI EN 61800-3 · 61800-5-1",
                ));
                req.push(Requirement::new(
                    "Cavo motore",
                    "Schermato e simmetrico, schermo collegato a 360° alle due estremità",
                    "CEI EN 61800-3",
                ));
                req.push(Requirement::new(
                    "Differenziale (se serve)",
                    "Tipo B, perché l'inverter trifase può dare correnti di guasto continue",
                    "CEI 64-8",
                ));
            }
            _ => {}
        }
        if let Some(parts) = &capacitor {
            if !parts.is_empty() {
                req.push(Requirement::new(
                    "Condensatori di rifasamento",
                    format!(
                        "{} kvar a 400 V ({}), a valle del contattore di linea",
                        num(parts.iter().sum::<f64>(), 1),
                        parts
                            .iter()
                            .map(|v| num(*v, 1))
                            .collect::<Vec<_>>()
                            .join(" + ")
                    ),
                    "CEI EN 60831",
                ));
            }
        }
        req.push(Requirement::new(
            "Arresto di emergenza",
            "Pulsante a fungo rosso su fondo giallo, categoria di arresto 0 o 1",
            "CEI EN 60204-1",
        ));

        FeederReport {
            data: d,
            i_n,
            i_line,
            i_start,
            torque_start: kt,
            ir,
            im,
            breaker,
            icu,
            contactors,
            section: chosen,
            iz: checks_line.iz,
            drop_run: checks_line.drop_pct,
            drop_start,
            icc_end,
            capacitor,
            capacitor_max: q_max,
            pf_after,
            checks,
            requirements: req,
        }
    }

    /// La corrente allo spunto in funzione della velocità (frazione della nominale), in
    /// multipli della corrente nominale: una curva tipica del motore a gabbia, ritagliata
    /// dal tipo di avviamento.
    pub fn start_curve(&self, n: usize) -> Vec<(f64, f64)> {
        let k = self.data().ia_in;
        // Corrente naturale del motore: quasi costante fino alla coppia massima, poi
        // scende verso la nominale vicino al sincronismo.
        let natural = |w: f64| -> f64 {
            if w < 0.8 {
                k * (1.0 - 0.12 * w)
            } else {
                let t = ((w - 0.8) / 0.18).clamp(0.0, 1.0);
                k * 0.904 * (1.0 - t) + 1.0 * t
            }
        };
        (0..n)
            .map(|i| {
                let w = 0.98 * i as f64 / (n - 1).max(1) as f64;
                let y = match self.start {
                    Start::Direct => natural(w),
                    Start::StarDelta => {
                        if w < 0.85 {
                            natural(w) / 3.0
                        } else {
                            natural(w)
                        }
                    }
                    Start::SoftStarter => natural(w).min(self.soft_limit),
                    Start::Inverter => 1.2f64.min(natural(w)).max(1.0),
                };
                (w * 100.0, y)
            })
            .collect()
    }
}

/// La potenza elettrica assorbita (per la relazione).
pub fn input_power(f: &MotorFeeder) -> String {
    let d = f.data();
    power(d.kw * 1e3 / d.efficiency)
}

/// Gli esempi.
pub fn examples() -> Vec<MotorFeeder> {
    vec![
        MotorFeeder {
            name: "Pompa di rilancio".into(),
            kw: 30.0,
            start: Start::StarDelta,
            load: Load::Quadratic,
            soft_limit: 3.5,
            length: 40.0,
            method: Method::Tray,
            icc_ka: 15.0,
            t_amb: 30.0,
            correct: true,
        },
        MotorFeeder {
            name: "Compressore".into(),
            kw: 15.0,
            start: Start::SoftStarter,
            load: Load::Constant,
            soft_limit: 4.0,
            length: 25.0,
            method: Method::Tray,
            icc_ka: 15.0,
            t_amb: 30.0,
            correct: false,
        },
        MotorFeeder {
            name: "Nastro trasportatore".into(),
            kw: 5.5,
            start: Start::Inverter,
            load: Load::Constant,
            soft_limit: 3.5,
            length: 60.0,
            method: Method::Tray,
            icc_ka: 15.0,
            t_amb: 30.0,
            correct: false,
        },
        MotorFeeder {
            name: "Ventilatore di estrazione".into(),
            kw: 7.5,
            start: Start::Direct,
            load: Load::Quadratic,
            soft_limit: 3.5,
            length: 30.0,
            method: Method::Tray,
            icc_ka: 15.0,
            t_amb: 30.0,
            correct: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrente_nominale_di_un_7_5_kw() {
        let f = &examples()[3];
        // 7,5 kW IE3 a 400 V: circa 14 A.
        assert!((f.i_n() - 14.3).abs() < 0.5, "{}", f.i_n());
    }

    #[test]
    fn la_stella_triangolo_divide_per_tre() {
        let mut f = examples()[0].clone();
        f.start = Start::Direct;
        let d = f.report();
        f.start = Start::StarDelta;
        let y = f.report();
        assert!((d.i_start / y.i_start - 3.0).abs() < 1e-9);
        assert!((d.torque_start / y.torque_start - 3.0).abs() < 1e-9);
        assert_eq!(y.contactors.len(), 3);
        assert!(y.ir < d.ir);
    }

    #[test]
    fn gli_esempi_passano() {
        for f in examples() {
            let r = f.report();
            for c in &r.checks {
                assert_ne!(c.status, Status::Fail, "{}: {} {}", f.name, c.what, c.value);
            }
            assert!(r.section.is_some(), "{}", f.name);
        }
    }

    #[test]
    fn niente_condensatori_con_l_inverter() {
        let mut f = examples()[2].clone();
        f.correct = true;
        let r = f.report();
        assert!(r.capacitor.is_none());
        assert!(r
            .checks
            .iter()
            .any(|c| c.status == Status::Fail && c.what.contains("Condensatori")));
    }

    #[test]
    fn il_rifasamento_resta_sotto_la_reattiva_a_vuoto() {
        let r = examples()[0].report();
        let tot: f64 = r.capacitor.clone().unwrap().iter().sum();
        assert!(
            tot > 0.0 && tot <= r.capacitor_max,
            "{tot} {}",
            r.capacitor_max
        );
        assert!(r.pf_after > r.data.pf);
    }

    #[test]
    fn una_linea_lunga_vuole_piu_sezione() {
        let mut f = examples()[3].clone();
        let s1 = f.report().section.unwrap();
        f.length = 200.0;
        let s2 = f.report().section.unwrap();
        assert!(s2 > s1, "{s1} {s2}");
    }
}
