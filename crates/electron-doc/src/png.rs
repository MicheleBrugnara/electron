//! Esportazione in PNG con `tiny-skia`; i testi sono disegnati dai contorni dei glifi.

use tiny_skia::{
    FillRule, Mask, Paint, PathBuilder, Pixmap, Shader, StrokeDash, Transform as SkTransform,
};

use crate::{font, Color, Drawing, Item, LineCap, LineJoin, Path, Segment};

fn sk_path(p: &Path) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    for s in &p.segments {
        match *s {
            Segment::MoveTo(a) => b.move_to(a.x, a.y),
            Segment::LineTo(a) => b.line_to(a.x, a.y),
            Segment::QuadTo(c, a) => b.quad_to(c.x, c.y, a.x, a.y),
            Segment::CubicTo(c1, c2, a) => b.cubic_to(c1.x, c1.y, c2.x, c2.y, a.x, a.y),
            Segment::Close => b.close(),
        }
    }
    b.finish()
}

fn paint(c: Color) -> Paint<'static> {
    Paint {
        shader: Shader::SolidColor(
            tiny_skia::Color::from_rgba(
                c.r.clamp(0.0, 1.0),
                c.g.clamp(0.0, 1.0),
                c.b.clamp(0.0, 1.0),
                c.a.clamp(0.0, 1.0),
            )
            .unwrap_or(tiny_skia::Color::BLACK),
        ),
        anti_alias: true,
        ..Paint::default()
    }
}

/// Trasforma i contorni di un glifo in un tracciato di tiny-skia.
struct Outline {
    b: PathBuilder,
    x: f32,
    y: f32,
    k: f32,
}

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.b.move_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.b.line_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.b.quad_to(
            self.x + x1 * self.k,
            self.y - y1 * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        );
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.b.cubic_to(
            self.x + x1 * self.k,
            self.y - y1 * self.k,
            self.x + x2 * self.k,
            self.y - y2 * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        );
    }
    fn close(&mut self) {
        self.b.close();
    }
}

fn draw(pix: &mut Pixmap, items: &[Item], ts: SkTransform, mask: Option<&Mask>) {
    for item in items {
        match item {
            Item::Fill {
                path,
                color,
                even_odd,
            } => {
                if let Some(p) = sk_path(path) {
                    let rule = if *even_odd {
                        FillRule::EvenOdd
                    } else {
                        FillRule::Winding
                    };
                    pix.fill_path(&p, &paint(*color), rule, ts, mask);
                }
            }
            Item::Stroke { path, stroke } => {
                if let Some(p) = sk_path(path) {
                    let sk = tiny_skia::Stroke {
                        width: stroke.width,
                        line_cap: match stroke.cap {
                            LineCap::Butt => tiny_skia::LineCap::Butt,
                            LineCap::Round => tiny_skia::LineCap::Round,
                            LineCap::Square => tiny_skia::LineCap::Square,
                        },
                        line_join: match stroke.join {
                            LineJoin::Miter => tiny_skia::LineJoin::Miter,
                            LineJoin::Round => tiny_skia::LineJoin::Round,
                            LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
                        },
                        dash: if stroke.dash.len() >= 2 {
                            let mut d = stroke.dash.clone();
                            if d.len() % 2 == 1 {
                                d.extend_from_within(..);
                            }
                            StrokeDash::new(d, 0.0)
                        } else {
                            None
                        },
                        ..tiny_skia::Stroke::default()
                    };
                    pix.stroke_path(&p, &paint(stroke.color), &sk, ts, mask);
                }
            }
            Item::Text(t) => {
                let face = font::face(t.weight);
                let k = t.size / face.units_per_em() as f32;
                let mut o = Outline {
                    b: PathBuilder::new(),
                    x: 0.0,
                    y: 0.0,
                    k,
                };
                for line in font::layout(t) {
                    for g in &line.glyphs {
                        o.x = g.x;
                        o.y = line.origin.y;
                        face.outline_glyph(g.id, &mut o);
                    }
                }
                let b = std::mem::replace(&mut o.b, PathBuilder::new());
                if let Some(p) = b.finish() {
                    pix.fill_path(&p, &paint(t.color), FillRule::Winding, ts, mask);
                }
            }
            Item::Group {
                transform,
                clip,
                items,
            } => {
                let [a, b, c, d, e, f] = transform.0;
                let inner = ts.pre_concat(SkTransform::from_row(a, b, c, d, e, f));
                let clip_mask = clip.and_then(|r| {
                    let rect = tiny_skia::Rect::from_xywh(r.x, r.y, r.width, r.height)?;
                    let mut m = Mask::new(pix.width(), pix.height())?;
                    m.fill_path(
                        &PathBuilder::from_rect(rect),
                        FillRule::Winding,
                        true,
                        inner,
                    );
                    if let Some(outer) = mask {
                        // Intersezione con il ritaglio esterno.
                        let data: Vec<u8> = m
                            .data()
                            .iter()
                            .zip(outer.data())
                            .map(|(a, b)| ((*a as u16 * *b as u16) / 255) as u8)
                            .collect();
                        m.data_mut().copy_from_slice(&data);
                    }
                    Some(m)
                });
                draw(pix, items, inner, clip_mask.as_ref().or(mask));
            }
        }
    }
}

/// Disegna su un'immagine `scale` volte più grande del disegno, su fondo `background`
/// (trasparente se `None`).
pub fn render(d: &Drawing, scale: f32, background: Option<Color>) -> Option<Pixmap> {
    let w = (d.width * scale).ceil().max(1.0) as u32;
    let h = (d.height * scale).ceil().max(1.0) as u32;
    let mut pix = Pixmap::new(w, h)?;
    if let Some(bg) = background {
        if let Shader::SolidColor(c) = paint(bg).shader {
            pix.fill(c);
        }
    }
    draw(
        &mut pix,
        &d.items,
        SkTransform::from_scale(scale, scale),
        None,
    );
    Some(pix)
}

/// Il disegno come file PNG.
pub fn to_bytes(d: &Drawing, scale: f32, background: Option<Color>) -> Result<Vec<u8>, String> {
    render(d, scale, background)
        .ok_or_else(|| "immagine troppo grande".to_string())?
        .encode_png()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Point, Rect, Stroke, Text};

    #[test]
    fn png_disegna_forme_e_testo() {
        let mut d = Drawing::new(120.0, 40.0);
        d.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), Color::hex(0xff0000));
        d.line(
            Point::new(0.0, 30.0),
            Point::new(120.0, 30.0),
            Stroke::new(Color::BLACK, 2.0),
        );
        d.text(Text::new("Vout", Point::new(40.0, 2.0), 14.0));
        let pix = render(&d, 2.0, Some(Color::WHITE)).unwrap();
        assert_eq!((pix.width(), pix.height()), (240, 80));
        // Il quadrato rosso in alto a sinistra.
        let px = pix.pixel(10, 10).unwrap();
        assert_eq!((px.red(), px.green(), px.blue()), (255, 0, 0));
        // Il testo ha lasciato qualche pixel scuro nella sua zona.
        let dark = (80..200)
            .flat_map(|x| (4..40).map(move |y| (x, y)))
            .filter(|&(x, y)| pix.pixel(x, y).unwrap().red() < 128)
            .count();
        assert!(dark > 50, "{dark}");
        let bytes = to_bytes(&d, 1.0, None).unwrap();
        assert_eq!(&bytes[1..4], b"PNG");
    }
}
