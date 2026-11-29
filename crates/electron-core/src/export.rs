//! Esportazione dello schema verso il mondo reale: la distinta materiali (BOM) e la
//! netlist per KiCad, da importare nell'editor del circuito stampato.
//!
//! Per ogni componente si sceglie un contenitore reale (footprint della libreria standard
//! di KiCad) e si collegano i terminali dello schema ai piedini veri. I piedini che nello
//! schema non ci sono (alimentazione delle porte e degli op-amp, reset del 555...) vanno
//! su reti con un nome, così nel PCB risultano già collegati o almeno visibili.

use std::collections::BTreeMap;

use crate::catalog;
use crate::component::{ComponentKind, GateFunction, Waveform};
use crate::netlist::{Netlist, NetlistError, GROUND};
use crate::schematic::Schematic;
use crate::units::format_si;

/// Dove va un piedino del contenitore che non corrisponde a un terminale dello schema.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tie {
    /// Su una rete con questo nome (alimentazioni e massa).
    Net(&'static str),
    /// Sullo stesso nodo del terminale `i` dello schema.
    Pin(usize),
}

/// Il componente fisico: contenitore, piedini e note.
struct Physical {
    footprint: &'static str,
    /// Per ogni terminale dello schema, il numero del piedino (None: non esiste).
    pads: Vec<Option<&'static str>>,
    /// Piedini in più, collegati a una rete o a un altro terminale.
    extra: Vec<(&'static str, Tie)>,
    /// Nota per la distinta materiali.
    note: &'static str,
}

fn phys(footprint: &'static str, pads: &[&'static str]) -> Physical {
    Physical {
        footprint,
        pads: pads.iter().map(|&p| Some(p)).collect(),
        extra: Vec::new(),
        note: "",
    }
}

const R_THT: &str = "Resistor_THT:R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal";
const DO35: &str = "Diode_THT:D_DO-35_SOD27_P7.62mm_Horizontal";
const DO41: &str = "Diode_THT:D_DO-41_SOD81_P10.16mm_Horizontal";
const TO92: &str = "Package_TO_SOT_THT:TO-92_Inline";
const TO220: &str = "Package_TO_SOT_THT:TO-220-3_Vertical";
const TO126: &str = "Package_TO_SOT_THT:TO-126-3_Vertical";
const SOT23: &str = "Package_TO_SOT_SMD:SOT-23";
const SOT23_5: &str = "Package_TO_SOT_SMD:SOT-23-5";
const DIP8: &str = "Package_DIP:DIP-8_W7.62mm";
const DIP14: &str = "Package_DIP:DIP-14_W7.62mm";
const DIP16: &str = "Package_DIP:DIP-16_W7.62mm";
const HEADER2: &str = "Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical";

/// Nome della rete d'alimentazione per una tensione: "+5V", "+3V3", "+12V".
fn supply_net(v: f64) -> &'static str {
    match (v * 10.0).round() as i64 {
        33 => "+3V3",
        50 => "+5V",
        120 => "+12V",
        150 => "+15V",
        _ => "VCC",
    }
}

