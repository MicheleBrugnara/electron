//! Esportazione in PDF con `pdf-writer`.
//!
//! Ogni pagina è un [`Drawing`]; i caratteri sono incorporati come sottoinsiemi (solo i glifi
//! usati), con la tabella ToUnicode, così il testo del PDF si può cercare e copiare.

use std::collections::BTreeMap;

use pdf_writer::types::{
    CidFontType, FontFlags, LineCapStyle, LineJoinStyle, SystemInfo, UnicodeCmap,
};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect as PdfRect, Ref, Str, TextStr};
use subsetter::GlyphRemapper;

use crate::{font, Color, Drawing, Item, LineCap, LineJoin, Path, Point, Segment, Weight};

/// Dati del documento mostrati dal lettore PDF.
#[derive(Debug, Clone, Default)]
pub struct Info {
    pub title: String,
    pub author: String,
    pub subject: String,
}

/// Millimetri in punti tipografici.
pub const MM: f32 = 72.0 / 25.4;

#[derive(Default)]
struct FontUse {
    remapper: GlyphRemapper,
    /// Nuovo identificativo → carattere, per la ToUnicode.
    chars: BTreeMap<u16, char>,
}

struct Writer {
    fonts: BTreeMap<Weight, FontUse>,
    /// Trasparenze usate, in centesimi: (riempimento, contorno).
    alphas: BTreeMap<(u8, u8), ()>,
}

fn font_name(w: Weight) -> &'static [u8] {
    match w {
        Weight::Regular => b"F0",
        Weight::Medium => b"F1",
        Weight::SemiBold => b"F2",
        Weight::Mono => b"F3",
    }
}

fn alpha_name(fill: u8, stroke: u8) -> String {
    format!("A{fill}_{stroke}")
}

fn pct(a: f32) -> u8 {
    (a.clamp(0.0, 1.0) * 100.0).round() as u8
}

impl Writer {
    fn alpha(&mut self, c: &mut Content, fill: Color, stroke: Color) {
        let key = (pct(fill.a), pct(stroke.a));
        if key != (100, 100) {
            self.alphas.insert(key, ());
            c.set_parameters(Name(alpha_name(key.0, key.1).as_bytes()));
        }
    }

    fn path(c: &mut Content, p: &Path) {
        let mut cur = Point::default();
        let mut start = Point::default();
        for s in &p.segments {
            match *s {
                Segment::MoveTo(a) => {
                    c.move_to(a.x, a.y);
                    cur = a;
                    start = a;
                }
                Segment::LineTo(a) => {
                    c.line_to(a.x, a.y);
                    cur = a;
                }
                Segment::QuadTo(q, a) => {
                    let c1 = Point::new(
                        cur.x + 2.0 / 3.0 * (q.x - cur.x),
                        cur.y + 2.0 / 3.0 * (q.y - cur.y),
                    );
                    let c2 =
                        Point::new(a.x + 2.0 / 3.0 * (q.x - a.x), a.y + 2.0 / 3.0 * (q.y - a.y));
                    c.cubic_to(c1.x, c1.y, c2.x, c2.y, a.x, a.y);
                    cur = a;
                }
                Segment::CubicTo(c1, c2, a) => {
                    c.cubic_to(c1.x, c1.y, c2.x, c2.y, a.x, a.y);
                    cur = a;
                }
                Segment::Close => {
                    c.close_path();
                    cur = start;
                }
            }
        }
    }

