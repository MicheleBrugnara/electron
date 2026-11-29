//! La documentazione di progetto in PDF: copertina con i dati e le note, schema su fogli
//! con cartiglio, distinta materiali e grafici delle analisi.

use electron_core::titleblock::{Orientation, Paper};
use electron_core::Schematic;
use electron_doc as doc;
use electron_doc::report::Block;

use super::schematic;

/// Dimensioni con cui si registrano i grafici per la documentazione: le scritte restano
/// leggibili una volta ridotte alla larghezza di un A4.
pub const FIGURE_SIZE: iced::Size = iced::Size::new(900.0, 470.0);

/// Un grafico da mettere nella documentazione.
pub struct Figure {
    pub title: String,
    pub drawing: doc::Drawing,
    pub caption: String,
}

fn cover(s: &Schematic, file: Option<&str>, sheets: usize, contents: &[String]) -> Vec<Block> {
    let tb = &s.title_block;
    let title = if tb.title.is_empty() {
        "Progetto senza titolo".to_string()
    } else {
        tb.title.clone()
    };
    let mut blocks = vec![Block::Heading {
        text: title,
        new_page: false,
    }];
    if !tb.subtitle.is_empty() {
        blocks.push(Block::Paragraph(tb.subtitle.clone()));
    }
    let mut facts = Vec::new();
    let mut fact = |k: &str, v: &str| {
        if !v.is_empty() {
            facts.push((k.to_string(), v.to_string()));
        }
    };
    fact("N. disegno", &tb.drawing_number);
    fact("Revisione", &tb.revision);
    fact("Data", &tb.date);
    fact("Disegnato da", &tb.author);
    fact("Controllato da", &tb.checked_by);
    fact("Ente / azienda", &tb.company);
    fact("File", file.unwrap_or(""));
    let parts = s
        .components
        .iter()
        .filter(|c| !matches!(c.kind, electron_core::ComponentKind::Ground))
        .count();
    fact("Componenti", &parts.to_string());
    fact(
        "Schema",
        &format!(
            "{sheets} {} {} {}",
            if sheets == 1 { "foglio" } else { "fogli" },
            tb.paper,
            match tb.orientation {
                Orientation::Landscape => "orizzontale",
                Orientation::Portrait => "verticale",
            }
        ),
    );
    blocks.push(Block::Facts(facts));
    if !tb.notes.trim().is_empty() {
        blocks.push(Block::Subheading("Note".into()));
        blocks.push(Block::Paragraph(tb.notes.clone()));
    }
    blocks.push(Block::Subheading("Contenuto".into()));
    blocks.push(Block::Paragraph(contents.join("\n\n")));
    blocks.push(Block::Note(
        "Documento generato con ElectrON. I risultati delle analisi vengono dal simulatore \
         e vanno verificati sul circuito reale."
            .into(),
    ));
    blocks
}

fn bom(s: &Schematic) -> Vec<Block> {
    let lines = electron_core::export::bom(s);
    let mut blocks = vec![Block::Heading {
        text: "Distinta materiali".into(),
        new_page: true,
    }];
    if lines.is_empty() {
        blocks.push(Block::Paragraph(
            "Lo schema non contiene componenti da acquistare.".into(),
        ));
        return blocks;
    }
    let pieces: usize = lines.iter().map(|l| l.references.len()).sum();
    blocks.push(Block::Note(format!(
        "{} righe, {pieces} pezzi. I footprint sono quelli usati nella netlist per KiCad.",
        lines.len()
    )));
    blocks.push(Block::Table {
        headers: vec![
            "Q.tà".into(),
            "Riferimenti".into(),
            "Valore".into(),
            "Descrizione".into(),
            "Footprint".into(),
        ],
        widths: vec![0.6, 1.6, 1.4, 2.6, 2.4],
        rows: lines
            .iter()
            .map(|l| {
                let mut desc = l.description.clone();
                if !l.note.is_empty() {
                    desc = format!("{desc} ({})", l.note);
                }
                vec![
                    l.references.len().to_string(),
                    l.references.join(", "),
                    l.value.clone(),
                    desc,
                    l.footprint.rsplit(':').next().unwrap_or("").to_string(),
                ]
            })
            .collect(),
    });
    blocks
}