/// Il componente fisico corrispondente, o `None` se non ne esiste uno (l'op-amp ideale).
fn physical(kind: &ComponentKind) -> Option<Physical> {
    let code = catalog::code_of(kind);
    Some(match kind {
        ComponentKind::Ground => return None,
        ComponentKind::Resistor { .. } => phys(R_THT, &["1", "2"]),
        ComponentKind::Capacitor { capacitance } => {
            let c = *capacitance;
            let mut p = phys(
                if c < 1e-6 {
                    "Capacitor_THT:C_Disc_D5.0mm_W2.5mm_P5.00mm"
                } else if c <= 47e-6 {
                    "Capacitor_THT:CP_Radial_D5.0mm_P2.00mm"
                } else if c <= 470e-6 {
                    "Capacitor_THT:CP_Radial_D8.0mm_P3.50mm"
                } else {
                    "Capacitor_THT:CP_Radial_D10.0mm_P5.00mm"
                },
                &["1", "2"],
            );
            if c >= 1e-6 {
                p.note = "elettrolitico: il + (piedino 1) va verso la tensione più alta";
            }
            p
        }
        ComponentKind::Inductor { .. } => phys(
            "Inductor_THT:L_Radial_D10.0mm_P5.00mm_Fastron_07M",
            &["1", "2"],
        ),
        ComponentKind::VoltageSource { waveform } | ComponentKind::CurrentSource { waveform } => {
            let mut p = phys(HEADER2, &["1", "2"]);
            p.note = if matches!(waveform, Waveform::Dc(_)) {
                "connettore per l'alimentazione (1 = +)"
            } else {
                "connettore per il segnale d'ingresso (1 = segnale, 2 = massa)"
            };
            p
        }
        ComponentKind::LogicOutput { .. } => {
            let mut p = phys(HEADER2, &["1", "2"]);
            p.note = "connettore verso il pin del microcontrollore (1 = segnale, 2 = massa)";
            p
        }
        // Nei diodi il piedino 1 è il catodo.
        ComponentKind::Diode { .. } => {
            let footprint = match code {
                Some("1N4007" | "1N5819" | "1N4733A" | "1N4742A") => DO41,
                Some("1N5408") => "Diode_THT:D_DO-201AD_P15.24mm_Horizontal",
                Some("SS34") => "Diode_SMD:D_SMA",
                Some("LED rosso 5 mm") => "LED_THT:LED_D5.0mm",
                _ => DO35,
            };
            phys(footprint, &["2", "1"])
        }
        // Terminali dello schema: collettore, base, emettitore.
        ComponentKind::Bjt { .. } => match code {
            Some("BC547B" | "BC557B") => phys(TO92, &["1", "2", "3"]),
            Some("BD139" | "BD140") => phys(TO126, &["2", "3", "1"]),
            Some("TIP31C" | "TIP120") => phys(TO220, &["2", "1", "3"]),
            Some("ULN2003 (1 canale)") => {
                let mut p = phys(DIP16, &["16", "1", "8"]);
                p.note = "si usa il canale 1; il piedino 9 (COM) va all'alimentazione del carico";
                p
            }
            // 2N2222A, 2N3904, 2N3906 in TO-92: emettitore, base, collettore.
            _ => phys(TO92, &["3", "2", "1"]),
        },
        // Terminali dello schema: drain, gate, source.
        ComponentKind::Mosfet { .. } => match code {
            Some("2N7000") => phys(TO92, &["3", "2", "1"]),
            Some("AO3400" | "Si2301") => phys(SOT23, &["3", "1", "2"]),
            _ => phys(TO220, &["2", "1", "3"]),
        },
        // Terminali: ingresso +, ingresso −, uscita. Si usa l'op-amp A del doppio.
        ComponentKind::OpAmp { .. } => {
            if code == Some("Ideale") {
                return None;
            }
            Physical {
                footprint: DIP8,
                pads: vec![Some("3"), Some("2"), Some("1")],
                extra: vec![("8", Tie::Net("V+")), ("4", Tie::Net("V-"))],
                note: "si usa l'op-amp A; collega V+ e V− all'alimentazione",
            }
        }
        // Terminali: IN, GND/ADJ, OUT.
        ComponentKind::Regulator { .. } => match code {
            Some("AMS1117-3.3") => phys("Package_TO_SOT_SMD:SOT-223-3_TabPin2", &["3", "1", "2"]),
            Some("MCP1700-3.3") => phys(TO92, &["2", "1", "3"]),
            Some("LM317") => phys(TO220, &["3", "1", "2"]),
            _ => phys(TO220, &["1", "2", "3"]),
        },
        // Terminali: ingresso, uscita, massa. TC4420 in DIP-8.
        ComponentKind::GateDriver { model } => Physical {
            footprint: DIP8,
            pads: vec![Some("2"), Some("6"), Some("4")],
            extra: vec![
                ("7", Tie::Pin(1)),
                ("5", Tie::Pin(2)),
                ("1", Tie::Net(supply_net(model.supply))),
                ("8", Tie::Net(supply_net(model.supply))),
            ],
            note: "condensatori da 1 µF e 100 nF tra VDD e GND, vicino al chip",
        },
        // La prima porta del contenitore; alimentazione sulla rete della famiglia.
        ComponentKind::LogicGate { model, function } => {
            let vcc = supply_net(model.supply);
            let single = code.is_some_and(|c| c.starts_with("74LVC1G"));
            let (footprint, pads, gnd, vcc_pad): (_, &[&str], _, _) = match (single, function) {
                (true, GateFunction::Not | GateFunction::SchmittNot) => {
                    (SOT23_5, &["2", "4"], "3", "5")
                }
                (true, _) => (SOT23_5, &["1", "2", "4"], "3", "5"),
                (false, GateFunction::Not | GateFunction::SchmittNot) => {
                    (DIP14, &["1", "2"], "7", "14")
                }
                // Nella 74HC02 l'uscita viene prima degli ingressi.
                (false, GateFunction::Nor) => (DIP14, &["2", "3", "1"], "7", "14"),
                (false, _) => (DIP14, &["1", "2", "3"], "7", "14"),
            };
            Physical {
                footprint,
                pads: pads.iter().map(|&p| Some(p)).collect(),
                extra: vec![(gnd, Tie::Net("GND")), (vcc_pad, Tie::Net(vcc))],
                note: if single {
                    "100 nF tra VCC e GND"
                } else {
                    "si usa la prima porta; collega a massa gli ingressi di quelle libere; 100 nF tra VCC e GND"
                },
            }
        }
        // Terminali: D, CLK, Q, Q̄.
        ComponentKind::FlipFlop { model } => {
            let vcc = supply_net(model.supply);
            if code == Some("74LVC1G79") {
                Physical {
                    footprint: SOT23_5,
                    pads: vec![Some("1"), Some("2"), Some("4"), None],
                    extra: vec![("3", Tie::Net("GND")), ("5", Tie::Net(vcc))],
                    note: "non ha l'uscita Q̄: se serve, aggiungi un invertitore",
                }
            } else {
                Physical {
                    footprint: DIP14,
                    pads: vec![Some("2"), Some("3"), Some("5"), Some("6")],
                    extra: vec![
                        ("1", Tie::Net(vcc)),
                        ("4", Tie::Net(vcc)),
                        ("7", Tie::Net("GND")),
                        ("14", Tie::Net(vcc)),
                    ],
                    note: "si usa il primo flip-flop, con CLR e PRE a VCC; 100 nF tra VCC e GND",
                }
            }
        }
        // Gli strumenti di misura non vanno sul circuito stampato.
        ComponentKind::Ammeter | ComponentKind::Voltmeter => return None,
        ComponentKind::Switch { .. } => {
            let mut p = phys(
                "Button_Switch_THT:SW_Slide_1P2T_CK_OS102011MS2Q",
                &["2", "1"],
            );
            p.note = "deviatore a slitta: si usano il comune (2) e un'uscita (1)";
            p
        }
        // Terminali: estremo A, cursore, estremo B.
        ComponentKind::Potentiometer { .. } => phys(
            "Potentiometer_THT:Potentiometer_Bourns_3386P_Vertical",
            &["1", "2", "3"],
        ),
        ComponentKind::Lamp { .. } => {
            let mut p = phys(HEADER2, &["1", "2"]);
            p.note = "connettore per la lampadina";
            p
        }
        ComponentKind::Battery { .. } => {
            let mut p = phys(
                "Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical",
                &["1", "2"],
            );
            p.note = "connettore per il portabatterie (1 = +)";
            p
        }
        // Terminali: VCC, GND, TRIG, THR, DIS, OUT. Reset a VCC, CTRL libero.
        ComponentKind::Timer { .. } => Physical {
            footprint: DIP8,
            pads: ["8", "1", "2", "6", "7", "3"]
                .iter()
                .map(|&p| Some(p))
                .collect(),
            extra: vec![("4", Tie::Pin(0))],
            note: "reset (4) a VCC; 10 nF da CTRL (5) a massa e 100 nF tra VCC e GND",
        },
    })
}

