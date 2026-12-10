//! Linee in cavo: portata, caduta di tensione, corto circuito in fondo alla linea e
//! coordinamento con la protezione (CEI 64-8, portate secondo IEC 60364-5-52 e
//! CEI-UNEL 35024/1 per cavi in rame a 30 °C).

use crate::protection::{Device, BREAKER_RATINGS, FUSE_RATINGS};

/// Sezioni commerciali in mm².
pub const SECTIONS: [f64; 12] = [
    1.5, 2.5, 4.0, 6.0, 10.0, 16.0, 25.0, 35.0, 50.0, 70.0, 95.0, 120.0,
];

/// Isolante del cavo: fissa la temperatura massima di servizio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insulation {
    /// PVC, 70 °C (per esempio FS17, N07V-K).
    Pvc,
    /// Gomma EPR o XLPE, 90 °C (per esempio FG16OR16, FG17).
    Epr,
}

impl Insulation {
    pub fn max_temperature(&self) -> f64 {
        match self {
            Insulation::Pvc => 70.0,
            Insulation::Epr => 90.0,
        }
    }

    /// Il coefficiente k della verifica al corto circuito (I²t ≤ k²S²).
    pub fn k(&self) -> f64 {
        match self {
            Insulation::Pvc => 115.0,
            Insulation::Epr => 143.0,
        }
    }
}

/// Modo di posa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// B1: cavi unipolari in tubo su parete o sotto intonaco.
    Conduit,
    /// C: cavo multipolare fissato direttamente su parete.
    Wall,
    /// E: cavo multipolare in aria libera o su passerella forata.
    Tray,
    /// D1: cavo multipolare in tubo interrato (terreno a 20 °C, 2,5 K·m/W).
    Buried,
}

impl Method {
    pub const ALL: [Method; 4] = [Method::Conduit, Method::Wall, Method::Tray, Method::Buried];

    /// La temperatura (dell'aria o del terreno) a cui valgono le portate di tabella.
    pub fn reference_temperature(&self) -> f64 {
        match self {
            Method::Buried => 20.0,
            _ => 30.0,
        }
    }
}

/// Un tipo di cavo da catalogo (sigla CEI-UNEL 35011 e regolamento CPR).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CableType {
    /// La sigla, per esempio "FG16OR16".
    pub code: &'static str,
    /// Tensione nominale U0/U.
    pub voltage: &'static str,
    pub insulation: Insulation,
    /// Ha una guaina esterna (serve per posarlo a vista, su passerella o interrato).
    pub sheathed: bool,
    /// Si trova anche multipolare.
    pub multicore: bool,
    /// Le pose ammesse.
    pub methods: &'static [Method],
    /// A cosa serve, in una riga.
    pub note: &'static str,
}

impl CableType {
    pub fn allows(&self, method: Method) -> bool {
        self.methods.contains(&method)
    }

    /// Il cavo più comune per un isolante e una posa.
    pub fn typical(ins: Insulation, method: Method) -> &'static CableType {
        let code = match (ins, method) {
            (Insulation::Pvc, Method::Conduit) => "FS17",
            (Insulation::Pvc, _) => "FROR",
            (Insulation::Epr, Method::Conduit) => "FG17",
            (Insulation::Epr, _) => "FG16OR16",
        };
        CABLE_TYPES.iter().find(|c| c.code == code).unwrap()
    }
}

const ALL_METHODS: &[Method] = &[Method::Conduit, Method::Wall, Method::Tray, Method::Buried];

