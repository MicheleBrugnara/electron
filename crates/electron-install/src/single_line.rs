//! Lo schema unifilare del quadro su fogli A3 orizzontali: la fornitura, il generale, le
//! sbarre e una colonna per ogni circuito, con i simboli IEC 60617 e la tabella dei dati
//! sotto lo schema (il modo in cui si consegnano gli schemi dei quadri).

use std::f64::consts::PI;

use electron_power::cable::Insulation;
use electron_power::protection::{Curve, Device};

use crate::board::{Board, Circuit, LoadKind, Phase, Rcd, System};
use crate::drawing::{pt, Anchor, Drawing, Pen, Pt};

/// Foglio A3 orizzontale, in mm.
pub const A3: (f64, f64) = (420.0, 297.0);
/// Circuiti per foglio.
pub const PER_SHEET: usize = 10;

/// Cornice: margine di 20 mm a sinistra (per la rilegatura) e 10 mm sugli altri lati.
const FRAME: (f64, f64, f64, f64) = (20.0, 10.0, 410.0, 287.0);
/// Il cartiglio, 180 × 40 mm in basso a destra (ISO 7200).
const TITLE: (f64, f64) = (230.0, 247.0);

const MAIN_X: f64 = 50.0;
const FIRST_X: f64 = 95.0;
const PITCH: f64 = 30.0;
const BUS_Y: f64 = 92.0;
const TABLE_Y: f64 = 170.0;
const ROW_H: f64 = 6.5;
const ROWS: [&str; 11] = [
    "Circuito",
    "Utenza",
    "Fase",
    "P [kW]",
    "Ib [A]",
    "Protezione",
    "Differenziale",
    "Cavo",
    "L [m]",
    "ΔV [%]",
    "Verifiche",
];

/// Numero con la virgola decimale.
fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

fn section_text(s: f64) -> String {
    if s.fract() == 0.0 {
        format!("{s}")
    } else {
        num(s, 1)
    }
}

pub fn device_text(d: &Device) -> String {
    match d {
        Device::Breaker { rating, curve } => format!(
            "{}{}",
            match curve {
                Curve::B => "B",
                Curve::C => "C",
                Curve::D => "D",
            },
            rating
        ),
        Device::Fuse { rating } => format!("gG {rating} A"),
    }
}

/// La sigla del cavo: conduttori × sezione e tipo, per esempio "3G2,5 FS17".
pub fn cable_text(c: &Circuit) -> String {
    let cores = if c.three_phase { 5 } else { 3 };
    let kind = match c.insulation {
        Insulation::Pvc => "FS17",
        Insulation::Epr => "FG16",
    };
    format!("{cores}G{} {kind}", section_text(c.section))
}

fn poles(three_phase: bool) -> &'static str {
    if three_phase {
        "4P"
    } else {
        "2P"
    }
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

// ---- Simboli IEC 60617 ----

/// Interruttore automatico (07-13-05): contatto con la croce sul fisso. Alto 22 mm
/// a partire da `y`; restituisce il punto medio della lama, per il comando del
/// differenziale.
fn breaker(d: &mut Drawing, x: f64, y: f64, dev: &Device) -> Pt {
    let pen = Pen::Thick;
    match dev {
        Device::Breaker { .. } => {
            d.line(pt(x, y), pt(x, y + 7.0), pen);
            d.line(pt(x - 1.3, y + 5.7), pt(x + 1.3, y + 8.3), pen);
            d.line(pt(x - 1.3, y + 8.3), pt(x + 1.3, y + 5.7), pen);
            d.line(pt(x, y + 15.0), pt(x - 5.0, y + 7.5), pen);
            d.line(pt(x, y + 15.0), pt(x, y + 22.0), pen);
            pt(x - 2.5, y + 11.25)
        }
        Device::Fuse { .. } => {
            // Fusibile (07-21-01): rettangolo attraversato dal conduttore.
            d.line(pt(x, y), pt(x, y + 22.0), pen);
            d.rect(pt(x - 1.8, y + 6.0), pt(x + 1.8, y + 16.0), pen);
            pt(x, y + 11.0)
        }
    }
}

