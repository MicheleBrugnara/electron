//! Il quadro: la fornitura, l'interruttore generale e i circuiti, con le verifiche.

use electron_power::cable::{self, Checks, Insulation, Line, Method};
use electron_power::protection::{max_earth_resistance, selectivity_limit, Curve, Device, RcdKind};

/// Il sistema di distribuzione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Neutro a terra in cabina, masse al dispersore dell'utente (le case).
    Tt,
    /// Neutro e masse collegati in cabina propria (le industrie con cabina MT/BT).
    Tn,
}

/// La fornitura in ingresso al quadro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Supply {
    /// Trifase con neutro a 400 V (vero) o monofase a 230 V.
    pub three_phase: bool,
    pub system: System,
    /// Corrente di corto circuito presunta all'origine, in kA.
    pub icc_ka: f64,
    /// Resistenza di terra dell'impianto (sistema TT), in Ω.
    pub ra: f64,
}

/// Le fasi a cui è collegato un circuito.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    L1,
    L2,
    L3,
    /// Tutte e tre: un carico trifase.
    All,
}

impl Phase {
    pub fn label(&self) -> &'static str {
        match self {
            Phase::L1 => "L1",
            Phase::L2 => "L2",
            Phase::L3 => "L3",
            Phase::All => "L1-L2-L3",
        }
    }
}

/// La classe del differenziale: quali forme d'onda della corrente di guasto vede.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RcdClass {
    /// Solo alternata sinusoidale.
    Ac,
    /// Anche pulsante unidirezionale: elettrodomestici con elettronica.
    A,
    /// Anche a frequenze miste: inverter monofase (lavatrici, condizionatori).
    F,
    /// Anche continua: inverter trifase, colonnine di ricarica.
    B,
}

impl RcdClass {
    pub fn label(&self) -> &'static str {
        match self {
            RcdClass::Ac => "AC",
            RcdClass::A => "A",
            RcdClass::F => "F",
            RcdClass::B => "B",
        }
    }
}

/// Un differenziale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rcd {
    /// Soglia IΔn, in A.
    pub idn: f64,
    pub kind: RcdKind,
    pub class: RcdClass,
}

impl Rcd {
    pub fn label(&self) -> String {
        let idn = if self.idn < 1.0 {
            format!("{} mA", (self.idn * 1000.0).round())
        } else {
            format!("{} A", self.idn)
        };
        format!(
            "{idn} {}{}",
            self.class.label(),
            if self.kind == RcdKind::Selective {
                " S"
            } else {
                ""
            }
        )
    }
}

/// Il tipo di utenza, per il simbolo nello schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadKind {
    Lights,
    Sockets,
    Heater,
    Motor,
    Subboard,
    Generic,
}

impl LoadKind {
    pub const ALL: [LoadKind; 6] = [
        LoadKind::Lights,
        LoadKind::Sockets,
        LoadKind::Heater,
        LoadKind::Motor,
        LoadKind::Subboard,
        LoadKind::Generic,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            LoadKind::Lights => "Luci",
            LoadKind::Sockets => "Prese",
            LoadKind::Heater => "Resistivo",
            LoadKind::Motor => "Motore",
            LoadKind::Subboard => "Sottoquadro",
            LoadKind::Generic => "Altro",
        }
    }
}

/// Un circuito in partenza dal quadro.
#[derive(Debug, Clone, PartialEq)]
pub struct Circuit {
    pub name: String,
    pub kind: LoadKind,
    /// Potenza del carico, in W.
    pub p: f64,
    pub pf: f64,
    pub three_phase: bool,
    pub device: Device,
    pub rcd: Option<Rcd>,
    /// Sezione dei conduttori di fase, in mm².
    pub section: f64,
    /// Lunghezza, in m.
    pub length: f64,
    pub insulation: Insulation,
    pub method: Method,
}

impl Circuit {
    /// Corrente d'impiego, in A.
    pub fn ib(&self) -> f64 {
        if self.three_phase {
            self.p / (3f64.sqrt() * 400.0 * self.pf)
        } else {
            self.p / (230.0 * self.pf)
        }
    }

    pub fn line(&self) -> Line {
        Line {
            three_phase: self.three_phase,
            ib: self.ib(),
            pf: self.pf,
            length: self.length,
            section: self.section,
            insulation: self.insulation,
            method: self.method,
            t_amb: 30.0,
            circuits: 1,
        }
    }

