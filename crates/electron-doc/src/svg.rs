//! Esportazione in SVG.
//!
//! I testi restano testi (modificabili in Inkscape o in un programma di impaginazione), con
//! Inter e JetBrains Mono come primi caratteri e i caratteri di sistema come riserva.

use std::fmt::Write;

use crate::{font, Color, Drawing, Item, LineCap, LineJoin, Path, Segment, Weight};

fn num(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn path_data(p: &Path) -> String {
    let mut d = String::new();
    for s in &p.segments {
        match *s {
            Segment::MoveTo(a) => write!(d, "M{} {}", num(a.x), num(a.y)),
            Segment::LineTo(a) => write!(d, "L{} {}", num(a.x), num(a.y)),
            Segment::QuadTo(c, a) => {
                write!(d, "Q{} {} {} {}", num(c.x), num(c.y), num(a.x), num(a.y))
            }
            Segment::CubicTo(c1, c2, a) => write!(
                d,
                "C{} {} {} {} {} {}",
                num(c1.x),
                num(c1.y),
                num(c2.x),
                num(c2.y),
                num(a.x),
                num(a.y)
            ),
            Segment::Close => write!(d, "Z"),
        }
        .ok();
    }
    d
}

fn opacity(attr: &str, c: Color) -> String {
    if c.a < 0.999 {
        format!(" {attr}=\"{}\"", num(c.a.clamp(0.0, 1.0)))
    } else {
        String::new()
    }
}

struct Writer {
    out: String,
    clips: usize,
}

impl Writer {
    fn items(&mut self, items: &[Item], indent: usize) {
        let pad = "  ".repeat(indent);
        for item in items {
            match item {
                Item::Fill {
                    path,
                    color,
                    even_odd,
                } => {
                    writeln!(
                        self.out,
                        "{pad}<path d=\"{}\" fill=\"{}\"{}{}/>",
                        path_data(path),
                        color.css(),
                        opacity("fill-opacity", *color),
                        if *even_odd {
                            " fill-rule=\"evenodd\""
                        } else {
                            ""
                        }
                    )
                    .ok();
                }
                Item::Stroke { path, stroke } => {
                    let cap = match stroke.cap {
                        LineCap::Butt => "",
                        LineCap::Round => " stroke-linecap=\"round\"",
                        LineCap::Square => " stroke-linecap=\"square\"",
                    };
                    let join = match stroke.join {
                        LineJoin::Miter => "",
                        LineJoin::Round => " stroke-linejoin=\"round\"",
                        LineJoin::Bevel => " stroke-linejoin=\"bevel\"",
                    };
                    let dash = if stroke.dash.is_empty() {
                        String::new()
                    } else {
                        let v: Vec<String> = stroke.dash.iter().map(|d| num(*d)).collect();
                        format!(" stroke-dasharray=\"{}\"", v.join(" "))
                    };
                    writeln!(
                        self.out,
                        "{pad}<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{}{cap}{join}{dash}/>",
                        path_data(path),
                        stroke.color.css(),
                        num(stroke.width),
                        opacity("stroke-opacity", stroke.color),
                    )
                    .ok();
                }
                Item::Text(t) => {
                    let family = match t.weight {
                        Weight::Mono => "'JetBrains Mono', Menlo, Consolas, monospace",
                        _ => "Inter, 'Helvetica Neue', Arial, sans-serif",
                    };
                    for line in font::layout(t) {
                        if line.text.trim().is_empty() {
                            continue;
                        }
                        writeln!(
                            self.out,
                            "{pad}<text x=\"{}\" y=\"{}\" font-family=\"{family}\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\"{} xml:space=\"preserve\">{}</text>",
                            num(line.origin.x),
                            num(line.origin.y),
                            num(t.size),
                            font::css_weight(t.weight),
                            t.color.css(),
                            opacity("fill-opacity", t.color),
                            escape(&line.text)
                        )
                        .ok();
                    }
                }
                Item::Group {
                    transform,
                    clip,
                    items,
                } => {
                    let [a, b, c, d, e, f] = transform.0;
                    write!(
                        self.out,
                        "{pad}<g transform=\"matrix({} {} {} {} {} {})\"",
                        num(a),
                        num(b),
                        num(c),
                        num(d),
                        num(e),
                        num(f)
                    )
                    .ok();
                    if let Some(r) = clip {
                        self.clips += 1;
                        let id = format!("c{}", self.clips);
                        writeln!(self.out, ">").ok();
                        writeln!(
                            self.out,
                            "{pad}  <clipPath id=\"{id}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>",
                            num(r.x),
                            num(r.y),
                            num(r.width),
                            num(r.height)
                        )
                        .ok();
                        writeln!(self.out, "{pad}  <g clip-path=\"url(#{id})\">").ok();
                        self.items(items, indent + 2);
                        writeln!(self.out, "{pad}  </g>").ok();
                    } else {
                        writeln!(self.out, ">").ok();
                        self.items(items, indent + 1);
                    }
                    writeln!(self.out, "{pad}</g>").ok();
                }
            }
        }
    }
}

/// Il disegno come documento SVG. `unit` è l'unità delle dimensioni esterne ("px", "mm").
pub fn to_string(d: &Drawing, unit: &str) -> String {
    let mut w = Writer {
        out: String::new(),
        clips: 0,
    };
    writeln!(
        w.out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}{unit}\" height=\"{}{unit}\" viewBox=\"0 0 {} {}\">",
        num(d.width),
        num(d.height),
        num(d.width),
        num(d.height)
    )
    .ok();
    w.items(&d.items, 1);
    w.out.push_str("</svg>\n");
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Point, Rect, Stroke, Text};

    #[test]
    fn svg_con_forme_e_testo() {
        let mut d = Drawing::new(200.0, 100.0);
        d.fill_rect(Rect::new(0.0, 0.0, 200.0, 100.0), Color::WHITE);
        d.line(
            Point::new(0.0, 0.0),
            Point::new(10.0, 10.0),
            Stroke::new(Color::BLACK, 1.5).dashed(&[4.0, 2.0]),
        );
        d.text(Text::new("R1 <10 kΩ>", Point::new(5.0, 5.0), 12.0));
        let mut inner = Drawing::new(50.0, 50.0);
        inner.fill(
            Path::circle(Point::new(25.0, 25.0), 10.0),
            Color::hex(0x2563eb),
        );
        d.place(inner, Rect::new(100.0, 0.0, 100.0, 100.0));
        let s = to_string(&d, "px");
        assert!(s.starts_with("<?xml"));
        assert!(s.contains("stroke-dasharray=\"4 2\""));
        assert!(s.contains("R1 &lt;10 kΩ&gt;"));
        assert!(s.contains("clipPath"));
        assert!(s.contains("fill=\"#2563eb\""));
        assert!(s.trim_end().ends_with("</svg>"));
    }
}