/// Valore da scrivere sul componente: la sigla per i semiconduttori, il valore per i
/// passivi.
fn value(kind: &ComponentKind) -> String {
    let ascii = |v: f64, unit: &str| {
        format_si(v, unit)
            .replace(' ', "")
            .replace(',', ".")
            .replace('µ', "u")
            .replace('Ω', "")
    };
    match kind {
        ComponentKind::Resistor { resistance } => ascii(*resistance, "Ω"),
        ComponentKind::Capacitor { capacitance } => ascii(*capacitance, "F"),
        ComponentKind::Inductor { inductance } => ascii(*inductance, "H"),
        ComponentKind::VoltageSource { waveform } => match waveform {
            Waveform::Dc(v) => ascii(*v, "V"),
            _ => "Segnale".into(),
        },
        ComponentKind::CurrentSource { .. } => "Ingresso".into(),
        ComponentKind::Switch { .. } => "SPDT".into(),
        ComponentKind::Potentiometer { resistance, .. } => ascii(*resistance, "Ω"),
        ComponentKind::Lamp { voltage, power } => {
            format!("{} {}", ascii(*voltage, "V"), ascii(*power, "W"))
        }
        ComponentKind::Battery { voltage, .. } => ascii(*voltage, "V"),
        _ => catalog::code_of(kind).unwrap_or("?").to_string(),
    }
}

