//! La relazione tecnica del progetto in PDF: dati generali, norme di riferimento, per ogni
//! parte le verifiche con l'esito e gli apparecchi da prevedere, i grafici e in fondo gli
//! schemi del quadro su fogli A3 con il cartiglio.

use electron_core::titleblock::{Orientation, Paper, TitleBlock};
use electron_doc as doc;
use electron_doc::report::Block;

use crate::project::{Project, NORMS};
use crate::Status;

/// Un grafico da mettere nella relazione, sotto la parte con lo stesso titolo.
pub struct Figure {
    /// Il titolo della parte a cui appartiene (per esempio "Impianto fotovoltaico").
    pub section: String,
    pub title: String,
    pub drawing: doc::Drawing,
    pub caption: String,
}

fn status_text(s: Status) -> &'static str {
    match s {
        Status::Ok => "OK",
        Status::Warn => "Da valutare",
        Status::Fail => "NON OK",
    }
}

/// I blocchi della relazione.
pub fn blocks(p: &Project, tb: &TitleBlock, figures: &[Figure], drawings: usize) -> Vec<Block> {
    let sections = p.sections();
    let (ok, warn, fail) = p.tally();
    let mut b = vec![
        Block::Heading {
            text: p.name.clone(),
            new_page: false,
        },
        Block::Paragraph("Relazione tecnica di progetto".into()),
        Block::Paragraph(p.description.clone()),
    ];
    let mut facts = vec![("Luogo".to_string(), p.place.clone())];
    let mut fact = |k: &str, v: &str| {
        if !v.trim().is_empty() {
            facts.push((k.to_string(), v.to_string()));
        }
    };
    fact("Committente / azienda", &tb.company);
    fact("Progettista", &tb.author);
    fact("Controllato da", &tb.checked_by);
    fact("N. documento", &tb.drawing_number);
    fact("Revisione", &tb.revision);
    fact("Data", &tb.date);
    facts.push((
        "Esito delle verifiche".into(),
        format!("{ok} superate, {warn} da valutare, {fail} non superate"),
    ));
    b.push(Block::Facts(facts));
    b.push(Block::Subheading("Contenuto".into()));
    let mut rows: Vec<Vec<String>> = sections
        .iter()
        .map(|s| {
            let n = s.checks.len();
            let bad = s.checks.iter().filter(|c| c.status != Status::Ok).count();
            vec![
                s.title.clone(),
                s.norms.to_string(),
                format!("{} su {n}", n - bad),
                status_text(s.status()).to_string(),
            ]
        })
        .collect();
    if drawings > 0 {
        rows.push(vec![
            "Allegato: schemi del quadro".into(),
            "CEI EN 60617 · CEI EN 61082".into(),
            format!("{drawings} fogli A3"),
            "".into(),
        ]);
    }
    b.push(Block::Table {
        headers: vec![
            "Parte".into(),
            "Norme".into(),
            "Verifiche".into(),
            "Esito".into(),
        ],
        widths: vec![3.0, 4.0, 1.4, 1.4],
        rows,
    });
    if fail > 0 {
        b.push(Block::Paragraph(format!(
            "Attenzione: {fail} verifiche non sono superate. Il progetto così com'è non è a \
             norma: le note di ogni verifica dicono come rimediare."
        )));
    }

    b.push(Block::Heading {
        text: "Riferimenti normativi".into(),
        new_page: true,
    });
    b.push(Block::Table {
        headers: vec!["Norma".into(), "Argomento".into()],
        widths: vec![1.4, 5.0],
        rows: NORMS
            .iter()
            .map(|(n, d)| vec![n.to_string(), d.to_string()])
            .collect(),
    });
    b.push(Block::Note(
        "Si applicano le edizioni in vigore delle norme, con le varianti. Le regolazioni delle \
         protezioni di interfaccia e generale sono quelle tipiche: i valori definitivi li fissa \
         il distributore nel regolamento di esercizio."
            .into(),
    ));

    for s in &sections {
        b.push(Block::Heading {
            text: s.title.clone(),
            new_page: true,
        });
        b.push(Block::Note(format!("Norme di riferimento: {}", s.norms)));
        b.push(Block::Facts(s.facts.clone()));
        b.push(Block::Subheading("Verifiche".into()));
        b.push(Block::Table {
            headers: vec![
                "Verifica".into(),
                "Valore".into(),
                "Limite".into(),
                "Norma".into(),
                "Esito".into(),
            ],
            widths: vec![3.2, 2.0, 2.2, 2.0, 1.2],
            rows: s
                .checks
                .iter()
                .map(|c| {
                    vec![
                        c.what.clone(),
                        c.value.clone(),
                        c.limit.clone(),
                        c.norm.to_string(),
                        status_text(c.status).to_string(),
                    ]
                })
                .collect(),
        });
        let notes: Vec<String> = s
            .checks
            .iter()
            .filter(|c| c.status != Status::Ok && !c.note.is_empty())
            .map(|c| format!("{}: {}", c.what, c.note))
            .collect();
        if !notes.is_empty() {
            b.push(Block::Subheading("Da valutare".into()));
            for n in notes {
                b.push(Block::Paragraph(n));
            }
        }
        for t in &s.tables {
            b.push(Block::Subheading(t.title.clone()));
            let n = t.headers.len().max(1);
            b.push(Block::Table {
                headers: t.headers.clone(),
                widths: (0..n).map(|i| if i == 0 { 2.4 } else { 1.6 }).collect(),
                rows: t.rows.clone(),
            });
        }
        b.push(Block::Subheading("Apparecchi e materiali".into()));
        b.push(Block::Table {
            headers: vec!["Voce".into(), "Specifica".into(), "Norma".into()],
            widths: vec![2.2, 5.0, 1.8],
            rows: s
                .requirements
                .iter()
                .map(|r| vec![r.item.clone(), r.spec.clone(), r.norm.to_string()])
                .collect(),
        });
        for f in figures.iter().filter(|f| f.section == s.title) {
            b.push(Block::Subheading(f.title.clone()));
            b.push(Block::Figure {
                drawing: f.drawing.clone(),
                caption: f.caption.clone(),
                max_height: 95.0,
            });
        }
    }

    b.push(Block::Heading {
        text: "Avvertenze".into(),
        new_page: true,
    });
    b.push(Block::Paragraph(
        "Questa relazione è generata da ElectrON a partire da un progetto tipo, con metodi di \
         calcolo semplificati e dati medi dei cataloghi. Serve per studiare e per il progetto \
         di massima: il progetto esecutivo va completato con i dati dei componenti scelti, le \
         tabelle di coordinamento dei costruttori, i valori comunicati dal distributore e le \
         misure in sito."
            .into(),
    ));
    b.push(Block::Paragraph(
        "Per gli impianti oltre i limiti dell'articolo 5 del DM 37/2008 (per esempio sopra 6 kW, \
         negli ambienti a maggior rischio o con cabina di trasformazione) il progetto deve \
         essere redatto e firmato da un professionista iscritto all'albo."
            .into(),
    ));
    b
}

