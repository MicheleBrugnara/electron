//! Cabina di trasformazione MT/BT di un utente, secondo la regola tecnica CEI 0-16.
//!
//! Dal carico si sceglie il trasformatore; dalla rete del distributore (tensione e
//! corrente di corto dichiarate) e dal trasformatore si ricava il corto circuito sulle
//! sbarre di bassa tensione, che fissa il potere di interruzione degli interruttori. In
//! media tensione il dispositivo generale (DG) con la protezione generale (PG) deve
//! restare entro le soglie del distributore senza aprire con la corrente di
//! magnetizzazione del trasformatore; l'impianto di terra deve tenere la tensione di
//! contatto entro i limiti della CEI EN 50522.

use electron_power::correction::{choose, reactive_to_compensate};

use crate::{current, next_size, num, power, qty, Check, Requirement, Status};

/// Potenze nominali unificate dei trasformatori, in kVA.
pub const SIZES: [f64; 13] = [
    100.0, 160.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0,
];

/// Interruttori generali di bassa tensione (scatolati e aperti), in A.
pub const LV_BREAKERS: [f64; 12] = [
    160.0, 250.0, 400.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3200.0, 4000.0,
];

/// Poteri di interruzione Icu in commercio a 400 V, in kA.
pub const ICU: [f64; 9] = [16.0, 25.0, 36.0, 50.0, 65.0, 70.0, 85.0, 100.0, 150.0];

/// Gradini delle batterie di rifasamento automatiche, in kvar.
pub const BANKS: [f64; 14] = [
    25.0, 50.0, 75.0, 100.0, 125.0, 150.0, 200.0, 250.0, 300.0, 350.0, 400.0, 500.0, 600.0, 800.0,
];

/// Condensatori fissi per la magnetizzazione del trasformatore, in kvar.
pub const FIXED_KVAR: [f64; 10] = [2.5, 5.0, 7.5, 10.0, 12.5, 15.0, 20.0, 25.0, 30.0, 40.0];

/// Tensione concatenata della bassa tensione, in V.
pub const U2: f64 = 400.0;
/// Fattore di tensione per il corto massimo (IEC 60909, bassa tensione con tolleranza
/// del 10 %).
const C_MAX: f64 = 1.1;

/// Isolamento del trasformatore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// In olio minerale (o estere), con fossa di raccolta.
    Oil,
    /// A secco, inglobato in resina: va bene dentro gli edifici.
    Resin,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Resin, Kind::Oil];

    pub fn label(&self) -> &'static str {
        match self {
            Kind::Oil => "In olio",
            Kind::Resin => "In resina (a secco)",
        }
    }
}

/// Le perdite massime ammesse dal regolamento Ecodesign (UE 548/2014, livello 2 dal
/// 2021): a vuoto P0 e a carico nominale Pk, in W.
pub fn losses(kind: Kind, sn_kva: f64) -> (f64, f64) {
    // (kVA, P0, Pk)
    let table: &[(f64, f64, f64)] = match kind {
        Kind::Oil => &[
            (100.0, 130.0, 1250.0),
            (160.0, 189.0, 1750.0),
            (250.0, 270.0, 2350.0),
            (315.0, 324.0, 2800.0),
            (400.0, 387.0, 3250.0),
            (500.0, 459.0, 3900.0),
            (630.0, 540.0, 4600.0),
            (800.0, 585.0, 6000.0),
            (1000.0, 693.0, 7600.0),
            (1250.0, 855.0, 9500.0),
            (1600.0, 1080.0, 12000.0),
            (2000.0, 1305.0, 15000.0),
            (2500.0, 1575.0, 18500.0),
        ],
        Kind::Resin => &[
            (100.0, 280.0, 1800.0),
            (160.0, 400.0, 2600.0),
            (250.0, 520.0, 3400.0),
            (315.0, 615.0, 3950.0),
            (400.0, 750.0, 4500.0),
            (500.0, 900.0, 5500.0),
            (630.0, 1100.0, 7100.0),
            (800.0, 1300.0, 8000.0),
            (1000.0, 1550.0, 9000.0),
            (1250.0, 1800.0, 11000.0),
            (1600.0, 2200.0, 13000.0),
            (2000.0, 2600.0, 16000.0),
            (2500.0, 3100.0, 19000.0),
        ],
    };
    let i = table
        .iter()
        .position(|r| r.0 >= sn_kva - 1e-9)
        .unwrap_or(table.len() - 1);
    (table[i].1, table[i].2)
}