/// I cavi da impianto più usati in Italia, in rame.
pub const CABLE_TYPES: [CableType; 7] = [
    CableType {
        code: "FS17",
        voltage: "450/750 V",
        insulation: Insulation::Pvc,
        sheathed: false,
        multicore: false,
        methods: &[Method::Conduit],
        note: "Unipolare senza guaina (ex N07V-K): solo in tubo o canale, in ambienti ordinari.",
    },
    CableType {
        code: "FG17",
        voltage: "450/750 V",
        insulation: Insulation::Epr,
        sheathed: false,
        multicore: false,
        methods: &[Method::Conduit],
        note: "Unipolare senza guaina in gomma HEPR, bassa emissione di fumi: in tubo nei luoghi pubblici.",
    },
    CableType {
        code: "FROR",
        voltage: "450/750 V",
        insulation: Insulation::Pvc,
        sheathed: true,
        multicore: true,
        methods: &[Method::Conduit, Method::Wall, Method::Tray],
        note: "Multipolare con guaina in PVC per interni: a parete, in tubo, su passerella. Non interrato.",
    },
    CableType {
        code: "FG16R16",
        voltage: "0,6/1 kV",
        insulation: Insulation::Epr,
        sheathed: true,
        multicore: false,
        methods: ALL_METHODS,
        note: "Unipolare con guaina (ex FG7R): ovunque, anche in tubo interrato e all'esterno.",
    },
    CableType {
        code: "FG16OR16",
        voltage: "0,6/1 kV",
        insulation: Insulation::Epr,
        sheathed: true,
        multicore: true,
        methods: ALL_METHODS,
        note: "Multipolare con guaina (ex FG7OR): il cavo da esterno e da interrare in tubo.",
    },
    CableType {
        code: "FG18OM16",
        voltage: "0,6/1 kV",
        insulation: Insulation::Epr,
        sheathed: true,
        multicore: true,
        methods: ALL_METHODS,
        note: "Multipolare senza alogeni (guaina M16): per luoghi pubblici e vie di fuga.",
    },
    CableType {
        code: "FG7OR",
        voltage: "0,6/1 kV",
        insulation: Insulation::Epr,
        sheathed: true,
        multicore: true,
        methods: ALL_METHODS,
        note: "Sigla vecchia, prima del regolamento CPR (2017): oggi si compra FG16OR16.",
    },
];

/// Portate in A per le sezioni di [`SECTIONS`], a 30 °C in aria o a 20 °C nel terreno.
fn base_iz(ins: Insulation, method: Method, three_loaded: bool) -> [f64; 12] {
    use Insulation::*;
    use Method::*;
    match (ins, method, three_loaded) {
        (Pvc, Conduit, false) => [
            17.5, 24., 32., 41., 57., 76., 101., 125., 151., 192., 232., 269.,
        ],
        (Pvc, Conduit, true) => [
            15.5, 21., 28., 36., 50., 68., 89., 110., 134., 171., 207., 239.,
        ],
        (Pvc, Wall, false) => [
            19.5, 27., 36., 46., 63., 85., 112., 138., 168., 213., 258., 299.,
        ],
        (Pvc, Wall, true) => [
            17.5, 24., 32., 41., 57., 76., 96., 119., 144., 184., 223., 259.,
        ],
        (Pvc, Tray, false) => [
            22., 30., 40., 51., 70., 94., 119., 148., 180., 232., 282., 328.,
        ],
        (Pvc, Tray, true) => [
            18.5, 25., 34., 43., 60., 80., 101., 126., 153., 196., 238., 276.,
        ],
        (Epr, Conduit, false) => [
            23., 31., 42., 54., 75., 100., 133., 164., 198., 253., 306., 354.,
        ],
        (Epr, Conduit, true) => [
            20., 28., 37., 48., 66., 88., 117., 144., 175., 222., 269., 312.,
        ],
        (Epr, Wall, false) => [
            24., 33., 45., 58., 80., 107., 138., 171., 209., 269., 328., 382.,
        ],
        (Epr, Wall, true) => [
            22., 30., 40., 52., 71., 96., 119., 147., 179., 229., 278., 322.,
        ],
        (Epr, Tray, false) => [
            26., 36., 49., 63., 86., 115., 149., 185., 225., 289., 352., 410.,
        ],
        (Epr, Tray, true) => [
            23., 32., 42., 54., 75., 100., 127., 158., 192., 246., 298., 346.,
        ],
        (Pvc, Buried, false) => [
            22., 29., 37., 46., 60., 78., 99., 119., 140., 173., 204., 231.,
        ],
        (Pvc, Buried, true) => [
            18., 24., 30., 38., 50., 64., 82., 98., 116., 143., 169., 192.,
        ],
        (Epr, Buried, false) => [
            25., 33., 43., 53., 71., 91., 116., 139., 164., 203., 239., 271.,
        ],
        (Epr, Buried, true) => [
            21., 28., 36., 44., 58., 75., 96., 115., 135., 167., 197., 223.,
        ],
    }
}