/// Il differenziale sul conduttore: il toroide (un'ellisse) con il comando tratteggiato
/// che va alla lama dell'interruttore. Alto 12 mm.
fn rcd(d: &mut Drawing, x: f64, y: f64, blade: Pt, r: &Rcd) {
    d.line(pt(x, y), pt(x, y + 12.0), Pen::Thick);
    d.ellipse(pt(x, y + 6.0), 3.2, 1.5, Pen::Thick);
    let lx = x - 7.0;
    d.line(pt(x - 3.2, y + 6.0), pt(lx, y + 6.0), Pen::Dashed);
    d.line(pt(lx, y + 6.0), pt(lx, blade.y), Pen::Dashed);
    d.line(pt(lx, blade.y), blade, Pen::Dashed);
    d.text(
        pt(x + 4.2, y + 6.0),
        format!("Id {}", r.label()),
        2.2,
        Anchor::Left,
    );
}

/// Trattini sul conduttore: quanti conduttori attivi porta la linea (IEC 60617, 03-01-02).
fn ticks(d: &mut Drawing, x: f64, y: f64, n: usize) {
    for k in 0..n {
        let yy = y + k as f64 * 1.6 - (n as f64 - 1.0) * 0.8;
        d.line(pt(x - 1.6, yy + 1.0), pt(x + 1.6, yy - 1.0), Pen::Thin);
    }
}

/// Il simbolo dell'utenza con il terminale in alto in (`x`, `y`).
fn load(d: &mut Drawing, x: f64, y: f64, kind: LoadKind, three_phase: bool) {
    let pen = Pen::Thick;
    match kind {
        LoadKind::Lights => {
            // Punto luce (08-10-01): cerchio con la croce.
            let c = pt(x, y + 4.0);
            d.circle(c, 4.0, pen);
            let k = 4.0 * std::f64::consts::FRAC_1_SQRT_2;
            d.line(pt(c.x - k, c.y - k), pt(c.x + k, c.y + k), pen);
            d.line(pt(c.x - k, c.y + k), pt(c.x + k, c.y - k), pen);
        }
        LoadKind::Sockets => {
            // Presa (11-13-01): il semicerchio con il lato piatto verso il conduttore.
            d.line(pt(x, y), pt(x, y + 2.0), pen);
            d.line(pt(x - 4.5, y + 2.0), pt(x + 4.5, y + 2.0), pen);
            d.arc(pt(x, y + 2.0), 4.5, 0.0, PI, pen);
        }
        LoadKind::Heater => {
            // Elemento riscaldante: rettangolo con la resistenza a zig-zag.
            d.rect(pt(x - 4.0, y), pt(x + 4.0, y + 9.0), pen);
            d.poly(
                &[
                    pt(x, y),
                    pt(x, y + 1.5),
                    pt(x - 2.2, y + 2.5),
                    pt(x + 2.2, y + 4.0),
                    pt(x - 2.2, y + 5.5),
                    pt(x + 2.2, y + 7.0),
                    pt(x, y + 7.8),
                    pt(x, y + 9.0),
                ],
                false,
                Pen::Thin,
            );
        }
        LoadKind::Motor => {
            // Motore (06-04-01): cerchio con la M e il numero di fasi.
            let c = pt(x, y + 5.0);
            d.circle(c, 5.0, pen);
            d.bold(pt(c.x, c.y - 1.0), "M", 3.2, Anchor::Center);
            d.text(
                pt(c.x, c.y + 2.9),
                if three_phase { "3~" } else { "1~" },
                1.8,
                Anchor::Center,
            );
        }
        LoadKind::Subboard => {
            d.rect(pt(x - 5.5, y), pt(x + 5.5, y + 9.0), pen);
            d.bold(pt(x, y + 4.5), "QS", 2.8, Anchor::Center);
        }
        LoadKind::Generic => {
            d.rect(pt(x - 4.5, y), pt(x + 4.5, y + 9.0), pen);
            d.line(pt(x - 4.5, y + 9.0), pt(x + 4.5, y), Pen::Thin);
        }
    }
}

// ---- Fogli ----