    /// Sceglie la sezione e la corrente nominale più piccole che superano le verifiche,
    /// tenendo il tipo di protezione (curva o fusibile).
    pub fn design(&mut self) -> bool {
        let line = self.line();
        let (fuse, curve) = match self.device {
            Device::Breaker { curve, .. } => (false, curve),
            Device::Fuse { .. } => (true, Curve::C),
        };
        let make = |r: f64| {
            if fuse {
                Device::Fuse { rating: r }
            } else {
                Device::Breaker { rating: r, curve }
            }
        };
        match cable::design(&line, make, fuse) {
            Some((s, d)) => {
                self.section = s;
                self.device = d;
                true
            }
            None => false,
        }
    }
}

/// Il quadro.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub name: String,
    pub supply: Supply,
    /// Interruttore generale.
    pub main: Device,
    /// Differenziale generale (se c'è).
    pub main_rcd: Option<Rcd>,
    /// Potere di interruzione degli interruttori, in kA.
    pub icu_ka: f64,
    /// Coefficiente di contemporaneità: quanta parte dei carichi funziona insieme.
    pub demand: f64,
    pub circuits: Vec<Circuit>,
}

/// L'esito delle verifiche di un circuito.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircuitReport {
    pub ib: f64,
    pub phase: Phase,
    pub checks: Checks,
    /// Protetto da un differenziale (suo o generale).
    pub has_rcd: bool,
    /// Nel sistema TT: RA·IΔn ≤ 50 V con il differenziale che lo protegge.
    pub earth_ok: bool,
    /// Selettività con il generale: fino a quale corrente (None = totale).
    pub selectivity: Option<f64>,
}

impl CircuitReport {
    /// Tutte le verifiche obbligatorie superate.
    pub fn ok(&self) -> bool {
        self.checks.coordination
            && self.checks.overload
            && self.checks.drop_ok
            && self.checks.thermal_ok
            && self.earth_ok
    }
}

/// L'esito delle verifiche del quadro.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub circuits: Vec<CircuitReport>,
    /// Potenza installata e contemporanea, in W.
    pub p_installed: f64,
    pub p_demand: f64,
    /// Corrente di ogni fase con la contemporaneità, in A.
    pub phase_currents: [f64; 3],
    /// Corrente d'impiego del generale (la fase più carica), in A.
    pub ib_main: f64,
    /// Il generale porta la corrente d'impiego.
    pub main_ok: bool,
    /// Il potere di interruzione supera il corto all'origine.
    pub icu_ok: bool,
    /// Squilibrio tra le fasi, in % della fase più carica.
    pub unbalance_pct: f64,
}

impl Board {
    /// Distribuisce i circuiti monofase sulle fasi: il più potente sulla fase più
    /// scarica, come si fa a mano per bilanciare il quadro.
    pub fn phases(&self) -> Vec<Phase> {
        let mut out = vec![Phase::L1; self.circuits.len()];
        if !self.supply.three_phase {
            return out;
        }
        let mut load = [0.0f64; 3];
        let mut order: Vec<usize> = (0..self.circuits.len()).collect();
        order.sort_by(|a, b| self.circuits[*b].p.total_cmp(&self.circuits[*a].p));
        for i in order {
            let c = &self.circuits[i];
            if c.three_phase {
                out[i] = Phase::All;
                for l in &mut load {
                    *l += c.p / 3.0;
                }
            } else {
                let k = (0..3)
                    .min_by(|a, b| load[*a].total_cmp(&load[*b]))
                    .unwrap_or(0);
                load[k] += c.p;
                out[i] = [Phase::L1, Phase::L2, Phase::L3][k];
            }
        }
        out
    }

