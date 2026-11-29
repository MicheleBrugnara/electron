//! Il fronte del quadro: i dispositivi sulle guide DIN, in moduli da 17,5 mm, e la scelta
//! del centralino più piccolo che li contiene lasciando una riserva per ampliamenti.

use electron_power::protection::Device;

use crate::board::{Board, Rcd};
use crate::drawing::{pt, Anchor, Drawing, Hotspot, Pen};
use crate::single_line::{device_text, num, short, A3};

/// Larghezza di un modulo DIN, mm.
pub const MODULE: f64 = 17.5;
/// Riserva minima di moduli liberi richiesta nel centralino.
pub const SPARE: f64 = 0.2;

/// I centralini in commercio: moduli per fila e numero di file.
pub const ENCLOSURES: [(usize, usize); 7] = [
    (12, 1),
    (12, 2),
    (12, 3),
    (18, 3),
    (18, 4),
    (24, 4),
    (24, 5),
];

/// Un dispositivo sulla guida.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    /// Sigla: Q0, Q1, ...
    pub tag: String,
    /// Prima riga di testo (taglia).
    pub rating: String,
    /// Seconda riga (circuito servito).
    pub label: String,
    pub width: usize,
    /// Indice del circuito, se il modulo appartiene a un circuito.
    pub circuit: Option<usize>,
    pub rcd: bool,
}

fn device_modules(d: &Device, three_phase: bool) -> usize {
    match d {
        // Magnetotermico 1P+N compatto in 2 moduli, quadripolare in 4.
        Device::Breaker { .. } => {
            if three_phase {
                4
            } else {
                2
            }
        }
        // Portafusibili sezionabile: un modulo per polo.
        Device::Fuse { .. } => {
            if three_phase {
                4
            } else {
                2
            }
        }
    }
}

fn rcd_modules(three_phase: bool) -> usize {
    if three_phase {
        4
    } else {
        2
    }
}

fn rcd_text(r: &Rcd) -> String {
    r.label()
}

/// I dispositivi nell'ordine di montaggio: generale, differenziale generale, poi i
/// circuiti, ognuno con il suo differenziale.
pub fn modules(board: &Board) -> Vec<Module> {
    let three = board.supply.three_phase;
    let mut out = vec![Module {
        tag: "Q0".into(),
        rating: device_text(&board.main),
        label: "Generale".into(),
        width: device_modules(&board.main, three),
        circuit: None,
        rcd: false,
    }];
    if let Some(r) = &board.main_rcd {
        out.push(Module {
            tag: "Q0D".into(),
            rating: rcd_text(r),
            label: "Diff. generale".into(),
            width: rcd_modules(three),
            circuit: None,
            rcd: true,
        });
    }
    for (i, c) in board.circuits.iter().enumerate() {
        if let Some(r) = &c.rcd {
            out.push(Module {
                tag: format!("Q{}D", i + 1),
                rating: rcd_text(r),
                label: short(&c.name, 12),
                width: rcd_modules(c.three_phase),
                circuit: Some(i),
                rcd: true,
            });
        }
        out.push(Module {
            tag: format!("Q{}", i + 1),
            rating: device_text(&c.device),
            label: short(&c.name, 12),
            width: device_modules(&c.device, c.three_phase),
            circuit: Some(i),
            rcd: false,
        });
    }
    out
}

/// Il centralino scelto: moduli per fila, file, moduli occupati.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Enclosure {
    pub per_row: usize,
    pub rows: usize,
    pub used: usize,
}

impl Enclosure {
    pub fn total(&self) -> usize {
        self.per_row * self.rows
    }
    pub fn spare(&self) -> usize {
        self.total() - self.used
    }
}

/// Dispone i moduli sulle file senza spezzare un dispositivo tra due file.
fn place(mods: &[Module], per_row: usize) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut fill = 0;
    for (i, m) in mods.iter().enumerate() {
        if fill + m.width > per_row && fill > 0 {
            rows.push(Vec::new());
            fill = 0;
        }
        rows.last_mut().unwrap().push(i);
        fill += m.width;
    }
    rows
}

/// Il centralino più piccolo che contiene tutto con almeno il 20 % di moduli liberi.
pub fn enclosure(board: &Board) -> Enclosure {
    let mods = modules(board);
    let used: usize = mods.iter().map(|m| m.width).sum();
    for (per_row, rows) in ENCLOSURES {
        let fits = place(&mods, per_row).len() <= rows;
        let total = per_row * rows;
        if fits && (total - used.min(total)) as f64 >= SPARE * total as f64 {
            return Enclosure {
                per_row,
                rows,
                used,
            };
        }
    }
    let per_row = 24;
    Enclosure {
        per_row,
        rows: place(&mods, per_row).len(),
        used,
    }
}