fn frame(d: &mut Drawing, board: &Board, sheet: usize, total: usize) {
    let (x0, y0, x1, y1) = FRAME;
    d.rect(pt(x0, y0), pt(x1, y1), Pen::Thick);
    // Cartiglio semplice: titolo, contenuto, foglio. L'esportazione in PDF lo sostituirà
    // con quello completo del progetto.
    let (tx, ty) = TITLE;
    d.rect(pt(tx, ty), pt(x1, y1), Pen::Thick);
    d.line(pt(tx, ty + 16.0), pt(x1, ty + 16.0), Pen::Thin);
    d.line(pt(tx, ty + 28.0), pt(x1, ty + 28.0), Pen::Thin);
    d.line(pt(tx + 130.0, ty + 16.0), pt(tx + 130.0, y1), Pen::Thin);
    d.text(pt(tx + 2.0, ty + 3.5), "Titolo", 2.0, Anchor::Left);
    d.bold(
        pt(tx + 2.0, ty + 10.0),
        short(&board.name, 40),
        5.0,
        Anchor::Left,
    );
    d.text(pt(tx + 2.0, ty + 19.0), "Contenuto", 2.0, Anchor::Left);
    d.text(
        pt(tx + 2.0, ty + 24.0),
        "Schema unifilare del quadro",
        3.0,
        Anchor::Left,
    );
    d.text(pt(tx + 132.0, ty + 19.0), "Foglio", 2.0, Anchor::Left);
    d.bold(
        pt(tx + 132.0, ty + 24.0),
        format!("{sheet} di {total}"),
        3.5,
        Anchor::Left,
    );
    d.text(pt(tx + 2.0, ty + 31.0), "Norme", 2.0, Anchor::Left);
    d.text(
        pt(tx + 2.0, ty + 36.0),
        "CEI 64-8 · simboli IEC 60617",
        2.5,
        Anchor::Left,
    );
    d.text(
        pt(tx + 132.0, ty + 31.0),
        "Disegnato con",
        2.0,
        Anchor::Left,
    );
    d.bold(pt(tx + 132.0, ty + 36.0), "ElectrON", 3.0, Anchor::Left);
}

fn supply_text(board: &Board) -> String {
    format!(
        "{} · sistema {} · Icc presunta {} kA",
        if board.supply.three_phase {
            "3F+N 400/230 V 50 Hz"
        } else {
            "F+N 230 V 50 Hz"
        },
        match board.supply.system {
            System::Tt => "TT",
            System::Tn => "TN-S",
        },
        num(board.supply.icc_ka, 1)
    )
}