    pub fn report(&self) -> Report {
        let phases = self.phases();
        let mut currents = [0.0f64; 3];
        let mut circuits = Vec::new();
        for (c, ph) in self.circuits.iter().zip(&phases) {
            let ib = c.ib();
            match ph {
                Phase::All => {
                    for i in &mut currents {
                        *i += ib;
                    }
                }
                Phase::L1 => currents[0] += ib,
                Phase::L2 => currents[1] += ib,
                Phase::L3 => currents[2] += ib,
            }
            let rcd = c.rcd.or(self.main_rcd);
            let earth_ok = match (self.supply.system, rcd) {
                (System::Tt, Some(r)) => self.supply.ra <= max_earth_resistance(r.idn),
                (System::Tt, None) => false,
                (System::Tn, _) => true,
            };
            circuits.push(CircuitReport {
                ib,
                phase: *ph,
                checks: c.line().check(&c.device),
                has_rcd: rcd.is_some(),
                earth_ok,
                selectivity: selectivity_limit(&self.main, &c.device, self.supply.icc_ka * 1000.0),
            });
        }
        let p_installed: f64 = self.circuits.iter().map(|c| c.p).sum();
        for i in &mut currents {
            *i *= self.demand;
        }
        if !self.supply.three_phase {
            currents = [currents[0], 0.0, 0.0];
        }
        let max = currents.iter().cloned().fold(0.0, f64::max);
        let min = if self.supply.three_phase {
            currents.iter().cloned().fold(f64::INFINITY, f64::min)
        } else {
            max
        };
        Report {
            circuits,
            p_installed,
            p_demand: p_installed * self.demand,
            phase_currents: currents,
            ib_main: max,
            main_ok: max <= self.main.rating(),
            icu_ok: self.icu_ka >= self.supply.icc_ka,
            unbalance_pct: if max > 0.0 {
                (max - min) / max * 100.0
            } else {
                0.0
            },
        }
    }
}

// ---- Esempi ----

fn mcb(rating: f64, curve: Curve) -> Device {
    Device::Breaker { rating, curve }
}

fn circuit(name: &str, kind: LoadKind, p: f64, rating: f64, section: f64, length: f64) -> Circuit {
    Circuit {
        name: name.into(),
        kind,
        p,
        pf: match kind {
            LoadKind::Heater => 1.0,
            LoadKind::Motor => 0.82,
            _ => 0.95,
        },
        three_phase: false,
        device: mcb(rating, Curve::C),
        rcd: None,
        section,
        length,
        insulation: Insulation::Pvc,
        method: Method::Conduit,
    }
}

const ID30_A: Rcd = Rcd {
    idn: 0.03,
    kind: RcdKind::General,
    class: RcdClass::A,
};

