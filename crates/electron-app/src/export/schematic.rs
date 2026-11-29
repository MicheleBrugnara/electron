//! Lo schema stampato su fogli con cornice e cartiglio.

use iced::widget::canvas::{Path, Stroke};
use iced::{Color, Point, Size};

use electron_core::titleblock::TitleBlock;
use electron_core::{ComponentKind, Schematic};
use electron_doc as doc;

use super::{Recorder, Surface};
use crate::editor::UNIT;
use crate::symbols::{self, Placement};

/// Inchiostro del disegno stampato.
const INK: Color = Color::from_rgb(0.08, 0.09, 0.11);
const VALUE: Color = Color::from_rgb(0.30, 0.33, 0.38);

/// Millimetri per pixel del disegno: al massimo una griglia di 6 mm (schemi piccoli), al
/// minimo una di 3 mm, sotto la quale le scritte diventerebbero illeggibili e lo schema
/// si divide su più fogli.
const K_MAX: f32 = 6.0 / UNIT;
const K_MIN: f32 = 3.0 / UNIT;

/// Lo schema in bianco e nero, in pixel (una griglia = [`UNIT`] pixel), ritagliato attorno
/// al contenuto con un piccolo margine. `None` se lo schema è vuoto.
pub fn drawing(s: &Schematic) -> Option<doc::Drawing> {
    let mut r = Recorder::new(Size::new(1.0, 1.0));
    let width = 1.8;
    let wire = Stroke::default()
        .with_color(INK)
        .with_width(width)
        .with_line_cap(iced::widget::canvas::LineCap::Round);
    let at = |p: electron_core::Point| Point::new(p.x as f32 * UNIT, p.y as f32 * UNIT);
    for w in &s.wires {
        r.stroke(&Path::line(at(w.a), at(w.b)), wire);
    }
    let counts = s.connection_counts();
    for (p, n) in &counts {
        if *n >= 3 {
            r.fill(&Path::circle(at(*p), 3.4), INK);
        }
    }
    for c in &s.components {
        let place = Placement {
            center: at(c.position),
            unit: UNIT,
            rotation: c.rotation,
        };
        symbols::draw(&mut r, c, &place, INK, width);
        let value = match c.kind {
            ComponentKind::Ammeter | ComponentKind::Voltmeter => String::new(),
            _ => crate::parts::short_value(&c.kind),
        };
        let lines: Vec<String> = [c.name.clone(), value]
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect();
        symbols::label(&mut r, c, &place, &lines, INK, VALUE);
    }
    let b = r.drawing.bounds()?;
    let pad = UNIT;
    let mut d = doc::Drawing::new(b.width + 2.0 * pad, b.height + 2.0 * pad);
    d.items.push(doc::Item::Group {
        transform: doc::Transform::translate(pad - b.x, pad - b.y),
        clip: None,
        items: r.drawing.items,
    });
    Some(d)
}

/// Il numero di fogli e la scala (mm per pixel) con cui lo schema `w`×`h` sta nell'area.
fn tiling(w: f32, h: f32, area: doc::Rect) -> (usize, usize, f32) {
    let fit = (area.width / w).min(area.height / h);
    if fit >= K_MIN {
        return (1, 1, fit.min(K_MAX));
    }
    let nx = (w * K_MIN / area.width).ceil().max(1.0) as usize;
    let ny = (h * K_MIN / area.height).ceil().max(1.0) as usize;
    // Con più fogli la scala si allarga finché i pezzi riempiono l'area.
    let k = (area.width * nx as f32 / w)
        .min(area.height * ny as f32 / h)
        .min(K_MAX);
    (nx, ny, k)
}