/// I fogli dello schema unifilare.
pub fn sheets(board: &Board) -> Vec<Drawing> {
    let report = board.report();
    let n = board.circuits.len();
    let total = n.div_ceil(PER_SHEET).max(1);
    let mut out = Vec::new();
    for s in 0..total {
        let mut d = Drawing::new(A3.0, A3.1);
        frame(&mut d, board, s + 1, total);
        let first = s * PER_SHEET;
        let last = (first + PER_SHEET).min(n);
        let cols = last - first;
        let col_x = |k: usize| FIRST_X + k as f64 * PITCH;
        let bus_end = if cols > 0 {
            col_x(cols - 1) + 12.0
        } else {
            FIRST_X
        };

        if s == 0 {
            // Fornitura e generale.
            d.bold(pt(28.0, 18.0), "Fornitura", 3.0, Anchor::Left);
            d.text(pt(28.0, 23.5), supply_text(board), 2.5, Anchor::Left);
            d.line(pt(MAIN_X, 28.0), pt(MAIN_X, 36.0), Pen::Thick);
            d.poly(
                &[
                    pt(MAIN_X - 1.5, 30.0),
                    pt(MAIN_X, 28.0),
                    pt(MAIN_X + 1.5, 30.0),
                ],
                false,
                Pen::Thick,
            );
            ticks(
                &mut d,
                MAIN_X,
                32.0,
                if board.supply.three_phase { 4 } else { 2 },
            );
            let blade = breaker(&mut d, MAIN_X, 36.0, &board.main);
            d.bold(pt(MAIN_X + 4.0, 44.0), "Generale", 2.5, Anchor::Left);
            d.text(
                pt(MAIN_X + 4.0, 48.5),
                format!(
                    "{} {} · Icu {} kA",
                    device_text(&board.main),
                    poles(board.supply.three_phase),
                    num(board.icu_ka, 1)
                ),
                2.2,
                Anchor::Left,
            );
            if !report.main_ok || !report.icu_ok {
                d.warn_text(
                    pt(MAIN_X + 4.0, 53.0),
                    if !report.main_ok {
                        "taglia insufficiente"
                    } else {
                        "Icu insufficiente"
                    },
                    2.2,
                    Anchor::Left,
                );
            }
            let mut y = 58.0;
            if let Some(r) = &board.main_rcd {
                rcd(&mut d, MAIN_X, y, blade, r);
                y += 12.0;
            }
            d.line(pt(MAIN_X, y), pt(MAIN_X, BUS_Y), Pen::Thick);
            d.dot(pt(MAIN_X, BUS_Y), 0.8);
            d.line(pt(MAIN_X, BUS_Y), pt(bus_end, BUS_Y), Pen::Thick);
            d.line(
                pt(MAIN_X, BUS_Y + 0.9),
                pt(bus_end, BUS_Y + 0.9),
                Pen::Thick,
            );
        } else {
            // Le sbarre continuano dal foglio precedente.
            d.line(pt(MAIN_X, BUS_Y), pt(bus_end, BUS_Y), Pen::Thick);
            d.line(
                pt(MAIN_X, BUS_Y + 0.9),
                pt(bus_end, BUS_Y + 0.9),
                Pen::Thick,
            );
            d.text(
                pt(MAIN_X, BUS_Y - 4.0),
                format!("dal foglio {s}"),
                2.5,
                Anchor::Left,
            );
        }
        d.text(
            pt(bus_end, BUS_Y - 3.0),
            if board.supply.three_phase {
                "L1 L2 L3 N PE"
            } else {
                "L N PE"
            },
            2.2,
            Anchor::Right,
        );
        if s + 1 < total {
            d.text(
                pt(bus_end, BUS_Y + 5.0),
                format!("al foglio {}", s + 2),
                2.5,
                Anchor::Right,
            );
        }

        // Le colonne dei circuiti.
        let table_bottom = TABLE_Y + ROW_H * ROWS.len() as f64;
        for (k, i) in (first..last).enumerate() {
            let c = &board.circuits[i];
            let r = &report.circuits[i];
            let x = col_x(k);
            d.dot(pt(x, BUS_Y + 0.45), 0.9);
            d.line(pt(x, BUS_Y), pt(x, 98.0), Pen::Thick);
            let blade = breaker(&mut d, x, 98.0, &c.device);
            d.text(
                pt(x + 2.5, 112.0),
                device_text(&c.device),
                2.2,
                Anchor::Left,
            );
            d.text(pt(x + 2.5, 115.5), poles(c.three_phase), 2.0, Anchor::Left);
            let mut y = 120.0;
            if let Some(rc) = &c.rcd {
                rcd(&mut d, x, y + 2.0, blade, rc);
                d.line(pt(x, y), pt(x, y + 2.0), Pen::Thick);
                y += 14.0;
            }
            let pen = if r.ok() { Pen::Thick } else { Pen::Warn };
            d.line(pt(x, y), pt(x, 152.0), pen);
            ticks(&mut d, x, 145.0, if c.three_phase { 4 } else { 2 });
            load(&mut d, x, 152.0, c.kind, c.three_phase);
            d.hotspots.push(crate::drawing::Hotspot {
                id: i,
                min: pt(x - PITCH / 2.0, BUS_Y + 2.0),
                max: pt(x + PITCH / 2.0, table_bottom),
            });

            // La colonna della tabella.
            let cell = |row: usize| pt(x, TABLE_Y + ROW_H * (row as f64 + 0.5));
            d.bold(cell(0), format!("{}", i + 1), 2.5, Anchor::Center);
            d.text(cell(1), short(&c.name, 16), 2.2, Anchor::Center);
            d.text(cell(2), r.phase.label(), 2.2, Anchor::Center);
            d.text(cell(3), num(c.p / 1000.0, 1), 2.2, Anchor::Center);
            d.text(cell(4), num(r.ib, 1), 2.2, Anchor::Center);
            let coord = r.checks.coordination && r.checks.overload && r.checks.thermal_ok;
            let dev = format!("{} {}", device_text(&c.device), poles(c.three_phase));
            if coord {
                d.text(cell(5), dev, 2.2, Anchor::Center);
            } else {
                d.warn_text(cell(5), dev, 2.2, Anchor::Center);
            }
            match (&c.rcd, r.earth_ok) {
                (Some(rc), true) => d.text(cell(6), rc.label(), 2.2, Anchor::Center),
                (Some(rc), false) => d.warn_text(cell(6), rc.label(), 2.2, Anchor::Center),
                (None, true) => d.text(
                    cell(6),
                    if r.has_rcd { "a monte" } else { "—" },
                    2.2,
                    Anchor::Center,
                ),
                (None, false) => d.warn_text(cell(6), "manca", 2.2, Anchor::Center),
            }
            d.text(cell(7), cable_text(c), 2.2, Anchor::Center);
            d.text(cell(8), num(c.length, 0), 2.2, Anchor::Center);
            let dv = num(r.checks.drop_pct, 2);
            if r.checks.drop_ok {
                d.text(cell(9), dv, 2.2, Anchor::Center);
            } else {
                d.warn_text(cell(9), dv, 2.2, Anchor::Center);
            }
            if r.ok() {
                d.bold(cell(10), "OK", 2.5, Anchor::Center);
            } else {
                d.warn_text(cell(10), "NO", 2.5, Anchor::Center);
            }
        }

        // La griglia della tabella.
        let tx1 = if cols > 0 {
            col_x(cols - 1) + PITCH / 2.0
        } else {
            FIRST_X
        };
        for row in 0..=ROWS.len() {
            let y = TABLE_Y + ROW_H * row as f64;
            d.line(
                pt(FRAME.0, y),
                pt(tx1, y),
                if row == 0 || row == ROWS.len() {
                    Pen::Thick
                } else {
                    Pen::Thin
                },
            );
        }
        let label_x1 = FIRST_X - PITCH / 2.0;
        d.line(
            pt(label_x1, TABLE_Y),
            pt(label_x1, table_bottom),
            Pen::Thick,
        );
        for k in 1..=cols {
            let x = label_x1 + PITCH * k as f64;
            d.line(pt(x, TABLE_Y), pt(x, table_bottom), Pen::Thin);
        }
        for (row, name) in ROWS.iter().enumerate() {
            d.text(
                pt(FRAME.0 + 2.5, TABLE_Y + ROW_H * (row as f64 + 0.5)),
                *name,
                2.2,
                Anchor::Left,
            );
        }

        // Il riepilogo in alto a destra.
        let x = FRAME.2 - 4.0;
        let mut y = 18.0;
        let mut line = |d: &mut Drawing, s: String, warn: bool| {
            if warn {
                d.warn_text(pt(x, y), s, 2.5, Anchor::Right);
            } else {
                d.text(pt(x, y), s, 2.5, Anchor::Right);
            }
            y += 5.0;
        };
        line(
            &mut d,
            format!(
                "Potenza installata {} kW · contemporaneità {} · {} kW",
                num(report.p_installed / 1000.0, 1),
                num(board.demand, 2),
                num(report.p_demand / 1000.0, 1)
            ),
            false,
        );
        if board.supply.three_phase {
            let [a, b, c] = report.phase_currents;
            line(
                &mut d,
                format!(
                    "Correnti di fase {} / {} / {} A · squilibrio {} %",
                    num(a, 1),
                    num(b, 1),
                    num(c, 1),
                    num(report.unbalance_pct, 0)
                ),
                false,
            );
        } else {
            line(
                &mut d,
                format!("Corrente del generale {} A", num(report.ib_main, 1)),
                false,
            );
        }
        if board.supply.system == System::Tt {
            line(
                &mut d,
                format!("Resistenza di terra RA = {} Ω", num(board.supply.ra, 0)),
                false,
            );
        }
        let bad = report.circuits.iter().filter(|r| !r.ok()).count();
        if bad > 0 || !report.main_ok || !report.icu_ok {
            line(
                &mut d,
                format!(
                    "{} verifiche non superate: vedi le celle in evidenza",
                    bad + usize::from(!report.main_ok) + usize::from(!report.icu_ok)
                ),
                true,
            );
        }
        out.push(d);
    }
    out
}