/// Fattore di correzione per la temperatura ambiente (aria a 30 °C di riferimento).
pub fn temperature_factor(ins: Insulation, t_amb: f64) -> f64 {
    temperature_factor_ref(ins, t_amb, 30.0)
}

/// Fattore di correzione rispetto a una temperatura di riferimento: 30 °C in aria,
/// 20 °C per il terreno.
pub fn temperature_factor_ref(ins: Insulation, t_amb: f64, t_ref: f64) -> f64 {
    let tmax = ins.max_temperature();
    // k = √((θmax − θa)/(θmax − θref)): è la formula da cui vengono le tabelle.
    ((tmax - t_amb) / (tmax - t_ref)).max(0.0).sqrt()
}

/// Fattore di correzione per più circuiti raggruppati (in fascio o in tubo).
pub fn grouping_factor(circuits: u32) -> f64 {
    match circuits {
        0 | 1 => 1.0,
        2 => 0.80,
        3 => 0.70,
        4 => 0.65,
        5 => 0.60,
        6 => 0.57,
        7 => 0.54,
        8 => 0.52,
        _ => 0.50,
    }
}

/// Resistività del rame a 20 °C, in Ω·mm²/m.
const RHO20: f64 = 0.017_241;
/// Reattanza tipica di un cavo in bassa tensione, in Ω/m.
const X_PER_M: f64 = 0.08e-3;

/// Una linea da verificare.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Trifase a 400 V (vero) o monofase a 230 V.
    pub three_phase: bool,
    /// Corrente d'impiego, in A.
    pub ib: f64,
    pub pf: f64,
    /// Lunghezza, in m.
    pub length: f64,
    pub section: f64,
    pub insulation: Insulation,
    pub method: Method,
    pub t_amb: f64,
    pub circuits: u32,
}

/// L'esito di una verifica.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Checks {
    pub iz: f64,
    /// Ib ≤ In ≤ Iz.
    pub coordination: bool,
    /// I2 ≤ 1,45 Iz.
    pub overload: bool,
    pub drop_pct: f64,
    pub drop_ok: bool,
    /// Corrente di corto circuito minima in fondo alla linea (fase-neutro), in A.
    pub icc_end: f64,
    /// Interviene entro 0,1 s (magnetico) con il corto in fondo alla linea.
    pub fast_trip: bool,
    /// Energia passante: il cavo resiste fino all'intervento.
    pub thermal_ok: bool,
    /// Il tempo che il cavo regge con icc_end, in s.
    pub withstand: f64,
}

/// Limite consigliato della caduta di tensione (CEI 64-8, 525).
pub const DROP_LIMIT_PCT: f64 = 4.0;

impl Line {
    pub fn u0(&self) -> f64 {
        230.0
    }

    pub fn voltage(&self) -> f64 {
        if self.three_phase {
            400.0
        } else {
            230.0
        }
    }

    pub fn iz(&self) -> f64 {
        let i = SECTIONS
            .iter()
            .position(|s| (*s - self.section).abs() < 1e-9)
            .unwrap_or(0);
        base_iz(self.insulation, self.method, self.three_phase)[i]
            * self.temperature_factor()
            * grouping_factor(self.circuits)
    }