/// I fogli dello schema, numerati da `first` su un totale di `total` (se `None`, solo i
/// fogli dello schema). Uno schema grande si divide in più fogli, letti per righe.
pub fn sheets(
    s: &Schematic,
    tb: &TitleBlock,
    first: usize,
    total: Option<usize>,
) -> Vec<doc::Drawing> {
    let Some(d) = drawing(s) else {
        return Vec::new();
    };
    let probe = doc::sheet::blank(tb.paper, tb.orientation);
    let mut tmp = probe.clone();
    let area = doc::sheet::frame(&mut tmp, tb, tb.paper, tb.orientation, 1, 1).drawing_area();
    let (nx, ny, k) = tiling(d.width, d.height, area);
    let count = nx * ny;
    let total = total.unwrap_or(first + count - 1);
    let (tw, th) = (d.width / nx as f32, d.height / ny as f32);
    let mut pages = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let mut page = probe.clone();
            let n = first + pages.len();
            let mut tb_page = tb.clone();
            if count > 1 {
                let part = format!("parte {} di {}", pages.len() + 1, count);
                tb_page.subtitle = if tb.subtitle.is_empty() {
                    part
                } else {
                    format!("{} · {part}", tb.subtitle)
                };
            }
            let layout = doc::sheet::frame(&mut page, &tb_page, tb.paper, tb.orientation, n, total);
            let area = layout.drawing_area();
            let (tx, ty) = (i as f32 * tw, j as f32 * th);
            // Il pezzo centrato nell'area libera.
            let dx = area.x + (area.width - tw * k) / 2.0;
            let dy = area.y + (area.height - th * k) / 2.0;
            page.items.push(doc::Item::Group {
                transform: doc::Transform([k, 0.0, 0.0, k, dx - tx * k, dy - ty * k]),
                clip: Some(doc::Rect::new(tx, ty, tw, th)),
                items: d.items.clone(),
            });
            pages.push(page);
        }
    }
    pages
}

/// Quanti fogli servono allo schema con il formato del suo cartiglio.
pub fn sheet_count(s: &Schematic) -> usize {
    let Some(d) = drawing(s) else { return 0 };
    let tb = &s.title_block;
    let mut page = doc::sheet::blank(tb.paper, tb.orientation);
    let area = doc::sheet::frame(&mut page, tb, tb.paper, tb.orientation, 1, 1).drawing_area();
    let (nx, ny, _) = tiling(d.width, d.height, area);
    nx * ny
}

/// Il PDF dello schema.
pub fn pdf(s: &Schematic) -> Result<Vec<u8>, String> {
    let tb = &s.title_block;
    let pages = sheets(s, tb, 1, None);
    if pages.is_empty() {
        return Err("Lo schema è vuoto: non c'è niente da esportare.".into());
    }
    Ok(doc::pdf::document(
        &pages,
        doc::pdf::MM,
        &doc::pdf::Info {
            title: tb.title.clone(),
            author: tb.author.clone(),
            subject: tb.subtitle.clone(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use electron_core::{Point as GP, Rotation};

    fn divider(n: i32) -> Schematic {
        let mut s = Schematic::new();
        for i in 0..n {
            s.add(
                ComponentKind::Resistor { resistance: 1e3 },
                GP::new(i * 6, 0),
                Rotation::R0,
            );
        }
        s
    }

    #[test]
    fn uno_schema_piccolo_sta_in_un_foglio() {
        let s = divider(3);
        let pages = sheets(&s, &TitleBlock::default(), 1, None);
        assert_eq!(pages.len(), 1);
        assert_eq!((pages[0].width, pages[0].height), (297.0, 210.0));
    }

    #[test]
    fn uno_schema_lungo_si_divide_su_piu_fogli() {
        let s = divider(60);
        let pages = sheets(&s, &TitleBlock::default(), 1, None);
        assert!(pages.len() >= 2, "{}", pages.len());
        let bytes = pdf(&s).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
    }

    #[test]
    fn schema_vuoto() {
        assert!(pdf(&Schematic::new()).is_err());
    }

    #[test]
    fn tutti_gli_esempi_si_esportano() {
        // Con ELECTRON_PROVA_PDF=cartella salva i PDF per guardarli.
        let dir = std::env::var("ELECTRON_PROVA_PDF").ok();
        for (i, ex) in crate::examples::EXAMPLES.iter().enumerate() {
            let mut s = (ex.build)();
            s.title_block.title = ex.title.into();
            s.title_block.author = "Michele".into();
            s.title_block.date = "29/11/2026".into();
            s.title_block.revision = "A".into();
            s.title_block.drawing_number = format!("EL-{:03}", i + 1);
            let bytes = pdf(&s).unwrap();
            assert!(bytes.starts_with(b"%PDF"));
            if let Some(d) = &dir {
                std::fs::write(format!("{d}/esempio-{i}.pdf"), bytes).unwrap();
            }
        }
    }
}
