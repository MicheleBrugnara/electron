//! Il foglio da disegno: cornice con le zone di riferimento (ISO 5457) e cartiglio
//! (ISO 7200) in basso a destra. Le misure sono in millimetri.

use electron_core::titleblock::{Orientation, Paper, TitleBlock};

use crate::{AlignX, AlignY, Color, Drawing, Point, Rect, Stroke, Text, Weight};

/// Larghezza e altezza del cartiglio.
pub const TITLE_W: f32 = 180.0;
pub const TITLE_H: f32 = 40.0;

/// Margine di rilegatura a sinistra e margine degli altri lati.
const MARGIN_LEFT: f32 = 20.0;
const MARGIN: f32 = 10.0;
/// Fascia delle zone di riferimento, dentro i margini.
const ZONE_BAND: f32 = 5.0;

const INK: Color = Color::rgb(0.08, 0.09, 0.11);
const LABEL: Color = Color::rgb(0.42, 0.45, 0.50);

/// Le parti di un foglio impaginato.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// L'area dentro la cornice.
    pub inner: Rect,
    /// Il cartiglio.
    pub title: Rect,
}

impl Layout {
    /// L'area libera per il disegno: dentro la cornice e sopra il cartiglio.
    pub fn drawing_area(&self) -> Rect {
        let pad = 4.0;
        Rect::new(
            self.inner.x + pad,
            self.inner.y + pad,
            self.inner.width - 2.0 * pad,
            self.title.y - self.inner.y - 2.0 * pad,
        )
    }
}

/// Larghezza e altezza del foglio in millimetri.
pub fn size(paper: Paper, orientation: Orientation) -> (f32, f32) {
    let (short, long) = paper.size_mm();
    match orientation {
        Orientation::Landscape => (long, short),
        Orientation::Portrait => (short, long),
    }
}

/// Un foglio vuoto, bianco, delle dimensioni giuste.
pub fn blank(paper: Paper, orientation: Orientation) -> Drawing {
    let (w, h) = size(paper, orientation);
    let mut d = Drawing::new(w, h);
    d.fill_rect(Rect::new(0.0, 0.0, w, h), Color::WHITE);
    d
}

#[allow(clippy::too_many_arguments)]
fn text(
    d: &mut Drawing,
    s: &str,
    p: Point,
    size: f32,
    w: Weight,
    c: Color,
    ax: AlignX,
    ay: AlignY,
) {
    d.text(Text::new(s, p, size).weight(w).color(c).align(ax, ay));
}

/// Riduce un testo con "…" finché non sta nella larghezza.
fn fit(s: &str, w: Weight, size: f32, max: f32) -> String {
    if crate::font::width(w, size, s) <= max {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if crate::font::width(w, size, &t) <= max {
            return t;
        }
    }
    String::new()
}

/// Una casella del cartiglio: etichetta piccola in alto a sinistra e valore sotto.
fn cell(d: &mut Drawing, r: Rect, label: &str, value: &str, size: f32, weight: Weight) {
    text(
        d,
        label,
        Point::new(r.x + 1.5, r.y + 1.2),
        2.0,
        Weight::Regular,
        LABEL,
        AlignX::Left,
        AlignY::Top,
    );
    let v = fit(value, weight, size, r.width - 3.0);
    text(
        d,
        &v,
        Point::new(r.x + 1.5, r.bottom() - 1.6),
        size,
        weight,
        INK,
        AlignX::Left,
        AlignY::Baseline,
    );
}

/// Un foglio completo: cornice, cartiglio e contenuto già impaginato (in mm).
pub fn page(
    content: Vec<crate::Item>,
    tb: &TitleBlock,
    paper: Paper,
    orientation: Orientation,
    sheet: usize,
    sheets: usize,
) -> Drawing {
    let mut d = blank(paper, orientation);
    frame(&mut d, tb, paper, orientation, sheet, sheets);
    d.items.extend(content);
    d
}

/// Cornice interna e cartiglio di un foglio, senza disegnarli.
pub fn layout(paper: Paper, orientation: Orientation) -> Layout {
    let (w, h) = size(paper, orientation);
    let inner = Rect::new(
        MARGIN_LEFT + ZONE_BAND,
        MARGIN + ZONE_BAND,
        w - MARGIN_LEFT - MARGIN - 2.0 * ZONE_BAND,
        h - 2.0 * MARGIN - 2.0 * ZONE_BAND,
    );
    let tw = TITLE_W.min(inner.width);
    Layout {
        inner,
        title: Rect::new(inner.right() - tw, inner.bottom() - TITLE_H, tw, TITLE_H),
    }
}