    fn items(&mut self, c: &mut Content, items: &[Item]) {
        for item in items {
            match item {
                Item::Fill {
                    path,
                    color,
                    even_odd,
                } => {
                    c.save_state();
                    self.alpha(c, *color, Color::BLACK);
                    c.set_fill_rgb(color.r, color.g, color.b);
                    Self::path(c, path);
                    if *even_odd {
                        c.fill_even_odd();
                    } else {
                        c.fill_nonzero();
                    }
                    c.restore_state();
                }
                Item::Stroke { path, stroke } => {
                    c.save_state();
                    self.alpha(c, Color::BLACK, stroke.color);
                    c.set_stroke_rgb(stroke.color.r, stroke.color.g, stroke.color.b);
                    c.set_line_width(stroke.width);
                    c.set_line_cap(match stroke.cap {
                        LineCap::Butt => LineCapStyle::ButtCap,
                        LineCap::Round => LineCapStyle::RoundCap,
                        LineCap::Square => LineCapStyle::ProjectingSquareCap,
                    });
                    c.set_line_join(match stroke.join {
                        LineJoin::Miter => LineJoinStyle::MiterJoin,
                        LineJoin::Round => LineJoinStyle::RoundJoin,
                        LineJoin::Bevel => LineJoinStyle::BevelJoin,
                    });
                    if !stroke.dash.is_empty() {
                        c.set_dash_pattern(stroke.dash.iter().copied(), 0.0);
                    }
                    Self::path(c, path);
                    c.stroke();
                    c.restore_state();
                }
                Item::Text(t) => {
                    self.fonts.entry(t.weight).or_default();
                    c.save_state();
                    self.alpha(c, t.color, Color::BLACK);
                    c.set_fill_rgb(t.color.r, t.color.g, t.color.b);
                    for line in font::layout(t) {
                        if line.glyphs.is_empty() {
                            continue;
                        }
                        let fu = self.fonts.get_mut(&t.weight).expect("font registrato");
                        let mut bytes = Vec::with_capacity(line.glyphs.len() * 2);
                        for g in &line.glyphs {
                            let id = fu.remapper.remap(g.id.0);
                            fu.chars.entry(id).or_insert(g.ch);
                            bytes.extend_from_slice(&id.to_be_bytes());
                        }
                        c.begin_text();
                        c.set_font(Name(font_name(t.weight)), t.size);
                        // L'asse y della pagina è rovesciato: il testo va raddrizzato.
                        c.set_text_matrix([1.0, 0.0, 0.0, -1.0, line.origin.x, line.origin.y]);
                        c.show(Str(&bytes));
                        c.end_text();
                    }
                    c.restore_state();
                }
                Item::Group {
                    transform,
                    clip,
                    items,
                } => {
                    c.save_state();
                    c.transform(transform.0);
                    if let Some(r) = clip {
                        c.rect(r.x, r.y, r.width, r.height);
                        c.clip_nonzero();
                        c.end_path();
                    }
                    self.items(c, items);
                    c.restore_state();
                }
            }
        }
    }
}