/// Tensione di corto circuito tipica: 4 % fino a 630 kVA, 6 % oltre.
pub fn ucc_pct(sn_kva: f64) -> f64 {
    if sn_kva <= 630.0 {
        4.0
    } else {
        6.0
    }
}

/// La tensione di contatto ammissibile UTp in funzione della durata del guasto (CEI EN
/// 50522, allegato B), in V.
pub fn touch_voltage_limit(t: f64) -> f64 {
    const T: [(f64, f64); 8] = [
        (0.05, 716.0),
        (0.1, 654.0),
        (0.2, 537.0),
        (0.5, 220.0),
        (1.0, 117.0),
        (2.0, 96.0),
        (5.0, 86.0),
        (10.0, 85.0),
    ];
    if t <= T[0].0 {
        return T[0].1;
    }
    if t > 10.0 {
        return 80.0;
    }
    let i = T
        .iter()
        .position(|r| r.0 >= t)
        .unwrap_or(T.len() - 1)
        .max(1);
    let (t0, u0) = T[i - 1];
    let (t1, u1) = T[i];
    let k = (t.ln() - t0.ln()) / (t1.ln() - t0.ln());
    u0 + k * (u1 - u0)
}

/// Le soglie della protezione generale (PG) che il distributore chiede di solito
/// (CEI 0-16): corrente e tempo massimi.
pub const PG_I2: f64 = 250.0;
pub const PG_T2: f64 = 0.5;
pub const PG_I3: f64 = 600.0;
pub const PG_T3: f64 = 0.12;

/// La cabina e il suo carico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Substation {
    /// Tensione della rete MT, in kV (15 o 20 in Italia).
    pub mv_kv: f64,
    /// Corrente di corto trifase dichiarata dal distributore nel punto di consegna, in kA.
    pub icc_mv_ka: f64,
    pub kind: Kind,
    /// Potenza installata dei carichi, in kW.
    pub load_kw: f64,
    /// Coefficiente di contemporaneità e utilizzo.
    pub demand: f64,
    /// Fattore di potenza medio dei carichi, prima del rifasamento.
    pub pf: f64,
    /// Fattore di potenza dopo il rifasamento.
    pub pf_target: f64,
    /// Riserva per gli ampliamenti, come frazione (0,2 = 20 %).
    pub margin: f64,
    /// Trasformatore scelto a mano (None: il più piccolo che basta).
    pub sn_kva: Option<f64>,
    /// Corrente di guasto a terra e tempo di eliminazione dichiarati dal distributore.
    pub ie: f64,
    pub tf: f64,
    /// Resistenza di terra della cabina, in Ω.
    pub re: f64,
    /// Ore equivalenti di funzionamento a pieno carico in un anno.
    pub hours: f64,
}

impl Default for Substation {
    fn default() -> Self {
        Substation {
            mv_kv: 20.0,
            icc_mv_ka: 12.5,
            kind: Kind::Resin,
            load_kw: 600.0,
            demand: 0.7,
            pf: 0.8,
            pf_target: 0.95,
            margin: 0.2,
            sn_kva: None,
            ie: 50.0,
            tf: 10.5,
            re: 1.2,
            hours: 4000.0,
        }
    }
}

/// Le soglie della protezione generale proposte.
#[derive(Debug, Clone, PartialEq)]
pub struct PgSetting {
    pub name: &'static str,
    pub current: String,
    pub time: String,
    pub note: &'static str,
}

