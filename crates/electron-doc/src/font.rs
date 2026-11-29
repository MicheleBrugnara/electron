//! I caratteri dell'applicazione, letti con `ttf-parser`, e l'impaginazione dei testi.
//!
//! L'impaginazione è semplice: i glifi uno dopo l'altro con il loro avanzamento, senza
//! crenatura. Basta per etichette e tabelle, ed è identica in SVG, PNG e PDF.

use std::sync::OnceLock;

use ttf_parser::{Face, GlyphId};

use crate::{AlignX, AlignY, Point, Text, Weight};

pub const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
pub const INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");
pub const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
pub const JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

pub const WEIGHTS: [Weight; 4] = [
    Weight::Regular,
    Weight::Medium,
    Weight::SemiBold,
    Weight::Mono,
];

/// I dati del file del carattere.
pub fn data(w: Weight) -> &'static [u8] {
    match w {
        Weight::Regular => INTER_REGULAR,
        Weight::Medium => INTER_MEDIUM,
        Weight::SemiBold => INTER_SEMIBOLD,
        Weight::Mono => JETBRAINS_MONO,
    }
}

/// Il carattere già letto.
pub fn face(w: Weight) -> &'static Face<'static> {
    static FACES: OnceLock<Vec<Face<'static>>> = OnceLock::new();
    let faces = FACES.get_or_init(|| {
        WEIGHTS
            .iter()
            .map(|&w| Face::parse(data(w), 0).expect("carattere incorporato valido"))
            .collect()
    });
    &faces[WEIGHTS.iter().position(|&x| x == w).unwrap_or(0)]
}

/// Nome del carattere, per l'SVG e il PDF.
pub fn family(w: Weight) -> &'static str {
    match w {
        Weight::Mono => "JetBrains Mono",
        _ => "Inter",
    }
}

/// Peso CSS.
pub fn css_weight(w: Weight) -> u16 {
    match w {
        Weight::Regular | Weight::Mono => 400,
        Weight::Medium => 500,
        Weight::SemiBold => 600,
    }
}

/// Un glifo posato: identificativo, carattere d'origine e ascissa (in unità del disegno).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub id: GlyphId,
    pub ch: char,
    pub x: f32,
}

/// Una riga impaginata, con l'origine sulla linea di base.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub origin: Point,
    pub glyphs: Vec<Glyph>,
    pub width: f32,
    pub text: String,
}

/// Larghezza di un testo su una riga.
pub fn width(w: Weight, size: f32, text: &str) -> f32 {
    let face = face(w);
    let k = size / face.units_per_em() as f32;
    text.chars()
        .map(|ch| {
            let id = face.glyph_index(ch).unwrap_or(GlyphId(0));
            face.glyph_hor_advance(id).unwrap_or(0) as f32 * k
        })
        .sum()
}

/// Ascendente e discendente (positivo verso il basso) in multipli del corpo.
pub fn metrics(w: Weight) -> (f32, f32) {
    let face = face(w);
    let upm = face.units_per_em() as f32;
    (
        face.ascender() as f32 / upm,
        -(face.descender() as f32) / upm,
    )
}

/// Impagina un testo secondo il suo allineamento.
///
/// La posizione verticale segue la stessa regola dell'interfaccia: ogni riga occupa
/// `line_height` volte il corpo e la linea di base sta in modo che ascendente e discendente
/// siano centrati nella riga.
pub fn layout(t: &Text) -> Vec<Line> {
    let face = face(t.weight);
    let k = t.size / face.units_per_em() as f32;
    let (asc, desc) = metrics(t.weight);
    let lh = t.line_height * t.size;
    let lines: Vec<&str> = t.content.split('\n').collect();
    let block = lh * lines.len() as f32;
    let top = match t.align_y {
        AlignY::Top => t.position.y,
        AlignY::Center => t.position.y - block / 2.0,
        AlignY::Bottom => t.position.y - block,
        AlignY::Baseline => t.position.y - (lh - (asc + desc) * t.size) / 2.0 - asc * t.size,
    };
    let baseline0 = top + (lh - (asc + desc) * t.size) / 2.0 + asc * t.size;
    lines
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut x = 0.0;
            let mut glyphs = Vec::new();
            for ch in s.chars() {
                let id = face.glyph_index(ch).unwrap_or(GlyphId(0));
                glyphs.push(Glyph { id, ch, x });
                x += face.glyph_hor_advance(id).unwrap_or(0) as f32 * k;
            }
            let x0 = match t.align_x {
                AlignX::Left => t.position.x,
                AlignX::Center => t.position.x - x / 2.0,
                AlignX::Right => t.position.x - x,
            };
            for g in &mut glyphs {
                g.x += x0;
            }
            Line {
                origin: Point::new(x0, baseline0 + i as f32 * lh),
                glyphs,
                width: x,
                text: s.to_string(),
            }
        })
        .collect()
}

/// Spezza un testo in righe non più larghe di `max` (a parole).
pub fn wrap(w: Weight, size: f32, text: &str, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if width(w, size, &candidate) > max && !line.is_empty() {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_caratteri_hanno_i_simboli_dell_elettronica() {
        for ch in ['Ω', 'µ', '°', '≥', 'Δ', '→', 'à', 'è', 'ù'] {
            assert!(face(Weight::Regular).glyph_index(ch).is_some(), "{ch}");
        }
    }

    #[test]
    fn testo_centrato() {
        let t =
            Text::new("10 kΩ", Point::new(100.0, 50.0), 12.0).align(AlignX::Center, AlignY::Center);
        let l = &layout(&t)[0];
        assert!((l.origin.x + l.width / 2.0 - 100.0).abs() < 1e-3);
        // La linea di base cade un po' sotto il centro.
        assert!(l.origin.y > 50.0 && l.origin.y < 56.0);
    }

    #[test]
    fn a_capo_sulle_parole() {
        let lines = wrap(
            Weight::Regular,
            10.0,
            "uno due tre quattro cinque sei",
            60.0,
        );
        assert!(lines.len() > 1);
        assert!(lines
            .iter()
            .all(|l| width(Weight::Regular, 10.0, l) <= 60.0));
    }
}