    /// Correzione per la temperatura, riferita all'aria o al terreno secondo la posa.
    pub fn temperature_factor(&self) -> f64 {
        temperature_factor_ref(
            self.insulation,
            self.t_amb,
            self.method.reference_temperature(),
        )
    }

    /// Resistenza di un conduttore alla temperatura di servizio, in Ω/m.
    fn r_per_m(&self) -> f64 {
        RHO20 * (1.0 + 0.003_93 * (self.insulation.max_temperature() - 20.0)) / self.section
    }

    /// Caduta di tensione percentuale: ΔV = k·L·Ib·(R cos φ + X sin φ), con k = 2 in
    /// monofase (andata e ritorno) e √3 in trifase.
    pub fn drop_pct(&self) -> f64 {
        let k = if self.three_phase { 3f64.sqrt() } else { 2.0 };
        let sin = (1.0 - self.pf * self.pf).max(0.0).sqrt();
        let dv = k * self.length * self.ib * (self.r_per_m() * self.pf + X_PER_M * sin);
        dv / self.voltage() * 100.0
    }

    /// Caduta di tensione percentuale con una corrente diversa da Ib, per esempio lo
    /// spunto di un motore all'avviamento (stesso cos φ, stima prudente).
    pub fn drop_pct_at(&self, current: f64) -> f64 {
        Line {
            ib: current,
            ..*self
        }
        .drop_pct()
    }

    /// Corrente di corto circuito minima in fondo alla linea, tra fase e neutro (o fase e
    /// protezione), con la formula convenzionale della CEI 64-8: tensione all'80 % e
    /// resistenza dei conduttori aumentata del 50 % per il riscaldamento.
    pub fn icc_end(&self) -> f64 {
        0.8 * self.u0() / (1.5 * RHO20 * 2.0 * self.length / self.section)
    }

    pub fn check(&self, device: &Device) -> Checks {
        let iz = self.iz();
        let in_ = device.rating();
        let icc = self.icc_end();
        let k_s = self.insulation.k() * self.section;
        let withstand = (k_s / icc).powi(2);
        let t_trip = device.max_time(icc);
        let drop_pct = self.drop_pct();
        Checks {
            iz,
            coordination: self.ib <= in_ && in_ <= iz,
            overload: device.conventional_trip() <= 1.45 * iz,
            drop_pct,
            drop_ok: drop_pct <= DROP_LIMIT_PCT,
            icc_end: icc,
            fast_trip: t_trip <= 0.1,
            thermal_ok: t_trip <= withstand,
            withstand,
        }
    }
}