/// La relazione completa in PDF: pagine A4 verticali con il cartiglio, poi gli schemi del
/// quadro su fogli A3.
pub fn pdf(p: &Project, tb: &TitleBlock, figures: &[Figure]) -> Vec<u8> {
    let (paper, orient) = (Paper::A4, Orientation::Portrait);
    let mut t = tb.clone();
    if t.title.trim().is_empty() {
        t.title = p.name.clone();
    }
    if t.subtitle.trim().is_empty() {
        t.subtitle = "Relazione tecnica".into();
    }
    let board = p.board();
    let mut board_tb = t.clone();
    board_tb.subtitle = String::new();
    let views = electron_install::pdf::drawings(&board);
    let area = doc::sheet::layout(paper, orient).drawing_area();
    let content = doc::report::flow(&blocks(p, &t, figures, views.len()), area);
    let total = content.len() + views.len();
    let mut pages: Vec<doc::Drawing> = content
        .into_iter()
        .enumerate()
        .map(|(i, c)| doc::sheet::page(c, &t, paper, orient, i + 1, total))
        .collect();
    // Gli schemi hanno già cornice e cartiglio: si rifanno con la numerazione della
    // relazione.
    let first = pages.len();
    let base = electron_install::pdf::title_block(&board, &board_tb);
    for (k, (view, d)) in views.iter().enumerate() {
        let mut bt = base.clone();
        bt.subtitle = format!("{} · {}", board.name, view.label());
        pages.push(doc::sheet::page(
            electron_install::pdf::items(d),
            &bt,
            bt.paper,
            bt.orientation,
            first + k + 1,
            total,
        ));
    }
    doc::pdf::document(
        &pages,
        doc::pdf::MM,
        &doc::pdf::Info {
            title: t.title.clone(),
            author: t.author.clone(),
            subject: t.subtitle.clone(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::templates;

    #[test]
    fn la_relazione_e_un_pdf_con_piu_pagine() {
        for p in templates() {
            let bytes = pdf(&p, &TitleBlock::default(), &[]);
            assert!(bytes.starts_with(b"%PDF"));
            assert!(bytes.len() > 20_000, "{}: {}", p.name, bytes.len());
        }
    }

    #[test]
    fn ogni_parte_ha_la_sua_pagina() {
        let p = &templates()[2];
        let b = blocks(p, &TitleBlock::default(), &[], 3);
        let headings = b
            .iter()
            .filter(|x| matches!(x, Block::Heading { .. }))
            .count();
        // Titolo, norme, FV, cabina, 4 motori, quadro, avvertenze.
        assert_eq!(headings, 10);
    }
}
