//! Lo schema multifilare del quadro: ogni conduttore disegnato, dalle sbarre L1-L2-L3-N
//! ai poli degli interruttori, ai differenziali, alla morsettiera e alle utenze. È lo
//! schema che serve a chi cabla il quadro.

use electron_power::protection::Device;

use crate::board::{Board, Circuit, Phase};
use crate::drawing::{pt, Anchor, Drawing, Hotspot, Pen};
use crate::single_line::{
    breaker, cable_text, device_text, load, num, short, supply_text, A3, PER_SHEET,
};

const FIRST_X: f64 = 95.0;
const PITCH: f64 = 30.0;
/// Distanza tra i conduttori di un circuito.
const GAP: f64 = 3.6;
/// Le sbarre: L1, L2, L3, N; il PE corre in basso.
const BAR_Y: [f64; 4] = [44.0, 50.0, 56.0, 62.0];
const PE_Y: f64 = 222.0;
const BREAKER_Y: f64 = 76.0;
const RCD_Y: f64 = 108.0;
const TERM_Y: f64 = 150.0;
const LOAD_Y: f64 = 185.0;

/// I conduttori di un circuito: indice della sbarra (0-2 fasi, 3 neutro).
fn conductors(c: &Circuit, phase: Phase) -> Vec<usize> {
    if c.three_phase {
        vec![0, 1, 2, 3]
    } else {
        let l = match phase {
            Phase::L2 => 1,
            Phase::L3 => 2,
            _ => 0,
        };
        vec![l, 3]
    }
}

fn bar_name(k: usize) -> &'static str {
    ["L1", "L2", "L3", "N"][k]
}

/// Gli interruttori di tutti i poli, uniti dal comando meccanico tratteggiato.
fn multipole(d: &mut Drawing, xs: &[f64], y: f64, dev: &Device) -> f64 {
    let mut blades = Vec::new();
    for x in xs {
        blades.push(breaker(d, *x, y, dev));
    }
    if blades.len() > 1 {
        let first = blades[0];
        let last = blades[blades.len() - 1];
        d.line(pt(first.x - 1.0, first.y), pt(last.x, last.y), Pen::Dashed);
    }
    blades.first().map(|b| b.y).unwrap_or(y)
}

/// Il differenziale: un riquadro attraversato da tutti i conduttori, con il simbolo IΔ.
fn rcd_box(d: &mut Drawing, xs: &[f64], y: f64, label: &str) {
    let x0 = xs.first().copied().unwrap_or(0.0) - 2.5;
    let x1 = xs.last().copied().unwrap_or(0.0) + 2.5;
    d.rect(pt(x0, y), pt(x1, y + 12.0), Pen::Thick);
    for x in xs {
        d.line(pt(*x, y - 4.0), pt(*x, y), Pen::Thick);
        d.line(pt(*x, y + 12.0), pt(*x, y + 16.0), Pen::Thick);
    }
    d.bold(pt(x1 + 1.5, y + 4.0), "IΔ", 2.4, Anchor::Left);
    d.text(pt(x1 + 1.5, y + 8.5), label.to_string(), 2.0, Anchor::Left);
}

/// Un morsetto: il cerchietto con il numero.
fn terminal(d: &mut Drawing, x: f64, y: f64, n: usize) {
    d.circle(pt(x, y), 1.1, Pen::Thin);
    d.text(pt(x, y + 3.2), format!("{n}"), 1.6, Anchor::Center);
}