/// Descrizione per la distinta materiali.
fn description(kind: &ComponentKind) -> String {
    match kind {
        ComponentKind::Resistor { .. } => "Resistore 1/4 W".into(),
        ComponentKind::Capacitor { capacitance } if *capacitance >= 1e-6 => {
            "Condensatore elettrolitico".into()
        }
        ComponentKind::Capacitor { .. } => "Condensatore ceramico".into(),
        ComponentKind::Inductor { .. } => "Induttore".into(),
        ComponentKind::Switch { .. } => "Deviatore a slitta".into(),
        ComponentKind::Potentiometer { .. } => "Trimmer multigiro 3386P".into(),
        ComponentKind::Lamp { .. } => "Lampadina a incandescenza".into(),
        ComponentKind::Battery { .. } => "Batteria con portabatterie".into(),
        ComponentKind::VoltageSource { .. }
        | ComponentKind::CurrentSource { .. }
        | ComponentKind::LogicOutput { .. } => "Connettore a 2 poli, passo 2,54 mm".into(),
        _ => catalog::code_of(kind)
            .and_then(|code| {
                catalog::all()
                    .into_iter()
                    .find(|p| p.code == code)
                    .map(|p| p.description.to_string())
            })
            .unwrap_or_else(|| kind.display_name().to_string()),
    }
}

/// Una riga della distinta materiali: componenti uguali raggruppati.
#[derive(Debug, Clone, PartialEq)]
pub struct BomLine {
    pub references: Vec<String>,
    pub value: String,
    pub description: String,
    pub footprint: String,
    pub note: String,
}

/// La distinta materiali dello schema, ordinata per riferimento. I simboli di massa e
/// l'op-amp ideale (che non esiste in commercio) non compaiono.
pub fn bom(s: &Schematic) -> Vec<BomLine> {
    let mut groups: BTreeMap<(String, String, String), BomLine> = BTreeMap::new();
    for c in &s.components {
        let Some(p) = physical(&c.kind) else {
            continue;
        };
        let line = BomLine {
            references: Vec::new(),
            value: value(&c.kind),
            description: description(&c.kind),
            footprint: p.footprint.to_string(),
            note: p.note.to_string(),
        };
        let key = (
            c.kind.name_prefix().to_string(),
            line.value.clone(),
            line.footprint.clone(),
        );
        groups
            .entry(key)
            .or_insert(line)
            .references
            .push(c.name.clone());
    }
    let mut lines: Vec<BomLine> = groups.into_values().collect();
    for l in &mut lines {
        l.references.sort_by_key(|r| natural(r));
    }
    lines.sort_by(|a, b| natural(&a.references[0]).cmp(&natural(&b.references[0])));
    lines
}

/// Chiave di ordinamento "naturale": R2 prima di R10.
fn natural(s: &str) -> (String, u64) {
    let split = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    (s[..split].to_string(), s[split..].parse().unwrap_or(0))
}