/// La fase come testo breve, per l'interfaccia.
pub fn phase_text(p: Phase) -> &'static str {
    p.label()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::examples;
    use crate::drawing::Item;

    #[test]
    fn sheets_fit_the_frame() {
        for (_, b) in examples() {
            for d in sheets(&b) {
                for it in &d.items {
                    let pts: Vec<Pt> = match it {
                        Item::Line { a, b, .. } => vec![*a, *b],
                        Item::Poly { pts, .. } => pts.clone(),
                        Item::Circle { c, .. }
                        | Item::Arc { c, .. }
                        | Item::Ellipse { c, .. }
                        | Item::Text { p: c, .. } => vec![*c],
                    };
                    for p in pts {
                        assert!(
                            p.x >= FRAME.0 - 0.01 && p.x <= FRAME.2 + 0.01,
                            "fuori: {it:?}"
                        );
                        assert!(p.y >= FRAME.1 - 0.01 && p.y <= FRAME.3 + 0.01);
                    }
                }
            }
        }
    }

    #[test]
    fn many_circuits_make_more_sheets() {
        let mut b = examples()[0].1.clone();
        let c = b.circuits[0].clone();
        b.circuits = vec![c; 23];
        let s = sheets(&b);
        assert_eq!(s.len(), 3);
        assert_eq!(s[2].hotspots.len(), 3);
        assert_eq!(s[2].hotspots[0].id, 20);
    }

    #[test]
    fn cable_names() {
        let b = &examples()[1].1;
        assert_eq!(cable_text(&b.circuits[0]), "3G1,5 FS17");
        assert_eq!(cable_text(&b.circuits[5]), "5G4 FS17");
    }
}