/// Il foglio con il fronte del quadro.
pub fn sheet(board: &Board) -> Drawing {
    let mods = modules(board);
    let enc = enclosure(board);
    let rows = place(&mods, enc.per_row);
    let n_rows = enc.rows.max(rows.len());
    let mut d = Drawing::new(A3.0, A3.1);
    d.bold(pt(29.0, 21.0), "Fronte quadro", 3.0, Anchor::Left);
    d.text(
        pt(29.0, 26.5),
        format!(
            "Centralino {} moduli ({} file da {}): occupati {}, liberi {} ({} %)",
            enc.total(),
            enc.rows,
            enc.per_row,
            enc.used,
            enc.spare(),
            num(100.0 * enc.spare() as f64 / enc.total() as f64, 0)
        ),
        2.5,
        Anchor::Left,
    );

    // Area disponibile: sopra il cartiglio (y < 238) e dentro la cornice.
    let (ax0, ay0, ax1, ay1) = (35.0, 36.0, 395.0, 236.0);
    let row_h_mm = 90.0; // altezza di una fila nel centralino reale (guida + coprimorsetti)
    let w_mm = enc.per_row as f64 * MODULE + 40.0;
    let h_mm = n_rows as f64 * row_h_mm + 20.0;
    let k = ((ax1 - ax0) / w_mm).min((ay1 - ay0) / h_mm).min(1.0);
    let w = w_mm * k;
    let h = h_mm * k;
    let x0 = ax0 + (ax1 - ax0 - w) / 2.0;
    let y0 = ay0;
    // Il guscio del centralino.
    d.rect(pt(x0, y0), pt(x0 + w, y0 + h), Pen::Thick);
    d.rect(
        pt(x0 + 3.0 * k, y0 + 3.0 * k),
        pt(x0 + w - 3.0 * k, y0 + h - 3.0 * k),
        Pen::Thin,
    );
    let m = MODULE * k;
    let rail_x0 = x0 + 20.0 * k;
    for r in 0..n_rows {
        let ry = y0 + 10.0 * k + r as f64 * row_h_mm * k;
        let cy = ry + row_h_mm * k / 2.0;
        // La guida DIN e la finestra della mostrina.
        d.line(
            pt(rail_x0 - 8.0 * k, cy),
            pt(rail_x0 + enc.per_row as f64 * m + 8.0 * k, cy),
            Pen::Dashed,
        );
        let dev_h = 45.0 * k;
        let top = cy - dev_h / 2.0;
        let mut x = rail_x0;
        let row = rows.get(r).cloned().unwrap_or_default();
        for i in row {
            let md = &mods[i];
            let dw = md.width as f64 * m;
            d.rect(pt(x + 0.3, top), pt(x + dw - 0.3, top + dev_h), Pen::Thick);
            // La leva di manovra.
            let lw = (md.width as f64 * m * 0.7).min(m * 2.5);
            let lx = x + (dw - lw) / 2.0;
            d.rect(pt(lx, cy - 4.0 * k), pt(lx + lw, cy + 4.0 * k), Pen::Thin);
            if md.rcd {
                // Il tasto di prova T.
                d.circle(pt(x + dw - 3.5 * k, top + 5.0 * k), 2.0 * k, Pen::Thin);
                d.text(
                    pt(x + dw - 3.5 * k, top + 5.0 * k),
                    "T",
                    1.6 * k.max(0.8),
                    Anchor::Center,
                );
            }
            let fs = (2.2 * k).max(1.6);
            d.bold(
                pt(x + dw / 2.0, top + 9.0 * k),
                md.tag.clone(),
                fs,
                Anchor::Center,
            );
            d.text(
                pt(x + dw / 2.0, top + dev_h - 9.0 * k),
                md.rating.clone(),
                fs * 0.85,
                Anchor::Center,
            );
            // L'etichetta sotto il dispositivo, come la targhetta del centralino.
            d.text(
                pt(x + dw / 2.0, top + dev_h + 5.0 * k),
                md.label.clone(),
                fs * 0.85,
                Anchor::Center,
            );
            if let Some(c) = md.circuit {
                d.hotspots.push(Hotspot {
                    id: c,
                    min: pt(x, top),
                    max: pt(x + dw, top + dev_h + 7.0 * k),
                });
            }
            x += dw;
        }
        // I moduli liberi con i copriforo.
        while x + m <= rail_x0 + enc.per_row as f64 * m + 0.01 {
            d.rect(
                pt(x + 0.8, top + 6.0 * k),
                pt(x + m - 0.8, top + dev_h - 6.0 * k),
                Pen::Dashed,
            );
            x += m;
        }
    }
    d.text(
        pt(x0, y0 + h + 6.0),
        format!(
            "Moduli DIN da {} mm, scala 1:{}. Riserva minima richiesta {} %.",
            num(MODULE, 1),
            num(1.0 / k, 1),
            num(SPARE * 100.0, 0)
        ),
        2.2,
        Anchor::Left,
    );
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::examples;

    #[test]
    fn enclosure_leaves_spare_modules() {
        for (_, b) in examples() {
            let e = enclosure(&b);
            assert!(e.spare() as f64 >= SPARE * e.total() as f64, "{e:?}");
            let mods = modules(&b);
            assert_eq!(e.used, mods.iter().map(|m| m.width).sum::<usize>());
        }
    }

    #[test]
    fn devices_are_not_split_across_rows() {
        let b = examples()[1].1.clone();
        let mods = modules(&b);
        for row in place(&mods, 12) {
            let w: usize = row.iter().map(|i| mods[*i].width).sum();
            assert!(w <= 12);
        }
    }
}