/// L'esito del progetto della cabina.
#[derive(Debug, Clone, PartialEq)]
pub struct SubstationReport {
    /// Potenza contemporanea con la riserva, in W, e potenza apparente dopo il
    /// rifasamento, in VA.
    pub p_design: f64,
    pub s_design: f64,
    pub sn_kva: f64,
    pub load_factor: f64,
    pub ucc_pct: f64,
    pub p0: f64,
    pub pk: f64,
    /// Correnti nominali primaria e secondaria, in A.
    pub i1n: f64,
    pub i2n: f64,
    /// Corto trifase massimo sulle sbarre BT e valore di picco, in A.
    pub ik3: f64,
    pub ip: f64,
    /// Lo stesso corto visto dal lato MT, in A.
    pub ik3_on_mv: f64,
    pub lv_breaker: Option<f64>,
    pub icu: Option<f64>,
    /// Corrente di inserzione (valore efficace equivalente) a 0,12 s e a 0,5 s, in A.
    pub inrush_t3: f64,
    pub inrush_t2: f64,
    pub pg: Vec<PgSetting>,
    /// Rifasamento: reattiva dei carichi, batteria automatica e fissa, in kvar.
    pub q_load_kvar: f64,
    pub bank_kvar: f64,
    pub bank_parts: Vec<f64>,
    pub fixed_kvar: f64,
    /// Terra: tensione totale di terra e limite.
    pub ue: f64,
    pub utp: f64,
    pub re_max: f64,
    /// Perdite del trasformatore al carico di progetto, rendimento ed energia persa in un
    /// anno.
    pub loss_w: f64,
    pub efficiency: f64,
    pub loss_kwh_year: f64,
    pub checks: Vec<Check>,
    pub requirements: Vec<Requirement>,
}

impl Substation {
    /// Potenza attiva di progetto: contemporanea, con la riserva, in W.
    pub fn p_design(&self) -> f64 {
        self.load_kw * 1e3 * self.demand * (1.0 + self.margin)
    }

    /// Il trasformatore: quello scelto, o il più piccolo che regge il carico rifasato.
    pub fn sn(&self) -> f64 {
        self.sn_kva.unwrap_or_else(|| {
            let s = self.p_design() / self.pf_target / 1e3;
            next_size(&SIZES, s).unwrap_or(SIZES[SIZES.len() - 1])
        })
    }

    /// Corrente di inserzione del trasformatore all'istante `t`: picco di circa 12 In
    /// per i piccoli e 9 In per i grandi, che si smorza con una costante di tempo da 0,15
    /// a 0,35 s (stima, i valori veri sono del costruttore).
    pub fn inrush(&self, t: f64) -> f64 {
        let sn = self.sn();
        let (k, tau) = if sn <= 630.0 {
            (12.0, 0.15)
        } else if sn <= 1600.0 {
            (10.0, 0.25)
        } else {
            (9.0, 0.35)
        };
        let i1n = sn * 1e3 / (3f64.sqrt() * self.mv_kv * 1e3);
        k * i1n / 2f64.sqrt() * (-t / tau).exp()
    }

    /// Il rendimento del trasformatore al carico `x` (frazione di Sn) con cos φ = `pf`.
    pub fn efficiency(&self, x: f64, pf: f64) -> f64 {
        let (p0, pk) = losses(self.kind, self.sn());
        let p = x * self.sn() * 1e3 * pf;
        if p <= 0.0 {
            return 0.0;
        }
        p / (p + p0 + pk * x * x)
    }