/// Un documento PDF con una pagina per disegno. `unit` è quanti punti tipografici vale
/// un'unità dei disegni ([`MM`] per disegni in millimetri).
pub fn document(pages: &[Drawing], unit: f32, info: &Info) -> Vec<u8> {
    let mut w = Writer {
        fonts: BTreeMap::new(),
        alphas: BTreeMap::new(),
    };
    // Prima i contenuti, per sapere quali glifi e trasparenze servono.
    let contents: Vec<(f32, f32, Vec<u8>)> = pages
        .iter()
        .map(|d| {
            let (pw, ph) = (d.width * unit, d.height * unit);
            let mut c = Content::new();
            c.transform([unit, 0.0, 0.0, -unit, 0.0, ph]);
            w.items(&mut c, &d.items);
            (pw, ph, c.finish().to_vec())
        })
        .collect();

    let mut next = 1;
    let mut alloc = || {
        let r = Ref::new(next);
        next += 1;
        r
    };
    let catalog_id = alloc();
    let pages_id = alloc();
    let info_id = alloc();
    let mut pdf = Pdf::new();

    // Caratteri.
    let mut font_refs: Vec<(Weight, Ref)> = Vec::new();
    for (weight, fu) in &w.fonts {
        let face = font::face(*weight);
        let data = font::data(*weight);
        let Ok(subset) = subsetter::subset(data, 0, &fu.remapper) else {
            continue;
        };
        let type0 = alloc();
        let cid = alloc();
        let descriptor = alloc();
        let file = alloc();
        let cmap = alloc();
        let upm = face.units_per_em() as f32;
        let k = 1000.0 / upm;
        let ps_name = format!(
            "{}+{}",
            match weight {
                Weight::Regular => "ELTRAA",
                Weight::Medium => "ELTRAB",
                Weight::SemiBold => "ELTRAC",
                Weight::Mono => "ELTRAD",
            },
            match weight {
                Weight::Regular => "Inter-Regular",
                Weight::Medium => "Inter-Medium",
                Weight::SemiBold => "Inter-SemiBold",
                Weight::Mono => "JetBrainsMono-Regular",
            }
        );
        let system = SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        };
        pdf.type0_font(type0)
            .base_font(Name(ps_name.as_bytes()))
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(cmap);
        // Larghezze nell'ordine dei nuovi identificativi.
        let widths: Vec<f32> = fu
            .remapper
            .remapped_gids()
            .map(|old| {
                face.glyph_hor_advance(ttf_parser::GlyphId(old))
                    .unwrap_or(0) as f32
                    * k
            })
            .collect();
        let mut cf = pdf.cid_font(cid);
        cf.subtype(CidFontType::Type2)
            .base_font(Name(ps_name.as_bytes()))
            .system_info(system)
            .font_descriptor(descriptor)
            .default_width(0.0)
            .cid_to_gid_map_predefined(Name(b"Identity"));
        cf.widths().consecutive(0, widths);
        cf.finish();
        let bbox = face.global_bounding_box();
        let mut flags = FontFlags::SYMBOLIC;
        if *weight == Weight::Mono {
            flags |= FontFlags::FIXED_PITCH;
        }
        pdf.font_descriptor(descriptor)
            .name(Name(ps_name.as_bytes()))
            .flags(flags)
            .bbox(PdfRect::new(
                bbox.x_min as f32 * k,
                bbox.y_min as f32 * k,
                bbox.x_max as f32 * k,
                bbox.y_max as f32 * k,
            ))
            .italic_angle(0.0)
            .ascent(face.ascender() as f32 * k)
            .descent(face.descender() as f32 * k)
            .cap_height(face.capital_height().unwrap_or(face.ascender()) as f32 * k)
            .stem_v(match weight {
                Weight::SemiBold => 120.0,
                Weight::Medium => 100.0,
                _ => 80.0,
            })
            .font_file2(file);
        pdf.stream(file, &subset)
            .pair(Name(b"Length1"), subset.len() as i32);
        let mut map = UnicodeCmap::new(Name(b"Custom"), system);
        for (gid, ch) in &fu.chars {
            map.pair(*gid, *ch);
        }
        let map = map.finish();
        pdf.cmap(cmap, map.as_slice());
        font_refs.push((*weight, type0));
    }

    // Trasparenze.
    let mut alpha_refs = Vec::new();
    for &(fill, stroke) in w.alphas.keys() {
        let id = alloc();
        pdf.ext_graphics(id)
            .non_stroking_alpha(fill as f32 / 100.0)
            .stroking_alpha(stroke as f32 / 100.0);
        alpha_refs.push((alpha_name(fill, stroke), id));
    }

    // Pagine.
    let mut page_ids = Vec::new();
    for (pw, ph, content) in &contents {
        let page = alloc();
        let content_id = alloc();
        let compressed = compress(content);
        let mut s = pdf.stream(content_id, &compressed);
        s.filter(Filter::FlateDecode);
        s.finish();
        let mut p = pdf.page(page);
        p.media_box(PdfRect::new(0.0, 0.0, *pw, *ph))
            .parent(pages_id)
            .contents(content_id);
        let mut res = p.resources();
        let mut fonts = res.fonts();
        for (wgt, r) in &font_refs {
            fonts.pair(Name(font_name(*wgt)), *r);
        }
        fonts.finish();
        let mut gs = res.ext_g_states();
        for (name, r) in &alpha_refs {
            gs.pair(Name(name.as_bytes()), *r);
        }
        gs.finish();
        res.finish();
        p.finish();
        page_ids.push(page);
    }
    pdf.pages(pages_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);
    pdf.catalog(catalog_id).pages(pages_id);
    let mut di = pdf.document_info(info_id);
    if !info.title.is_empty() {
        di.title(TextStr(&info.title));
    }
    if !info.author.is_empty() {
        di.author(TextStr(&info.author));
    }
    if !info.subject.is_empty() {
        di.subject(TextStr(&info.subject));
    }
    di.creator(TextStr("ElectrON"));
    di.finish();
    pdf.finish()
}

/// I contenuti delle pagine compressi con zlib.
fn compress(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rect, Stroke, Text};

    #[test]
    fn pdf_con_due_pagine_e_testo_cercabile() {
        let mut a = Drawing::new(210.0, 297.0);
        a.stroke_rect(
            Rect::new(10.0, 10.0, 190.0, 277.0),
            Stroke::new(Color::BLACK, 0.5),
        );
        a.text(Text::new(
            "Schema elettrico — R1 10 kΩ",
            Point::new(20.0, 20.0),
            5.0,
        ));
        a.fill_rect(
            Rect::new(20.0, 40.0, 30.0, 10.0),
            Color::hex(0x2563eb).with_alpha(0.3),
        );
        let mut b = Drawing::new(297.0, 210.0);
        b.text(Text::new("Pagina 2", Point::new(20.0, 20.0), 6.0).weight(Weight::SemiBold));
        let bytes = document(
            &[a, b],
            MM,
            &Info {
                title: "Prova".into(),
                ..Info::default()
            },
        );
        assert!(bytes.starts_with(b"%PDF-"));
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("/Count 2"));
        assert!(s.contains("Inter-Regular"));
        assert!(s.contains("Inter-SemiBold"));
        assert!(s.contains("/ToUnicode"));
        assert!(s.contains("/ca 0.3"));
        // Il sottoinsieme è molto più piccolo dei caratteri interi.
        assert!(bytes.len() < 120_000, "{}", bytes.len());
    }
}