fn analyses(figures: Vec<Figure>) -> Vec<Block> {
    let mut blocks = vec![Block::Heading {
        text: "Analisi".into(),
        new_page: true,
    }];
    if figures.is_empty() {
        blocks.push(Block::Paragraph(
            "Nessuna analisi eseguita. Avvia l'oscilloscopio, l'FFT, il diagramma di Bode o lo \
             sweep DC prima di esportare per includere qui i grafici."
                .into(),
        ));
    }
    for f in figures {
        blocks.push(Block::Subheading(f.title));
        blocks.push(Block::Figure {
            drawing: f.drawing,
            caption: f.caption,
            max_height: 100.0,
        });
    }
    blocks
}

/// Il PDF della documentazione.
pub fn pdf(s: &Schematic, figures: Vec<Figure>, file: Option<&str>) -> Result<Vec<u8>, String> {
    let tb = &s.title_block;
    let (paper, orient) = (Paper::A4, Orientation::Portrait);
    let area = doc::sheet::layout(paper, orient).drawing_area();
    let sheets = schematic::sheet_count(s);
    let has_figures = !figures.is_empty();
    let rest = doc::report::flow(&[bom(s), analyses(figures)].concat(), area);
    // L'indice dipende dal numero di pagine della copertina: due passate bastano.
    let contents = |first: usize| {
        let mut n = first;
        let mut v = Vec::new();
        if sheets > 0 {
            v.push(if sheets == 1 {
                format!("Schema elettrico: foglio {n}")
            } else {
                format!("Schema elettrico: fogli {n}–{}", n + sheets - 1)
            });
            n += sheets;
        }
        v.push(format!("Distinta materiali: foglio {n}"));
        v.push(if has_figures {
            "Analisi: grafici del simulatore, dopo la distinta".to_string()
        } else {
            "Analisi: nessuna eseguita".to_string()
        });
        v
    };
    let mut cover_pages = doc::report::flow(&cover(s, file, sheets, &contents(2)), area);
    if cover_pages.len() != 1 {
        cover_pages = doc::report::flow(
            &cover(s, file, sheets, &contents(cover_pages.len() + 1)),
            area,
        );
    }
    let total = cover_pages.len() + sheets + rest.len();
    let mut pages = Vec::with_capacity(total);
    for content in cover_pages {
        let n = pages.len() + 1;
        pages.push(doc::sheet::page(content, tb, paper, orient, n, total));
    }
    pages.extend(schematic::sheets(s, tb, pages.len() + 1, Some(total)));
    for content in rest {
        let n = pages.len() + 1;
        pages.push(doc::sheet::page(content, tb, paper, orient, n, total));
    }
    Ok(doc::pdf::document(
        &pages,
        doc::pdf::MM,
        &doc::pdf::Info {
            title: if tb.title.is_empty() {
                "Documentazione di progetto".into()
            } else {
                format!("{} — documentazione", tb.title)
            },
            author: tb.author.clone(),
            subject: tb.subtitle.clone(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documentazione_di_un_esempio() {
        let ex = &crate::examples::EXAMPLES[5];
        let mut s = (ex.build)();
        s.title_block.title = ex.title.into();
        s.title_block.notes = "Prova della documentazione.".into();
        let chart = crate::plot::Chart {
            x: vec![1.0, 10.0, 100.0],
            x_log: true,
            x_unit: "Hz",
            y_unit: "dB",
            y2_unit: "",
            series: vec![crate::plot::Series {
                label: "CH1".into(),
                values: vec![0.0, -3.0, -20.0],
                color: iced::Color::WHITE,
                right_axis: false,
                dashed: false,
            }],
            header: String::new(),
            hint: String::new(),
        };
        let fig = Figure {
            title: "Bode".into(),
            drawing: super::super::record(FIGURE_SIZE, |r, b| {
                super::super::Paint::paint_to(&chart, r, b, &crate::theme::theme(false))
            }),
            caption: "Risposta in frequenza".into(),
        };
        let bytes = pdf(&s, vec![fig], Some("prova.electron")).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        if let Ok(dir) = std::env::var("ELECTRON_PROVA_PDF") {
            std::fs::write(format!("{dir}/documentazione.pdf"), bytes).unwrap();
        }
    }
}