    pub fn report(&self) -> SubstationReport {
        let sn = self.sn();
        let sn_va = sn * 1e3;
        let p = self.p_design();
        let s = p / self.pf_target;
        let x = s / sn_va;
        let ucc = ucc_pct(sn);
        let (p0, pk) = losses(self.kind, sn);
        let i1n = sn_va / (3f64.sqrt() * self.mv_kv * 1e3);
        let i2n = sn_va / (3f64.sqrt() * U2);

        // Corto sulle sbarre BT (IEC 60909): rete MT riportata in BT più trasformatore.
        let sk = 3f64.sqrt() * self.mv_kv * 1e3 * self.icc_mv_ka * 1e3;
        let zq = C_MAX * U2 * U2 / sk;
        let (xq, rq) = (0.995 * zq, 0.0995 * zq);
        let zt = ucc / 100.0 * U2 * U2 / sn_va;
        let rt = pk * U2 * U2 / (sn_va * sn_va);
        let xt = (zt * zt - rt * rt).max(0.0).sqrt();
        let (r, xx) = (rq + rt, xq + xt);
        let z = (r * r + xx * xx).sqrt();
        let ik3 = C_MAX * U2 / (3f64.sqrt() * z);
        let kappa = 1.02 + 0.98 * (-3.0 * r / xx).exp();
        let ip = kappa * 2f64.sqrt() * ik3;
        let ik3_on_mv = ik3 * U2 / (self.mv_kv * 1e3);
        let lv_breaker = next_size(&LV_BREAKERS, i2n);
        let icu = next_size(&ICU, ik3 / 1e3);

        let inrush_t3 = self.inrush(PG_T3);
        let inrush_t2 = self.inrush(PG_T2);
        let i_51 = (1.2 * i1n).ceil();
        let pg = vec![
            PgSetting {
                name: "51.S1 sovraccarico (I>)",
                current: format!("{} A", num(i_51, 0)),
                time: "a tempo dipendente".into(),
                note: "Scelta dell'utente: circa 1,2 volte la corrente nominale del trasformatore.",
            },
            PgSetting {
                name: "51.S2 corto a tempo breve (I>>)",
                current: format!("≤ {} A", num(PG_I2, 0)),
                time: format!("≤ {} s", num(PG_T2, 1)),
                note: "Limite del distributore: deve restare sopra la corrente di inserzione.",
            },
            PgSetting {
                name: "50.S3 corto istantaneo (I>>>)",
                current: format!("≤ {} A", num(PG_I3, 0)),
                time: format!("≤ {} s", num(PG_T3, 2)),
                note: "Limite del distributore.",
            },
            PgSetting {
                name: "51N.S1 guasto a terra (Io>)",
                current: "2 A".into(),
                time: "0,45 s".into(),
                note: "Con neutro compensato il distributore chiede anche la 67N direzionale.",
            },
        ];

        // Rifasamento.
        let p_load = p;
        let q_load = p_load * self.pf.clamp(0.1, 1.0).acos().tan();
        let qc = reactive_to_compensate(p_load, q_load, self.pf_target) / 1e3;
        let bank = choose(qc, &BANKS);
        let i0 = if sn <= 630.0 { 0.02 } else { 0.015 };
        let fixed = next_size(&FIXED_KVAR, i0 * sn).unwrap_or(FIXED_KVAR[FIXED_KVAR.len() - 1]);

        // Terra.
        let ue = self.re * self.ie;
        let utp = touch_voltage_limit(self.tf);

        // Perdite.
        let loss_w = p0 + pk * x * x;
        let eff = self.efficiency(x, self.pf_target);
        let loss_kwh = (p0 * 8760.0 + pk * x * x * self.hours) / 1e3;

        let mut checks = Vec::new();
        checks.push(Check::pass(
            x <= 1.0,
            "Carico del trasformatore",
            format!("{} % di {} kVA", num(x * 100.0, 0), num(sn, 0)),
            "≤ 100 %",
            "CEI EN 60076",
            "Potenza contemporanea, con la riserva e dopo il rifasamento.",
        ));
        if x < 0.3 {
            checks.push(Check::new(
                "Trasformatore sovradimensionato",
                format!("{} %", num(x * 100.0, 0)),
                "≥ 30 %",
                "Buona pratica",
                Status::Warn,
                "A carico basso pesano le perdite a vuoto, che si pagano tutto l'anno.",
            ));
        }
        checks.push(Check::new(
            "Connessione in media tensione",
            power(p),
            "di norma oltre 100 kW",
            "CEI 0-16",
            if p >= 100e3 { Status::Ok } else { Status::Warn },
            "Sotto i 100 kW il distributore allaccia di solito in bassa tensione (CEI 0-21).",
        ));
        checks.push(Check::pass(
            lv_breaker.is_some() && icu.is_some(),
            "Interruttore generale BT",
            match (lv_breaker, icu) {
                (Some(b), Some(c)) => format!("{} A, Icu {} kA", num(b, 0), num(c, 0)),
                _ => "fuori gamma".into(),
            },
            format!("In ≥ {} · Icu ≥ {}", current(i2n), current(ik3)),
            "CEI EN 60947-2 · CEI 64-8, 434",
            "Il potere di interruzione deve superare il corto massimo sulle sbarre.",
        ));
        let n_icm = |c: f64| {
            if c > 50.0 {
                2.2
            } else if c > 20.0 {
                2.1
            } else {
                2.0
            }
        };
        let icm_ok = icu.is_some_and(|c| ip <= c * 1e3 * n_icm(c));
        checks.push(Check::pass(
            icm_ok,
            "Potere di chiusura sul corto (picco)",
            current(ip),
            match icu {
                Some(c) => format!(
                    "Icm = {} × Icu = {}",
                    num(n_icm(c), 1),
                    current(c * 1e3 * n_icm(c))
                ),
                None => "—".into(),
            },
            "CEI EN 60947-2, tab. 2",
            format!(
                "ip = κ·√2·Ik3 con κ = {}: la prima cresta del corto è asimmetrica.",
                num(kappa, 2)
            ),
        ));
        checks.push(Check::pass(
            inrush_t2 < PG_I2 && inrush_t3 < PG_I3,
            "Inserzione del trasformatore senza scatto della PG",
            format!(
                "{} a 0,12 s · {} a 0,5 s",
                current(inrush_t3),
                current(inrush_t2)
            ),
            format!("< {} A · < {} A", num(PG_I3, 0), num(PG_I2, 0)),
            "CEI 0-16",
            "La corrente di magnetizzazione all'accensione vale molte volte In e si smorza in \
             qualche decimo di secondo (stima).",
        ));
        checks.push(Check::new(
            "Selettività PG / interruttore generale BT",
            format!("{} riportati in MT", current(ik3_on_mv)),
            format!("< {} A (soglia istantanea)", num(PG_I3, 0)),
            "CEI 0-16",
            if ik3_on_mv < PG_I3 {
                Status::Ok
            } else {
                Status::Warn
            },
            if ik3_on_mv < PG_I3 {
                "Con un corto sulle sbarre BT la PG non scatta istantaneamente: apre prima \
                 l'interruttore BT e il resto dello stabilimento resta acceso."
            } else {
                "Un corto sulle sbarre BT fa scattare la soglia istantanea della PG: la \
                 selettività c'è solo se l'interruttore BT apre in meno di 0,12 s."
            },
        ));
        checks.push(Check::new(
            "Tensione totale di terra UE = RE · IE",
            qty(ue, "V"),
            format!("UTp {} con tF {} s", qty(utp, "V"), num(self.tf, 1)),
            "CEI EN 50522 (CEI 99-3)",
            if ue <= utp {
                Status::Ok
            } else {
                Status::Warn
            },
            if ue <= utp {
                "La tensione di terra resta sotto la tensione di contatto ammessa: l'impianto è verificato."
            } else {
                "Oltre UTp servono la misura delle tensioni di contatto e passo e, se occorre, \
                 provvedimenti (anelli equipotenziali, pavimenti isolanti)."
            },
        ));
        checks.push(Check::new(
            "Fattore di potenza dopo il rifasamento",
            num(self.pf_target, 2),
            "≥ 0,95",
            "Regolazione ARERA",
            if self.pf_target >= 0.95 {
                Status::Ok
            } else {
                Status::Warn
            },
            "Sotto 0,95 il distributore fa pagare l'energia reattiva prelevata.",
        ));

        let mut req = vec![
            Requirement::new(
                "Locali di cabina",
                "Locale del distributore, locale misure e locale utente, accessibili dalla strada",
                "CEI 0-16 · CEI EN 61936-1",
            ),
            Requirement::new(
                "Cavo di collegamento",
                "Dal punto di consegna al DG lungo non più di 20 m",
                "CEI 0-16",
            ),
            Requirement::new(
                "Dispositivo generale MT (DG)",
                format!(
                    "Interruttore in SF6 o sottovuoto {} kV, Icu ≥ {} kA, con PG 50/51/51N (67N se richiesta)",
                    num(if self.mv_kv > 20.0 { 36.0 } else { 24.0 }, 0),
                    num(self.icc_mv_ka.max(12.5), 1)
                ),
                "CEI 0-16",
            ),
            Requirement::new(
                "Trasformatore",
                format!(
                    "{} {} kVA, {}/0,4 kV, Dyn11, ucc {} %, P0 ≤ {} W, Pk ≤ {} W",
                    self.kind.label(),
                    num(sn, 0),
                    num(self.mv_kv, 0),
                    num(ucc, 0),
                    num(p0, 0),
                    num(pk, 0)
                ),
                "CEI EN 60076 · UE 548/2014",
            ),
            Requirement::new(
                "Protezione del trasformatore",
                match self.kind {
                    Kind::Resin => "Centralina termometrica con sonde PT100 negli avvolgimenti (allarme e scatto)",
                    Kind::Oil => "Relè Buchholz o dispositivo integrato (DGPT2) e termometro, con fossa di raccolta dell'olio",
                },
                "CEI EN 61936-1",
            ),
        ];
        if let (Some(b), Some(c)) = (lv_breaker, icu) {
            req.push(Requirement::new(
                "Interruttore generale BT",
                format!(
                    "{} A, Icu ≥ {} kA a 400 V, sganciatore elettronico LSI",
                    num(b, 0),
                    num(c, 0)
                ),
                "CEI EN 60947-2",
            ));
        }
        req.push(Requirement::new(
            "Rifasamento",
            format!(
                "Fisso {} kvar a vuoto sul trasformatore; automatico {} kvar ({}), con \
                 reattanze di blocco se ci sono molti inverter",
                num(fixed, 1),
                num(bank.total, 0),
                bank.parts
                    .iter()
                    .map(|v| num(*v, 0))
                    .collect::<Vec<_>>()
                    .join(" + ")
            ),
            "CEI EN 61921",
        ));
        req.push(Requirement::new(
            "Impianto di terra",
            format!(
                "Unico per cabina e utenze BT (sistema TN-S), RE ≤ {} con IE {} A",
                qty(utp / self.ie, "Ω"),
                num(self.ie, 0)
            ),
            "CEI EN 50522 · CEI 64-8",
        ));
        req.push(Requirement::new(
            "Verifiche periodiche",
            "Impianto di terra ogni 5 anni (2 negli ambienti a maggior rischio), manutenzione della cabina",
            "DPR 462/01 · CEI 78-17",
        ));

        SubstationReport {
            p_design: p,
            s_design: s,
            sn_kva: sn,
            load_factor: x,
            ucc_pct: ucc,
            p0,
            pk,
            i1n,
            i2n,
            ik3,
            ip,
            ik3_on_mv,
            lv_breaker,
            icu,
            inrush_t3,
            inrush_t2,
            pg,
            q_load_kvar: q_load / 1e3,
            bank_kvar: bank.total,
            bank_parts: bank.parts,
            fixed_kvar: fixed,
            ue,
            utp,
            re_max: utp / self.ie,
            loss_w,
            efficiency: eff,
            loss_kwh_year: loss_kwh,
            checks,
            requirements: req,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sceglie_il_trasformatore_che_basta() {
        let c = Substation::default();
        // 600 kW × 0,7 × 1,2 / 0,95 = 530 kVA → 630 kVA.
        assert_eq!(c.sn(), 630.0);
        let r = c.report();
        assert!(r.load_factor > 0.8 && r.load_factor <= 1.0);
    }

    #[test]
    fn corto_sulle_sbarre_di_un_630_kva() {
        let c = Substation {
            kind: Kind::Oil,
            ..Substation::default()
        };
        let r = c.report();
        // Circa 22–25 kA con ucc 4 %.
        assert!(r.ik3 > 21e3 && r.ik3 < 26e3, "{}", r.ik3);
        assert_eq!(r.icu, Some(25.0));
        assert!(r.ip > 2.0 * r.ik3);
        assert_eq!(r.lv_breaker, Some(1000.0));
    }

    #[test]
    fn tensione_di_contatto_ammissibile() {
        assert_eq!(touch_voltage_limit(10.0), 85.0);
        assert_eq!(touch_voltage_limit(20.0), 80.0);
        assert!((touch_voltage_limit(1.0) - 117.0).abs() < 1e-9);
        let u = touch_voltage_limit(0.7);
        assert!(u > 117.0 && u < 220.0);
    }

    #[test]
    fn la_cabina_di_esempio_passa() {
        let r = Substation::default().report();
        for c in &r.checks {
            assert_ne!(c.status, Status::Fail, "{} {}", c.what, c.value);
        }
        assert!(r.bank_kvar > 0.0 && r.fixed_kvar > 0.0);
    }

    #[test]
    fn un_trasformatore_grande_perde_la_selettivita_istantanea() {
        let c = Substation {
            sn_kva: Some(2000.0),
            ..Substation::default()
        };
        let r = c.report();
        assert!(r.ik3_on_mv > PG_I3, "{}", r.ik3_on_mv);
    }

    #[test]
    fn il_rendimento_e_massimo_dove_perdite_uguali() {
        let c = Substation::default();
        let (p0, pk) = losses(c.kind, c.sn());
        let xb = (p0 / pk).sqrt();
        assert!(c.efficiency(xb, 1.0) >= c.efficiency(xb * 0.7, 1.0));
        assert!(c.efficiency(xb, 1.0) >= c.efficiency((xb * 1.3).min(1.0), 1.0));
    }
}
