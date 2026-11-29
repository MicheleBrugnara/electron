//! I fogli dello schema con la cornice e il cartiglio di `electron-doc`, pronti per lo
//! schermo e per il PDF.

use electron_core::titleblock::{Orientation, Paper, TitleBlock};
use electron_doc as doc;

use crate::board::Board;
use crate::drawing::{Anchor, Drawing, Item, Pen, Pt};
use crate::single_line;

/// L'inchiostro e il colore delle verifiche non superate.
pub const INK: doc::Color = doc::Color::rgb(0.08, 0.09, 0.11);
pub const WARN: doc::Color = doc::Color::rgb(0.80, 0.16, 0.12);

/// Il corpo del carattere rispetto all'altezza delle maiuscole usata nel disegno.
const EM: f32 = 1.4;

fn p(q: Pt) -> doc::Point {
    doc::Point::new(q.x as f32, q.y as f32)
}

fn stroke(pen: Pen) -> doc::Stroke {
    let s = doc::Stroke::new(
        if pen == Pen::Warn { WARN } else { INK },
        pen.width_mm() as f32,
    );
    if pen == Pen::Dashed {
        s.dashed(&[1.5, 1.0])
    } else {
        s.round()
    }
}

/// Un arco di ellisse come spezzata (gli archi del disegno sono piccoli: bastano pochi
/// lati).
fn ellipse_path(c: Pt, rx: f64, ry: f64, a0: f64, a1: f64, closed: bool) -> doc::Path {
    let n = 48;
    let pts: Vec<doc::Point> = (0..=n)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f64 / n as f64;
            doc::Point::new((c.x + rx * a.cos()) as f32, (c.y + ry * a.sin()) as f32)
        })
        .collect();
    doc::Path::polyline(&pts, closed)
}

/// Le primitive del disegno come elementi di `electron-doc`.
pub fn items(d: &Drawing) -> Vec<doc::Item> {
    let mut out = doc::Drawing::new(d.width as f32, d.height as f32);
    for it in &d.items {
        match it {
            Item::Line { a, b, pen } => out.line(p(*a), p(*b), stroke(*pen)),
            Item::Poly { pts, closed, pen } => {
                let pts: Vec<doc::Point> = pts.iter().map(|q| p(*q)).collect();
                out.stroke(doc::Path::polyline(&pts, *closed), stroke(*pen));
            }
            Item::Circle { c, r, pen, filled } => {
                let path = doc::Path::circle(p(*c), *r as f32);
                if *filled {
                    out.fill(path, INK);
                } else {
                    out.stroke(path, stroke(*pen));
                }
            }
            Item::Arc { c, r, a0, a1, pen } => {
                out.stroke(ellipse_path(*c, *r, *r, *a0, *a1, false), stroke(*pen));
            }
            Item::Ellipse { c, rx, ry, pen } => {
                out.stroke(
                    ellipse_path(*c, *rx, *ry, 0.0, std::f64::consts::TAU, true),
                    stroke(*pen),
                );
            }
            Item::Text {
                p: at,
                s,
                size,
                anchor,
                bold,
                pen,
            } => out.text(
                doc::Text::new(s.clone(), p(*at), *size as f32 * EM)
                    .weight(if *bold {
                        doc::Weight::SemiBold
                    } else {
                        doc::Weight::Regular
                    })
                    .color(if *pen == Pen::Warn { WARN } else { INK })
                    .align(
                        match anchor {
                            Anchor::Left => doc::AlignX::Left,
                            Anchor::Center => doc::AlignX::Center,
                            Anchor::Right => doc::AlignX::Right,
                        },
                        doc::AlignY::Center,
                    ),
            ),
        }
    }
    out.items
}

/// Il cartiglio dello schema: quello scritto dall'utente, con il titolo del quadro e il
/// foglio A3 orizzontale quando mancano.
pub fn title_block(board: &Board, tb: &TitleBlock) -> TitleBlock {
    let mut t = tb.clone();
    if t.title.trim().is_empty() {
        t.title = board.name.clone();
    }
    if t.subtitle.trim().is_empty() {
        t.subtitle = "Schema unifilare del quadro".into();
    }
    t.paper = Paper::A3;
    t.orientation = Orientation::Landscape;
    t
}

/// I fogli completi: schema, cornice e cartiglio.
pub fn pages(board: &Board, tb: &TitleBlock) -> Vec<doc::Drawing> {
    let tb = title_block(board, tb);
    let sheets = single_line::sheets(board);
    let n = sheets.len();
    sheets
        .iter()
        .enumerate()
        .map(|(i, d)| doc::sheet::page(items(d), &tb, tb.paper, tb.orientation, i + 1, n))
        .collect()
}

/// Lo schema in PDF, un foglio per pagina.
pub fn pdf(board: &Board, tb: &TitleBlock) -> Vec<u8> {
    let t = title_block(board, tb);
    doc::pdf::document(
        &pages(board, tb),
        doc::pdf::MM,
        &doc::pdf::Info {
            title: t.title,
            author: t.author,
            subject: t.subtitle,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::examples;

    #[test]
    fn layout_matches_the_doc_frame() {
        let l = doc::sheet::layout(Paper::A3, Orientation::Landscape);
        let (x0, y0, x1, y1) = single_line::FRAME;
        assert!((l.inner.x as f64 - x0).abs() < 0.01);
        assert!((l.inner.y as f64 - y0).abs() < 0.01);
        assert!((l.inner.right() as f64 - x1).abs() < 0.01);
        assert!((l.inner.bottom() as f64 - y1).abs() < 0.01);
    }

    #[test]
    fn nothing_under_the_title_block() {
        let l = doc::sheet::layout(Paper::A3, Orientation::Landscape);
        let t = l.title;
        for (_, b) in examples() {
            for d in single_line::sheets(&b) {
                for it in &d.items {
                    let q = match it {
                        Item::Line { a, .. } => *a,
                        Item::Text { p, .. } => *p,
                        Item::Circle { c, .. } => *c,
                        _ => continue,
                    };
                    let inside = q.x as f32 > t.x
                        && (q.x as f32) < t.right()
                        && q.y as f32 > t.y
                        && (q.y as f32) < t.bottom();
                    assert!(!inside, "sotto il cartiglio: {it:?}");
                }
            }
        }
    }

    #[test]
    fn pdf_has_a_page_per_sheet() {
        let mut b = examples()[0].1.clone();
        let c = b.circuits[0].clone();
        b.circuits = vec![c; 12];
        let pages = pages(&b, &TitleBlock::default());
        assert_eq!(pages.len(), 2);
        let bytes = pdf(&b, &TitleBlock::default());
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 10_000);
    }
}