/// Gli esempi: (nome, quadro).
pub fn examples() -> Vec<(&'static str, Board)> {
    let flat = Board {
        name: "Quadro appartamento".into(),
        supply: Supply {
            three_phase: false,
            system: System::Tt,
            icc_ka: 4.5,
            ra: 50.0,
        },
        main: mcb(32.0, Curve::C),
        main_rcd: None,
        icu_ka: 4.5,
        demand: 0.5,
        circuits: vec![
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Luci", LoadKind::Lights, 800.0, 10.0, 1.5, 20.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit(
                    "Prese soggiorno",
                    LoadKind::Sockets,
                    2000.0,
                    16.0,
                    2.5,
                    18.0,
                )
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Prese cucina", LoadKind::Sockets, 3000.0, 16.0, 2.5, 12.0)
            },
            Circuit {
                rcd: Some(Rcd {
                    class: RcdClass::F,
                    ..ID30_A
                }),
                ..circuit("Lavatrice", LoadKind::Generic, 2200.0, 16.0, 2.5, 10.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Forno", LoadKind::Heater, 2500.0, 16.0, 2.5, 8.0)
            },
            Circuit {
                rcd: Some(Rcd {
                    class: RcdClass::F,
                    ..ID30_A
                }),
                ..circuit("Condizionatore", LoadKind::Motor, 1200.0, 10.0, 1.5, 15.0)
            },
        ],
    };
    let house = Board {
        name: "Quadro villetta".into(),
        supply: Supply {
            three_phase: true,
            system: System::Tt,
            icc_ka: 6.0,
            ra: 40.0,
        },
        main: Device::Breaker {
            rating: 40.0,
            curve: Curve::C,
        },
        main_rcd: Some(Rcd {
            idn: 0.3,
            kind: RcdKind::Selective,
            class: RcdClass::A,
        }),
        icu_ka: 6.0,
        demand: 0.6,
        circuits: vec![
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Luci piano terra", LoadKind::Lights, 900.0, 10.0, 1.5, 25.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Luci primo piano", LoadKind::Lights, 700.0, 10.0, 1.5, 30.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit(
                    "Prese piano terra",
                    LoadKind::Sockets,
                    3000.0,
                    16.0,
                    2.5,
                    25.0,
                )
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit(
                    "Prese primo piano",
                    LoadKind::Sockets,
                    2500.0,
                    16.0,
                    2.5,
                    30.0,
                )
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit(
                    "Piano a induzione",
                    LoadKind::Heater,
                    7000.0,
                    32.0,
                    6.0,
                    12.0,
                )
            },
            Circuit {
                three_phase: true,
                rcd: Some(Rcd {
                    class: RcdClass::B,
                    ..ID30_A
                }),
                ..circuit("Pompa di calore", LoadKind::Motor, 6000.0, 16.0, 4.0, 20.0)
            },
            Circuit {
                three_phase: true,
                rcd: Some(Rcd {
                    class: RcdClass::B,
                    ..ID30_A
                }),
                ..circuit("Ricarica auto", LoadKind::Generic, 11000.0, 20.0, 6.0, 15.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Garage", LoadKind::Subboard, 2000.0, 16.0, 2.5, 45.0)
            },
        ],
    };
    let shop = Board {
        name: "Quadro officina".into(),
        supply: Supply {
            three_phase: true,
            system: System::Tn,
            icc_ka: 10.0,
            ra: 1.0,
        },
        main: Device::Breaker {
            rating: 63.0,
            curve: Curve::C,
        },
        main_rcd: None,
        icu_ka: 10.0,
        demand: 0.8,
        circuits: vec![
            Circuit {
                three_phase: true,
                kind: LoadKind::Motor,
                pf: 0.85,
                device: mcb(16.0, Curve::D),
                ..circuit("Tornio 5,5 kW", LoadKind::Motor, 6500.0, 16.0, 2.5, 20.0)
            },
            Circuit {
                three_phase: true,
                pf: 0.85,
                device: mcb(25.0, Curve::D),
                ..circuit(
                    "Compressore 7,5 kW",
                    LoadKind::Motor,
                    8800.0,
                    25.0,
                    6.0,
                    30.0,
                )
            },
            Circuit {
                three_phase: true,
                rcd: Some(ID30_A),
                ..circuit("Prese CEE 16 A", LoadKind::Sockets, 6000.0, 16.0, 2.5, 25.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Prese banco", LoadKind::Sockets, 3000.0, 16.0, 2.5, 15.0)
            },
            Circuit {
                rcd: Some(ID30_A),
                ..circuit("Luci capannone", LoadKind::Lights, 1500.0, 10.0, 2.5, 60.0)
            },
            Circuit {
                three_phase: true,
                ..circuit(
                    "Forno essiccazione",
                    LoadKind::Heater,
                    9000.0,
                    20.0,
                    4.0,
                    18.0,
                )
            },
        ],
    };
    vec![
        ("Appartamento monofase, 6 circuiti", flat),
        (
            "Villetta trifase con pompa di calore e ricarica auto",
            house,
        ),
        ("Officina trifase TN con motori", shop),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_pass() {
        for (name, b) in examples() {
            let r = b.report();
            for (c, cr) in b.circuits.iter().zip(&r.circuits) {
                assert!(cr.ok(), "{name}: {} non passa: {cr:?}", c.name);
            }
            assert!(r.main_ok, "{name}: generale {:?}", r.phase_currents);
            assert!(r.icu_ok);
        }
    }

    #[test]
    fn phases_balance() {
        let b = &examples()[1].1;
        let ph = b.phases();
        assert!(ph.contains(&Phase::L1) && ph.contains(&Phase::L2) && ph.contains(&Phase::L3));
        assert_eq!(ph[5], Phase::All);
    }

    #[test]
    fn tt_without_rcd_fails() {
        let mut b = examples()[0].1.clone();
        b.circuits[0].rcd = None;
        assert!(!b.report().circuits[0].earth_ok);
        b.main_rcd = Some(ID30_A);
        assert!(b.report().circuits[0].earth_ok);
    }

    #[test]
    fn design_fixes_a_long_line() {
        let mut c = circuit("Box", LoadKind::Sockets, 2000.0, 10.0, 1.5, 90.0);
        assert!(!c.line().check(&c.device).drop_ok);
        assert!(c.design());
        let ch = c.line().check(&c.device);
        assert!(ch.drop_ok && ch.coordination && ch.thermal_ok);
    }
}