/// La distinta materiali in CSV con il punto e virgola, come lo aprono Excel e LibreOffice
/// in italiano.
pub fn bom_csv(s: &Schematic) -> String {
    let field = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
    let mut out = String::from("Quantità;Riferimenti;Valore;Descrizione;Footprint KiCad;Note\n");
    for l in bom(s) {
        out += &format!(
            "{};{};{};{};{};{}\n",
            l.references.len(),
            field(&l.references.join(", ")),
            field(&l.value),
            field(&l.description),
            field(&l.footprint),
            field(&l.note)
        );
    }
    out
}

/// Netlist nel formato di KiCad (versione "E"), da importare nell'editor PCB con
/// File → Importa → Netlist. `source` è il nome del file dello schema.
pub fn kicad_netlist(s: &Schematic, source: &str) -> Result<String, NetlistError> {
    let n = Netlist::from_schematic(s)?;
    let q = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
    // Reti: nodi della netlist più quelle con un nome.
    let mut named: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut by_node: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
    let mut comps = String::new();
    for e in &n.elements {
        let Some(p) = physical(&e.kind) else {
            continue;
        };
        // L'identificatore (tstamp) è fisso per componente: reimportando la netlist,
        // KiCad aggiorna i footprint già piazzati invece di crearne di nuovi.
        comps += &format!(
            "    (comp (ref {}) (value {}) (footprint {})\n      \
             (libsource (lib \"ElectrON\") (part {}) (description {}))\n      \
             (sheetpath (names \"/\") (tstamps \"/\"))\n      \
             (tstamps \"e1ec7a00-0000-4000-8000-{:012x}\"))\n",
            q(&e.name),
            q(&value(&e.kind)),
            q(p.footprint),
            q(e.kind.display_name()),
            q(&description(&e.kind)),
            e.component.0
        );
        for (i, pad) in p.pads.iter().enumerate() {
            if let (Some(pad), Some(&node)) = (pad, e.nodes.get(i)) {
                by_node
                    .entry(node)
                    .or_default()
                    .push((e.name.clone(), pad.to_string()));
            }
        }
        for (pad, tie) in &p.extra {
            let entry = (e.name.clone(), pad.to_string());
            match tie {
                Tie::Net("GND") => by_node.entry(GROUND).or_default().push(entry),
                Tie::Net(name) => named.entry(name.to_string()).or_default().push(entry),
                Tie::Pin(i) => by_node.entry(e.nodes[*i]).or_default().push(entry),
            }
        }
    }
    // I nodi alimentati da un generatore in continua verso massa prendono il nome della
    // tensione ("+5V"): le alimentazioni implicite di porte e flip-flop con lo stesso nome
    // finiscono sullo stesso nodo.
    let mut node_names: BTreeMap<usize, String> = BTreeMap::new();
    for e in &n.elements {
        if let ComponentKind::VoltageSource {
            waveform: Waveform::Dc(v),
        } = e.kind
        {
            if e.nodes[1] == GROUND && e.nodes[0] != GROUND && v > 0.0 {
                let name = match supply_net(v) {
                    "VCC" => format!("+{}V", format_si(v, "").trim().replace(',', ".")),
                    known => known.to_string(),
                };
                node_names.entry(e.nodes[0]).or_insert(name);
            }
        }
    }
    for (node, name) in &node_names {
        if let Some(extra) = named.remove(name) {
            by_node.entry(*node).or_default().extend(extra);
        }
    }
    let mut nets = String::new();
    let mut code = 1;
    let mut push = |name: String, nodes: &[(String, String)]| {
        nets += &format!("    (net (code \"{code}\") (name {})", q(&name));
        for (r, pad) in nodes {
            nets += &format!(
                "\n      (node (ref {}) (pin {}) (pintype \"passive\"))",
                q(r),
                q(pad)
            );
        }
        nets += ")\n";
        code += 1;
    };
    for (node, pins) in &by_node {
        let name = if *node == GROUND {
            "GND".to_string()
        } else if let Some(n) = node_names.get(node) {
            n.clone()
        } else {
            format!("N{node}")
        };
        push(name, pins);
    }
    for (name, pins) in &named {
        push(name.clone(), pins);
    }
    Ok(format!(
        "(export (version \"E\")\n  (design\n    (source {})\n    (tool \"ElectrON\"))\n  \
         (components\n{comps}  )\n  (nets\n{nets}  ))\n",
        q(source)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Point, Rotation};

    fn part(list: Vec<catalog::Part>, code: &str) -> ComponentKind {
        list.into_iter().find(|p| p.code == code).unwrap().kind
    }

    /// LED con resistenza su un 5 V, più un NE555 non collegato.
    fn sample() -> Schematic {
        let mut s = Schematic::new();
        s.add(
            ComponentKind::VoltageSource {
                waveform: Waveform::Dc(5.0),
            },
            Point::new(0, 2),
            Rotation::R90,
        );
        s.add(ComponentKind::Ground, Point::new(0, 4), Rotation::R0);
        s.add(
            ComponentKind::Resistor { resistance: 330.0 },
            Point::new(2, 0),
            Rotation::R0,
        );
        s.add(
            ComponentKind::Resistor { resistance: 330.0 },
            Point::new(2, 10),
            Rotation::R0,
        );
        s.add(
            part(catalog::diodes(), "LED rosso 5 mm"),
            Point::new(6, 0),
            Rotation::R0,
        );
        s.add_wire(Point::new(8, 0), Point::new(8, 4));
        s.add_wire(Point::new(0, 4), Point::new(8, 4));
        s.add(
            part(catalog::timers(), "NE555"),
            Point::new(20, 20),
            Rotation::R0,
        );
        s.add(
            part(catalog::logic_gates(), "74HC04"),
            Point::new(20, 40),
            Rotation::R0,
        );
        s
    }

    #[test]
    fn distinta_raggruppata() {
        let lines = bom(&sample());
        let r = lines.iter().find(|l| l.value == "330").unwrap();
        assert_eq!(r.references, vec!["R1", "R2"]);
        assert!(lines.iter().any(|l| l.value == "LED rosso 5 mm"));
        assert!(lines
            .iter()
            .any(|l| l.value == "NE555" && l.footprint == DIP8));
        let csv = bom_csv(&sample());
        assert!(csv.starts_with("Quantità;"));
        assert!(csv.contains("2;\"R1, R2\";\"330\""));
    }

    #[test]
    fn netlist_kicad() {
        let net = kicad_netlist(&sample(), "prova.electron").unwrap();
        assert!(net.starts_with("(export (version \"E\")"));
        assert!(net.contains("(comp (ref \"U1\") (value \"NE555\")"));
        // Il catodo del LED (piedino 1) è sulla massa insieme al − del connettore.
        let gnd = net.split("(name \"GND\")").nth(1).unwrap();
        let gnd = &gnd[..gnd.find("(net ").unwrap_or(gnd.len())];
        assert!(gnd.contains("(ref \"D1\") (pin \"1\")"), "{gnd}");
        assert!(gnd.contains("(ref \"V1\") (pin \"2\")"), "{gnd}");
        // Il reset del 555 è sulla stessa rete di VCC.
        let reset = net.find("(ref \"U1\") (pin \"4\")").unwrap();
        let vcc = net.find("(ref \"U1\") (pin \"8\")").unwrap();
        let net_start = |at: usize| net[..at].rfind("(net ").unwrap();
        assert_eq!(net_start(reset), net_start(vcc));
        // Il VCC del 74HC04 è sulla rete +5V del generatore.
        let plus5 = net.split("(name \"+5V\")").nth(1).unwrap();
        let plus5 = &plus5[..plus5.find("(net ").unwrap_or(plus5.len())];
        assert!(plus5.contains("(ref \"V1\") (pin \"1\")"), "{plus5}");
        assert!(plus5.contains("(ref \"U2\") (pin \"14\")"), "{plus5}");
        assert_eq!(net.matches("(name \"+5V\")").count(), 1);
        // Parentesi bilanciate.
        let depth = net.chars().fold(0i32, |d, c| match c {
            '(' => d + 1,
            ')' => d - 1,
            _ => d,
        });
        assert_eq!(depth, 0);
    }

    #[test]
    fn ogni_parte_del_catalogo_ha_un_contenitore() {
        for p in catalog::all() {
            let n = p.kind.pin_count();
            match physical(&p.kind) {
                Some(ph) => assert_eq!(ph.pads.len(), n, "{}", p.code),
                None => assert_eq!(p.code, "Ideale"),
            }
        }
    }
}
