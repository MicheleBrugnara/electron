//! Una superficie di disegno comune allo schermo e all'esportazione.
//!
//! I grafici disegnano su un `S: Surface` invece che direttamente su un `canvas::Frame`:
//! sullo schermo la superficie è il frame di iced, nell'esportazione è un [`Recorder`] che
//! registra le stesse forme in un [`electron_doc::Drawing`], pronto per SVG, PNG o PDF.

use iced::widget::canvas::path::lyon_path;
use iced::widget::canvas::{Fill, Frame, LineCap, LineJoin, Path, Stroke, Style, Text};
use iced::{Color, Point, Size};

use electron_doc as doc;

/// Gli stessi metodi di `canvas::Frame` usati dai grafici (alcuni servono solo a qualcuno).
#[allow(dead_code)]
pub trait Surface {
    fn size(&self) -> Size;
    fn fill(&mut self, path: &Path, fill: impl Into<Fill>);
    fn stroke<'a>(&mut self, path: &Path, stroke: impl Into<Stroke<'a>>);
    fn fill_text(&mut self, text: impl Into<Text>);

    fn width(&self) -> f32 {
        self.size().width
    }

    fn height(&self) -> f32 {
        self.size().height
    }

    fn center(&self) -> Point {
        let s = self.size();
        Point::new(s.width / 2.0, s.height / 2.0)
    }

    fn fill_rectangle(&mut self, top_left: Point, size: Size, fill: impl Into<Fill>) {
        self.fill(&Path::rectangle(top_left, size), fill);
    }

    fn stroke_rectangle<'a>(&mut self, top_left: Point, size: Size, stroke: impl Into<Stroke<'a>>) {
        self.stroke(&Path::rectangle(top_left, size), stroke);
    }

    /// Come `Frame::with_save`; i grafici non trasformano il frame, quindi basta eseguire.
    fn with_save<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R
    where
        Self: Sized,
    {
        f(self)
    }
}

impl Surface for Frame {
    fn size(&self) -> Size {
        Frame::size(self)
    }

    fn fill(&mut self, path: &Path, fill: impl Into<Fill>) {
        Frame::fill(self, path, fill);
    }

    fn stroke<'a>(&mut self, path: &Path, stroke: impl Into<Stroke<'a>>) {
        Frame::stroke(self, path, stroke);
    }

    fn fill_text(&mut self, text: impl Into<Text>) {
        Frame::fill_text(self, text);
    }

    fn fill_rectangle(&mut self, top_left: Point, size: Size, fill: impl Into<Fill>) {
        Frame::fill_rectangle(self, top_left, size, fill);
    }

    fn stroke_rectangle<'a>(&mut self, top_left: Point, size: Size, stroke: impl Into<Stroke<'a>>) {
        Frame::stroke_rectangle(self, top_left, size, stroke);
    }
}

/// Registra il disegno in un [`doc::Drawing`] con le stesse dimensioni in pixel.
pub struct Recorder {
    pub drawing: doc::Drawing,
}

impl Recorder {
    pub fn new(size: Size) -> Self {
        Self {
            drawing: doc::Drawing::new(size.width, size.height),
        }
    }
}

pub fn color(c: Color) -> doc::Color {
    doc::Color::rgba(c.r, c.g, c.b, c.a)
}

fn point(p: lyon_path::math::Point) -> doc::Point {
    doc::Point::new(p.x, p.y)
}

/// Converte un tracciato di iced (lyon) nel modello del documento.
pub fn path(p: &Path) -> doc::Path {
    let mut out = doc::Path::new();
    for ev in p.raw().iter() {
        match ev {
            lyon_path::Event::Begin { at } => {
                out.move_to(point(at));
            }
            lyon_path::Event::Line { to, .. } => {
                out.line_to(point(to));
            }
            lyon_path::Event::Quadratic { ctrl, to, .. } => {
                out.quad_to(point(ctrl), point(to));
            }
            lyon_path::Event::Cubic {
                ctrl1, ctrl2, to, ..
            } => {
                out.cubic_to(point(ctrl1), point(ctrl2), point(to));
            }
            lyon_path::Event::End { close, .. } => {
                if close {
                    out.close();
                }
            }
        }
    }
    out
}