pub fn sheets(board: &Board) -> Vec<Drawing> {
    let phases = board.phases();
    let report = board.report();
    let n = board.circuits.len();
    let total = n.div_ceil(PER_SHEET).max(1);
    let three = board.supply.three_phase;
    let bars: Vec<usize> = if three { vec![0, 1, 2, 3] } else { vec![0, 3] };
    let mut out = Vec::new();
    // Numerazione continua dei morsetti di X1.
    let mut term = 1;
    for s in 0..total {
        let mut d = Drawing::new(A3.0, A3.1);
        let first = s * PER_SHEET;
        let last = (first + PER_SHEET).min(n);
        let cols = last - first;
        let col_x = |k: usize| FIRST_X + k as f64 * PITCH;
        let bar_end = if cols > 0 {
            col_x(cols - 1) + 12.0
        } else {
            FIRST_X
        };
        let bar_y = |k: usize| {
            BAR_Y[if three {
                k
            } else if k == 3 {
                1
            } else {
                0
            }]
        };
        let bar_x0 = 44.0;

        d.bold(pt(29.0, 21.0), "Schema multifilare", 3.0, Anchor::Left);
        d.text(pt(29.0, 26.5), supply_text(board), 2.5, Anchor::Left);

        // Le sbarre.
        for k in &bars {
            let y = bar_y(*k);
            d.line(pt(bar_x0, y), pt(bar_end, y), Pen::Thick);
            d.text(pt(bar_end + 2.0, y), bar_name(*k), 2.2, Anchor::Left);
        }
        d.line(pt(bar_x0, PE_Y), pt(bar_end, PE_Y), Pen::Thick);
        d.text(pt(bar_end + 2.0, PE_Y), "PE", 2.2, Anchor::Left);

        if s == 0 {
            // Il generale a sinistra, che alimenta le sbarre dal basso.
            let xs: Vec<f64> = (0..bars.len()).map(|i| 31.0 + i as f64 * GAP).collect();
            d.bold(pt(xs[xs.len() - 1] + 3.0, 116.0), "Q0", 2.2, Anchor::Left);
            // Il generale si disegna più in basso e risale alle sbarre.
            multipole(&mut d, &xs, 120.0, &board.main);
            d.text(
                pt(xs[xs.len() - 1] + 3.0, 133.0),
                device_text(&board.main),
                2.0,
                Anchor::Left,
            );
            let y_top = 120.0;
            if let Some(r) = &board.main_rcd {
                rcd_box(&mut d, &xs, 150.0, &r.label());
                d.line(pt(xs[0], 142.0), pt(xs[0], 146.0), Pen::Thick);
                for x in &xs {
                    d.line(pt(*x, 142.0), pt(*x, 146.0), Pen::Thick);
                }
                for x in &xs {
                    d.line(pt(*x, 166.0), pt(*x, 176.0), Pen::Thick);
                    d.poly(
                        &[pt(*x - 1.2, 174.0), pt(*x, 176.0), pt(*x + 1.2, 174.0)],
                        false,
                        Pen::Thick,
                    );
                }
                d.text(pt(29.0, 181.0), "dalla fornitura", 2.0, Anchor::Left);
            } else {
                for x in &xs {
                    d.line(pt(*x, 142.0), pt(*x, 160.0), Pen::Thick);
                }
                d.text(pt(29.0, 165.0), "dalla fornitura", 2.0, Anchor::Left);
            }
            // Dal generale alle sbarre.
            for (i, k) in bars.iter().enumerate() {
                let x = xs[i];
                let y = bar_y(*k);
                d.line(pt(x, y_top), pt(x, y), Pen::Thick);
                d.line(pt(x, y), pt(bar_x0, y), Pen::Thick);
                d.dot(pt(x, y), 0.7);
            }
            d.line(pt(31.0 - 2.0, 200.0), pt(31.0 - 2.0, PE_Y), Pen::Thin);
            d.line(pt(31.0 - 2.0, PE_Y), pt(bar_x0, PE_Y), Pen::Thin);
            d.text(pt(29.0, 197.0), "PE dal collettore", 2.0, Anchor::Left);
        } else {
            d.text(
                pt(bar_x0, BAR_Y[0] - 4.0),
                format!("dal foglio {s}"),
                2.5,
                Anchor::Left,
            );
        }

        for (k, i) in (first..last).enumerate() {
            let c = &board.circuits[i];
            let r = &report.circuits[i];
            let x = col_x(k);
            let cond = conductors(c, phases[i]);
            let m = cond.len() as f64;
            let xs: Vec<f64> = (0..cond.len())
                .map(|j| x - (m - 1.0) * GAP / 2.0 + j as f64 * GAP)
                .collect();
            // Dalle sbarre ai poli.
            for (j, b) in cond.iter().enumerate() {
                let y = bar_y(*b);
                d.dot(pt(xs[j], y), 0.7);
                d.line(pt(xs[j], y), pt(xs[j], BREAKER_Y), Pen::Thick);
            }
            multipole(&mut d, &xs, BREAKER_Y, &c.device);
            d.text(
                pt(xs[xs.len() - 1] + 2.5, BREAKER_Y + 11.0),
                device_text(&c.device),
                2.0,
                Anchor::Left,
            );
            d.bold(
                pt(xs[0] - 2.5, BREAKER_Y + 5.0),
                format!("Q{}", i + 1),
                2.0,
                Anchor::Right,
            );
            let pen = if r.ok() { Pen::Thick } else { Pen::Warn };
            let mut y = BREAKER_Y + 22.0;
            if let Some(rc) = &c.rcd {
                for xx in &xs {
                    d.line(pt(*xx, y), pt(*xx, RCD_Y - 4.0), Pen::Thick);
                }
                rcd_box(&mut d, &xs, RCD_Y, &rc.label());
                y = RCD_Y + 16.0;
            }
            for xx in &xs {
                d.line(pt(*xx, y), pt(*xx, TERM_Y - 1.1), pen);
            }
            // Morsettiera X1 e il PE.
            let pe_x = xs[xs.len() - 1] + GAP;
            for xx in xs.iter().chain(std::iter::once(&pe_x)) {
                terminal(&mut d, *xx, TERM_Y, term);
                term += 1;
            }
            d.line(pt(pe_x, TERM_Y + 1.1), pt(pe_x, TERM_Y + 6.0), Pen::Thin);
            d.line(
                pt(pe_x, TERM_Y + 6.0),
                pt(pe_x + 2.5, TERM_Y + 6.0),
                Pen::Thin,
            );
            d.line(
                pt(pe_x + 2.5, TERM_Y + 6.0),
                pt(pe_x + 2.5, PE_Y),
                Pen::Thin,
            );
            d.dot(pt(pe_x, PE_Y), 0.6);
            if k == 0 {
                d.text(pt(xs[0] - 3.5, TERM_Y), "X1", 2.0, Anchor::Right);
            }
            // Il cavo verso l'utenza.
            for xx in xs.iter().chain(std::iter::once(&pe_x)) {
                d.line(pt(*xx, TERM_Y + 1.1), pt(*xx, TERM_Y + 6.0), Pen::Thin);
            }
            let x0 = xs[0] - 1.5;
            let x1 = pe_x + 1.5;
            d.poly(
                &[
                    pt(x0, TERM_Y + 6.0),
                    pt(x1, TERM_Y + 6.0),
                    pt(x, LOAD_Y - 9.0),
                ],
                true,
                Pen::Thin,
            );
            d.line(pt(x, LOAD_Y - 9.0), pt(x, LOAD_Y), pen);
            d.text(
                pt(pe_x + 3.5, TERM_Y + 12.0),
                cable_text(c),
                1.9,
                Anchor::Left,
            );
            load(&mut d, x, LOAD_Y, c.kind, c.three_phase);
            d.text(
                pt(x, LOAD_Y + 15.0),
                format!("{}. {}", i + 1, short(&c.name, 13)),
                2.0,
                Anchor::Center,
            );
            d.text(
                pt(x, LOAD_Y + 19.0),
                format!("{} kW", num(c.p / 1000.0, 1)),
                1.9,
                Anchor::Center,
            );
            d.hotspots.push(Hotspot {
                id: i,
                min: pt(x - PITCH / 2.0, BAR_Y[3] + 4.0),
                max: pt(x + PITCH / 2.0, PE_Y - 2.0),
            });
        }
        if s + 1 < total {
            d.text(
                pt(bar_end, BAR_Y[0] - 4.0),
                format!("al foglio {}", s + 2),
                2.5,
                Anchor::Right,
            );
        }
        out.push(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::examples;
    use crate::drawing::Item;
    use crate::single_line::FRAME;

    #[test]
    fn inside_the_frame() {
        let (x0, y0, x1, y1) = FRAME;
        for (_, b) in examples() {
            for d in sheets(&b) {
                for it in &d.items {
                    if let Item::Line { a, b, .. } = it {
                        for p in [a, b] {
                            assert!(p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1, "{it:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn terminals_are_numbered_across_sheets() {
        let mut b = examples()[0].1.clone();
        let c = b.circuits[0].clone();
        b.circuits = vec![c; 12];
        let s = sheets(&b);
        assert_eq!(s.len(), 2);
        // 12 circuiti monofase: 3 morsetti ciascuno (L, N, PE), l'ultimo è il 36.
        let has = |d: &Drawing, t: &str| {
            d.items
                .iter()
                .any(|it| matches!(it, Item::Text { s, .. } if s == t))
        };
        assert!(has(&s[1], "36"));
        assert!(!has(&s[0], "36"));
    }
}