/// Disegna cornice, zone di riferimento, segni di centraggio e cartiglio. `sheet` parte da 1.
pub fn frame(
    d: &mut Drawing,
    tb: &TitleBlock,
    paper: Paper,
    orientation: Orientation,
    sheet: usize,
    sheets: usize,
) -> Layout {
    let (w, h) = size(paper, orientation);
    let outer = Rect::new(
        MARGIN_LEFT,
        MARGIN,
        w - MARGIN_LEFT - MARGIN,
        h - 2.0 * MARGIN,
    );
    let inner = Rect::new(
        outer.x + ZONE_BAND,
        outer.y + ZONE_BAND,
        outer.width - 2.0 * ZONE_BAND,
        outer.height - 2.0 * ZONE_BAND,
    );
    let thick = Stroke::new(INK, 0.7);
    let thin = Stroke::new(INK, 0.25);
    d.stroke_rect(outer, thin.clone());
    d.stroke_rect(inner, thick.clone());

    // Zone: numeri in orizzontale, lettere in verticale, circa 50 mm l'una.
    let nx = ((inner.width / 50.0).round() as usize).max(2);
    let ny = ((inner.height / 50.0).round() as usize).max(2);
    for i in 0..nx {
        let x0 = inner.x + inner.width * i as f32 / nx as f32;
        let x1 = inner.x + inner.width * (i + 1) as f32 / nx as f32;
        if i > 0 {
            d.line(
                Point::new(x0, outer.y),
                Point::new(x0, inner.y),
                thin.clone(),
            );
            d.line(
                Point::new(x0, inner.bottom()),
                Point::new(x0, outer.bottom()),
                thin.clone(),
            );
        }
        let label = (i + 1).to_string();
        for y in [outer.y + ZONE_BAND / 2.0, inner.bottom() + ZONE_BAND / 2.0] {
            text(
                d,
                &label,
                Point::new((x0 + x1) / 2.0, y),
                2.6,
                Weight::Regular,
                INK,
                AlignX::Center,
                AlignY::Center,
            );
        }
    }
    for j in 0..ny {
        let y0 = inner.y + inner.height * j as f32 / ny as f32;
        let y1 = inner.y + inner.height * (j + 1) as f32 / ny as f32;
        if j > 0 {
            d.line(
                Point::new(outer.x, y0),
                Point::new(inner.x, y0),
                thin.clone(),
            );
            d.line(
                Point::new(inner.right(), y0),
                Point::new(outer.right(), y0),
                thin.clone(),
            );
        }
        let label = ((b'A' + (j as u8 % 26)) as char).to_string();
        for x in [outer.x + ZONE_BAND / 2.0, inner.right() + ZONE_BAND / 2.0] {
            text(
                d,
                &label,
                Point::new(x, (y0 + y1) / 2.0),
                2.6,
                Weight::Regular,
                INK,
                AlignX::Center,
                AlignY::Center,
            );
        }
    }
    // Segni di centraggio sui quattro lati.
    let center = Stroke::new(INK, 0.7);
    let (cx, cy) = (outer.x + outer.width / 2.0, outer.y + outer.height / 2.0);
    d.line(
        Point::new(cx, outer.y - 5.0),
        Point::new(cx, inner.y),
        center.clone(),
    );
    d.line(
        Point::new(cx, inner.bottom()),
        Point::new(cx, outer.bottom() + 5.0),
        center.clone(),
    );
    d.line(
        Point::new(outer.x - 5.0, cy),
        Point::new(inner.x, cy),
        center.clone(),
    );
    d.line(
        Point::new(inner.right(), cy),
        Point::new(outer.right() + 5.0, cy),
        center,
    );

    // Cartiglio.
    let title = layout(paper, orientation).title;
    // Su un A4 verticale il cartiglio occupa tutta la larghezza: le colonne si stringono.
    let u = title.width / TITLE_W;
    d.fill_rect(title, Color::WHITE);
    let (x, y) = (title.x, title.y);
    let row = 10.0;
    let left = 60.0 * u;
    // Colonna di sinistra: ente, disegnato, controllato, data.
    let fields = [
        ("Ente / azienda", tb.company.as_str()),
        ("Disegnato", tb.author.as_str()),
        ("Controllato", tb.checked_by.as_str()),
        ("Data", tb.date.as_str()),
    ];
    for (i, (label, value)) in fields.iter().enumerate() {
        cell(
            d,
            Rect::new(x, y + i as f32 * row, left, row),
            label,
            value,
            3.2,
            Weight::Regular,
        );
    }
    // Titolo e sottotitolo.
    let rx = x + left;
    let rw = title.width - left;
    text(
        d,
        "Titolo",
        Point::new(rx + 1.5, y + 1.2),
        2.0,
        Weight::Regular,
        LABEL,
        AlignX::Left,
        AlignY::Top,
    );
    let t = if tb.title.is_empty() {
        "Schema senza titolo"
    } else {
        tb.title.as_str()
    };
    let t = fit(t, Weight::SemiBold, 5.6, rw - 3.0);
    text(
        d,
        &t,
        Point::new(rx + 1.5, y + 10.8),
        5.6,
        Weight::SemiBold,
        INK,
        AlignX::Left,
        AlignY::Baseline,
    );
    let sub = fit(&tb.subtitle, Weight::Regular, 3.0, rw - 3.0);
    text(
        d,
        &sub,
        Point::new(rx + 1.5, y + 16.6),
        3.0,
        Weight::Regular,
        LABEL,
        AlignX::Left,
        AlignY::Baseline,
    );
    // Riga del numero di disegno.
    let y2 = y + 2.0 * row;
    let fmt = format!(
        "{} {}",
        paper,
        match orientation {
            Orientation::Landscape => "orizz.",
            Orientation::Portrait => "vert.",
        }
    );
    cell(
        d,
        Rect::new(rx, y2, 70.0 * u, row),
        "N. disegno",
        &tb.drawing_number,
        3.6,
        Weight::Medium,
    );
    cell(
        d,
        Rect::new(rx + 70.0 * u, y2, 18.0 * u, row),
        "Rev.",
        &tb.revision,
        3.6,
        Weight::Medium,
    );
    cell(
        d,
        Rect::new(rx + 88.0 * u, y2, rw - 88.0 * u, row),
        "Formato",
        &fmt,
        3.2,
        Weight::Regular,
    );
    let y3 = y + 3.0 * row;
    cell(
        d,
        Rect::new(rx, y3, 70.0 * u, row),
        "Programma",
        "ElectrON",
        3.2,
        Weight::Regular,
    );
    cell(
        d,
        Rect::new(rx + 70.0 * u, y3, rw - 70.0 * u, row),
        "Foglio",
        &format!("{sheet} di {}", sheets.max(sheet)),
        3.6,
        Weight::Medium,
    );

    // Righe del cartiglio.
    d.stroke_rect(title, thick.clone());
    let mid = Stroke::new(INK, 0.35);
    d.line(
        Point::new(rx, y),
        Point::new(rx, title.bottom()),
        mid.clone(),
    );
    for i in 1..4 {
        let yy = y + i as f32 * row;
        d.line(Point::new(x, yy), Point::new(rx, yy), thin.clone());
    }
    d.line(
        Point::new(rx, y2),
        Point::new(title.right(), y2),
        mid.clone(),
    );
    d.line(
        Point::new(rx, y3),
        Point::new(title.right(), y3),
        thin.clone(),
    );
    for (cx, y0, y1) in [(rx + 70.0 * u, y2, title.bottom()), (rx + 88.0 * u, y2, y3)] {
        d.line(Point::new(cx, y0), Point::new(cx, y1), thin.clone());
    }

    Layout { inner, title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a3_orizzontale() {
        assert_eq!(size(Paper::A3, Orientation::Landscape), (420.0, 297.0));
        let mut d = blank(Paper::A3, Orientation::Landscape);
        let tb = TitleBlock {
            title: "Alimentatore 5 V".into(),
            ..TitleBlock::default()
        };
        let l = frame(&mut d, &tb, Paper::A3, Orientation::Landscape, 1, 2);
        // Il cartiglio sta nell'angolo in basso a destra della cornice.
        assert_eq!(l.title.right(), l.inner.right());
        assert_eq!(l.title.bottom(), l.inner.bottom());
        let area = l.drawing_area();
        assert!(area.bottom() < l.title.y);
        assert!(area.width > 350.0);
        assert_eq!(layout(Paper::A3, Orientation::Landscape), l);
    }

    #[test]
    fn a4_verticale_cartiglio_largo_quanto_la_cornice() {
        let l = layout(Paper::A4, Orientation::Portrait);
        assert_eq!(l.title.width, l.inner.width);
        assert!(l.title.width < TITLE_W);
    }

    #[test]
    fn testo_troppo_lungo_accorciato() {
        let s = fit(&"x".repeat(200), Weight::Regular, 3.0, 20.0);
        assert!(s.ends_with('…'));
        assert!(crate::font::width(Weight::Regular, 3.0, &s) <= 20.0);
    }
}