/// La scelta automatica: la sezione più piccola e la protezione che superano tutte le
/// verifiche. `fuse` sceglie tra fusibili e interruttori con la curva data.
pub fn design(line: &Line, make: impl Fn(f64) -> Device, fuse: bool) -> Option<(f64, Device)> {
    let ratings: &[f64] = if fuse {
        &FUSE_RATINGS
    } else {
        &BREAKER_RATINGS
    };
    for s in SECTIONS {
        let l = Line {
            section: s,
            ..*line
        };
        for r in ratings {
            if *r < line.ib {
                continue;
            }
            let d = make(*r);
            let c = l.check(&d);
            if c.coordination && c.overload && c.drop_ok && c.thermal_ok {
                return Some((s, d));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protection::Curve;

    fn presa() -> Line {
        Line {
            three_phase: false,
            ib: 16.0,
            pf: 0.95,
            length: 25.0,
            section: 2.5,
            insulation: Insulation::Pvc,
            method: Method::Conduit,
            t_amb: 30.0,
            circuits: 1,
        }
    }

    #[test]
    fn una_linea_prese_da_2_5_con_16_a() {
        let l = presa();
        let d = Device::Breaker {
            rating: 16.0,
            curve: Curve::C,
        };
        let c = l.check(&d);
        assert!((c.iz - 24.0).abs() < 1e-9);
        assert!(c.coordination && c.overload);
        // Circa 2,7 % su 25 m.
        assert!(c.drop_pct > 2.0 && c.drop_pct < 3.5, "{}", c.drop_pct);
        assert!(c.fast_trip, "Icc fine linea {}", c.icc_end);
    }

    #[test]
    fn il_fusibile_vuole_piu_margine() {
        let l = Line {
            ib: 20.0,
            ..presa()
        };
        // 2,5 mm² regge 24 A: un fusibile da 20 A ha I2 = 32 A < 1,45·24 = 34,8 A.
        let c = l.check(&Device::Fuse { rating: 20.0 });
        assert!(c.overload);
        let l = Line {
            ib: 24.0,
            ..presa()
        };
        let c = l.check(&Device::Fuse { rating: 25.0 });
        assert!(!c.coordination || !c.overload);
    }

    #[test]
    fn il_cancello_a_500_m_vuole_10_mm2() {
        // 800 W monofase, cos φ 0,9, 500 m in tubo interrato: Ib ≈ 3,9 A.
        let l = Line {
            three_phase: false,
            ib: 800.0 / (230.0 * 0.9),
            pf: 0.9,
            length: 500.0,
            section: 6.0,
            insulation: Insulation::Epr,
            method: Method::Buried,
            t_amb: 20.0,
            circuits: 1,
        };
        assert!(l.drop_pct() > 4.0, "6 mm²: {}", l.drop_pct());
        let l10 = Line { section: 10.0, ..l };
        assert!(l10.drop_pct() < 4.0, "10 mm²: {}", l10.drop_pct());
        assert!((l10.iz() - 71.0).abs() < 1e-9);
        let make = |r| Device::Breaker {
            rating: r,
            curve: Curve::C,
        };
        let (s, _) = design(&l, make, false).unwrap();
        assert_eq!(s, 10.0);
        // Lo spunto pesa sulla caduta in proporzione alla corrente.
        assert!((l10.drop_pct_at(2.0 * l10.ib) - 2.0 * l10.drop_pct()).abs() < 1e-9);
    }

    #[test]
    fn i_cavi_senza_guaina_non_si_interrano() {
        let fs17 = CableType::typical(Insulation::Pvc, Method::Conduit);
        assert_eq!(fs17.code, "FS17");
        assert!(!fs17.allows(Method::Buried));
        let fg = CableType::typical(Insulation::Epr, Method::Buried);
        assert_eq!(fg.code, "FG16OR16");
        assert!(fg.allows(Method::Buried));
        for c in CABLE_TYPES {
            assert_eq!(
                c.allows(Method::Buried),
                c.sheathed && c.voltage == "0,6/1 kV"
            );
        }
    }

    #[test]
    fn interrato_si_corregge_a_20_gradi() {
        let l = Line {
            three_phase: false,
            ib: 10.0,
            pf: 1.0,
            length: 10.0,
            section: 2.5,
            insulation: Insulation::Pvc,
            method: Method::Buried,
            t_amb: 20.0,
            circuits: 1,
        };
        assert!((l.temperature_factor() - 1.0).abs() < 1e-12);
        assert!((l.iz() - 29.0).abs() < 1e-9);
    }

    #[test]
    fn temperatura_e_raggruppamento() {
        assert!((temperature_factor(Insulation::Pvc, 40.0) - 0.866).abs() < 0.01);
        assert!((temperature_factor(Insulation::Epr, 40.0) - 0.913).abs() < 0.01);
        assert_eq!(grouping_factor(3), 0.70);
    }

    #[test]
    fn la_progettazione_allunga_la_sezione_con_la_distanza() {
        let make = |r| Device::Breaker {
            rating: r,
            curve: Curve::C,
        };
        let (s_short, _) = design(&presa(), make, false).unwrap();
        let long = Line {
            length: 80.0,
            ..presa()
        };
        let (s_long, _) = design(&long, make, false).unwrap();
        assert!(s_long > s_short, "{s_short} {s_long}");
    }
}
