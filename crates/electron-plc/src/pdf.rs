//! Il programma in PDF su fogli A3 con cornice e cartiglio: i segmenti impaginati e, in
//! fondo, la tabella delle variabili.

use electron_core::titleblock::{Orientation, Paper, TitleBlock};
use electron_doc as doc;
use electron_doc::{AlignX, AlignY, Point, Stroke, Text, Weight};

use crate::addr::Addr;
use crate::draw::{self, INK, MUTED};
use crate::ladder::Program;

/// Il cartiglio: quello dell'utente, con il nome del programma quando manca.
pub fn title_block(prog: &Program, tb: &TitleBlock) -> TitleBlock {
    let mut t = tb.clone();
    if t.title.trim().is_empty() {
        t.title = prog.name.clone();
    }
    if t.subtitle.trim().is_empty() {
        t.subtitle = "Programma PLC in linguaggio a contatti (IEC 61131-3)".into();
    }
    t.paper = Paper::A3;
    t.orientation = Orientation::Landscape;
    t
}

fn text(d: &mut doc::Drawing, s: impl Into<String>, at: Point, size: f32, bold: bool) {
    d.text(
        Text::new(s, at, size)
            .color(if bold { INK } else { MUTED })
            .weight(if bold {
                Weight::SemiBold
            } else {
                Weight::Regular
            })
            .align(AlignX::Left, AlignY::Center),
    );
}

fn area(a: Addr) -> &'static str {
    match a {
        Addr::I(_) => "Ingresso",
        Addr::Q(_) => "Uscita",
        Addr::M(_) => "Merker",
        Addr::T(_) => "Temporizzatore",
        Addr::C(_) => "Contatore",
    }
}

/// Il contenuto dei fogli (senza cornice), già impaginato in mm.
pub fn contents(prog: &Program) -> Vec<Vec<doc::Item>> {
    let l = doc::sheet::layout(Paper::A3, Orientation::Landscape);
    let inner = l.inner;
    let x0 = inner.x + 4.0;
    let top = inner.y + 6.0;
    // I segmenti stanno sopra il cartiglio, che occupa tutta la fascia in basso a destra.
    let bottom = l.title.y - 4.0;
    let width = draw::width(prog).min(inner.width - 8.0);
    let mut pages: Vec<Vec<doc::Item>> = Vec::new();
    let mut d = doc::Drawing::new(0.0, 0.0);
    text(&mut d, prog.name.clone(), Point::new(x0, top), 4.0, true);
    let mut y = top + 6.0;
    for line in wrap(&prog.description, 170) {
        text(&mut d, line, Point::new(x0, y), 2.6, false);
        y += 4.2;
    }
    y += 3.0;
    for i in 0..prog.rungs.len() {
        let (r, _) = draw::rung(prog, i, None, None, width);
        if y + r.height > bottom && !d.items.is_empty() {
            pages.push(std::mem::take(&mut d.items));
            y = top;
        }
        let h = r.height;
        d.items.push(doc::Item::Group {
            transform: doc::Transform::translate(x0, y),
            clip: None,
            items: r.items,
        });
        y += h;
    }
    pages.push(std::mem::take(&mut d.items));

    // La tabella delle variabili su un foglio a parte.
    let mut d = doc::Drawing::new(0.0, 0.0);
    text(
        &mut d,
        "Tabella delle variabili",
        Point::new(x0, top),
        4.0,
        true,
    );
    let cols = [0.0, 22.0, 56.0, 98.0];
    let heads = ["Indirizzo", "Simbolo", "Tipo", "Commento"];
    let mut y = top + 9.0;
    for (c, h) in cols.iter().zip(heads) {
        text(&mut d, h, Point::new(x0 + c, y), 2.8, true);
    }
    let rule = |d: &mut doc::Drawing, y: f32| {
        d.line(
            Point::new(x0, y),
            Point::new(x0 + 220.0, y),
            Stroke::new(INK, 0.25),
        )
    };
    rule(&mut d, y + 2.8);
    y += 7.0;
    for s in &prog.symbols {
        let kind = match s.addr {
            Addr::I(_) if s.nc => format!("{} NC", area(s.addr)),
            Addr::I(_) if s.momentary => format!("{} (pulsante)", area(s.addr)),
            _ => area(s.addr).to_string(),
        };
        text(
            &mut d,
            s.addr.to_string(),
            Point::new(x0 + cols[0], y),
            2.6,
            true,
        );
        text(
            &mut d,
            s.name.clone(),
            Point::new(x0 + cols[1], y),
            2.6,
            true,
        );
        text(&mut d, kind, Point::new(x0 + cols[2], y), 2.6, false);
        text(
            &mut d,
            s.comment.clone(),
            Point::new(x0 + cols[3], y),
            2.6,
            false,
        );
        y += 5.6;
    }
    rule(&mut d, y - 2.8);
    pages.push(d.items);
    pages
}

fn wrap(s: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for w in s.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > n {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// I fogli completi.
pub fn pages(prog: &Program, tb: &TitleBlock) -> Vec<doc::Drawing> {
    let t = title_block(prog, tb);
    let c = contents(prog);
    let n = c.len();
    c.into_iter()
        .enumerate()
        .map(|(i, items)| doc::sheet::page(items, &t, t.paper, t.orientation, i + 1, n))
        .collect()
}

pub fn pdf(prog: &Program, tb: &TitleBlock) -> Vec<u8> {
    let t = title_block(prog, tb);
    doc::pdf::document(
        &pages(prog, tb),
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
    use crate::examples;

    #[test]
    fn every_example_prints() {
        for p in examples::all() {
            let pages = pages(&p, &TitleBlock::default());
            assert!(pages.len() >= 2);
            let bytes = pdf(&p, &TitleBlock::default());
            assert!(bytes.starts_with(b"%PDF"));
        }
    }

    #[test]
    fn rungs_stay_above_the_title_block() {
        let l = doc::sheet::layout(Paper::A3, Orientation::Landscape);
        for p in examples::all() {
            for page in contents(&p) {
                let d = doc::Drawing {
                    width: 420.0,
                    height: 297.0,
                    items: page,
                };
                let b = d.bounds().unwrap();
                assert!(b.bottom() <= l.title.y, "{}: {b:?}", p.name);
            }
        }
    }

    #[test]
    fn wraps() {
        assert_eq!(wrap("aa bb cc", 5), vec!["aa bb", "cc"]);
    }
}