fn style_color(s: &Style) -> Color {
    match s {
        Style::Solid(c) => *c,
        // Le sfumature non si usano nei grafici: basta un colore medio.
        Style::Gradient(_) => Color::from_rgb(0.5, 0.5, 0.5),
    }
}

/// Il carattere del documento corrispondente a quello di iced.
pub fn weight(font: iced::Font) -> doc::Weight {
    if font.family == crate::theme::MONO.family {
        return doc::Weight::Mono;
    }
    match font.weight {
        iced::font::Weight::Medium => doc::Weight::Medium,
        iced::font::Weight::Semibold | iced::font::Weight::Bold | iced::font::Weight::ExtraBold => {
            doc::Weight::SemiBold
        }
        _ => doc::Weight::Regular,
    }
}

impl Surface for Recorder {
    fn size(&self) -> Size {
        Size::new(self.drawing.width, self.drawing.height)
    }

    fn fill(&mut self, p: &Path, fill: impl Into<Fill>) {
        let fill = fill.into();
        let mut item_path = path(p);
        // Iced chiude sempre i riempimenti.
        if !matches!(item_path.segments.last(), Some(doc::Segment::Close)) {
            item_path.close();
        }
        if item_path.segments.len() > 1 {
            self.drawing.items.push(doc::Item::Fill {
                path: item_path,
                color: color(style_color(&fill.style)),
                even_odd: matches!(fill.rule, iced::widget::canvas::fill::Rule::EvenOdd),
            });
        }
    }

    fn stroke<'a>(&mut self, p: &Path, stroke: impl Into<Stroke<'a>>) {
        let s = stroke.into();
        let mut st = doc::Stroke::new(color(style_color(&s.style)), s.width);
        st.cap = match s.line_cap {
            LineCap::Butt => doc::LineCap::Butt,
            LineCap::Round => doc::LineCap::Round,
            LineCap::Square => doc::LineCap::Square,
        };
        st.join = match s.line_join {
            LineJoin::Miter => doc::LineJoin::Miter,
            LineJoin::Round => doc::LineJoin::Round,
            LineJoin::Bevel => doc::LineJoin::Bevel,
        };
        st.dash = s.line_dash.segments.to_vec();
        self.drawing.stroke(path(p), st);
    }

    fn fill_text(&mut self, text: impl Into<Text>) {
        let t = text.into();
        let size = f32::from(t.size);
        let line_height = match t.line_height {
            iced::widget::text::LineHeight::Relative(r) => r,
            iced::widget::text::LineHeight::Absolute(px) => f32::from(px) / size.max(1.0),
        };
        self.drawing.text(doc::Text {
            content: t.content,
            position: doc::Point::new(t.position.x, t.position.y),
            size,
            weight: weight(t.font),
            color: color(t.color),
            align_x: match t.align_x {
                iced::widget::text::Alignment::Center => doc::AlignX::Center,
                iced::widget::text::Alignment::Right => doc::AlignX::Right,
                _ => doc::AlignX::Left,
            },
            align_y: match t.align_y {
                iced::alignment::Vertical::Center => doc::AlignY::Center,
                iced::alignment::Vertical::Bottom => doc::AlignY::Bottom,
                iced::alignment::Vertical::Top => doc::AlignY::Top,
            },
            line_height,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_registratore_converte_forme_e_testi() {
        let mut r = Recorder::new(Size::new(100.0, 50.0));
        r.fill_rectangle(Point::ORIGIN, Size::new(100.0, 50.0), Color::BLACK);
        r.stroke(
            &Path::line(Point::new(0.0, 0.0), Point::new(10.0, 10.0)),
            Stroke::default().with_color(Color::WHITE).with_width(2.0),
        );
        r.fill(&Path::circle(Point::new(50.0, 25.0), 5.0), Color::WHITE);
        r.fill_text(Text {
            content: "1 kHz".into(),
            position: Point::new(5.0, 5.0),
            font: crate::theme::MONO,
            ..Text::default()
        });
        let items = &r.drawing.items;
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[1], doc::Item::Stroke { stroke, .. } if stroke.width == 2.0));
        assert!(matches!(&items[3], doc::Item::Text(t) if t.weight == doc::Weight::Mono));
    }
}
