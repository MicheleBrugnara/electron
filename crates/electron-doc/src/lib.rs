//! Disegni vettoriali indipendenti dall'interfaccia, e la loro esportazione.
//!
//! Un [`Drawing`] è una lista di forme (tracciati pieni o contornati, testi, gruppi con una
//! trasformazione e un ritaglio) in un sistema di coordinate con l'asse y verso il basso, come
//! quello dello schermo. Lo stesso disegno si salva in SVG ([`svg`]), in PNG ([`png`]) o come
//! pagina di un PDF ([`pdf`]), con gli stessi caratteri dell'applicazione (Inter e JetBrains
//! Mono), così un grafico esportato è identico a quello sullo schermo.

pub mod font;
pub mod pdf;
pub mod png;
pub mod report;
pub mod sheet;
pub mod svg;

/// Un punto, nelle unità del disegno.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Un rettangolo con l'angolo in alto a sinistra in (x, y).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

/// Colore RGB con trasparenza, componenti tra 0 e 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Da un valore esadecimale 0xRRGGBB.
    pub const fn hex(v: u32) -> Self {
        Self::rgb(
            ((v >> 16) & 0xff) as f32 / 255.0,
            ((v >> 8) & 0xff) as f32 / 255.0,
            (v & 0xff) as f32 / 255.0,
        )
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// "#rrggbb", per l'SVG.
    pub fn css(&self) -> String {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", c(self.r), c(self.g), c(self.b))
    }
}

/// Un tratto di un tracciato.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    MoveTo(Point),
    LineTo(Point),
    QuadTo(Point, Point),
    CubicTo(Point, Point, Point),
    Close,
}

/// Un tracciato: una o più linee spezzate o curve.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Path {
    pub segments: Vec<Segment>,
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, p: Point) -> &mut Self {
        self.segments.push(Segment::MoveTo(p));
        self
    }

    pub fn line_to(&mut self, p: Point) -> &mut Self {
        self.segments.push(Segment::LineTo(p));
        self
    }

    pub fn quad_to(&mut self, c: Point, p: Point) -> &mut Self {
        self.segments.push(Segment::QuadTo(c, p));
        self
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) -> &mut Self {
        self.segments.push(Segment::CubicTo(c1, c2, p));
        self
    }

    pub fn close(&mut self) -> &mut Self {
        self.segments.push(Segment::Close);
        self
    }

    /// Un segmento da `a` a `b`.
    pub fn line(a: Point, b: Point) -> Self {
        let mut p = Self::new();
        p.move_to(a).line_to(b);
        p
    }

    /// Una spezzata, chiusa se `closed`.
    pub fn polyline(points: &[Point], closed: bool) -> Self {
        let mut p = Self::new();
        for (i, &pt) in points.iter().enumerate() {
            if i == 0 {
                p.move_to(pt);
            } else {
                p.line_to(pt);
            }
        }
        if closed && !points.is_empty() {
            p.close();
        }
        p
    }

    pub fn rect(r: Rect) -> Self {
        Self::polyline(
            &[
                Point::new(r.x, r.y),
                Point::new(r.right(), r.y),
                Point::new(r.right(), r.bottom()),
                Point::new(r.x, r.bottom()),
            ],
            true,
        )
    }

    /// Un cerchio, fatto di quattro curve di Bézier.
    pub fn circle(c: Point, r: f32) -> Self {
        let k = 0.552_284_8 * r;
        let mut p = Self::new();
        p.move_to(Point::new(c.x + r, c.y))
            .cubic_to(
                Point::new(c.x + r, c.y + k),
                Point::new(c.x + k, c.y + r),
                Point::new(c.x, c.y + r),
            )
            .cubic_to(
                Point::new(c.x - k, c.y + r),
                Point::new(c.x - r, c.y + k),
                Point::new(c.x - r, c.y),
            )
            .cubic_to(
                Point::new(c.x - r, c.y - k),
                Point::new(c.x - k, c.y - r),
                Point::new(c.x, c.y - r),
            )
            .cubic_to(
                Point::new(c.x + k, c.y - r),
                Point::new(c.x + r, c.y - k),
                Point::new(c.x + r, c.y),
            )
            .close();
        p
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// Come si disegna il contorno di un tracciato.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f32,
    pub cap: LineCap,
    pub join: LineJoin,
    /// Lunghezze alternate di tratto e spazio; vuoto per una linea continua.
    pub dash: Vec<f32>,
}

impl Stroke {
    pub fn new(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            dash: Vec::new(),
        }
    }

    pub fn round(mut self) -> Self {
        self.cap = LineCap::Round;
        self.join = LineJoin::Round;
        self
    }

    pub fn dashed(mut self, dash: &[f32]) -> Self {
        self.dash = dash.to_vec();
        self
    }
}

/// Il carattere di un testo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Weight {
    #[default]
    Regular,
    Medium,
    SemiBold,
    /// Monospaziato (JetBrains Mono), per le letture degli strumenti.
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignX {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignY {
    /// `position` è il bordo superiore della riga.
    #[default]
    Top,
    Center,
    Bottom,
    /// `position` è sulla linea di base.
    Baseline,
}

/// Un testo, su una o più righe (separate da `\n`).
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub content: String,
    pub position: Point,
    /// Corpo del carattere, nelle unità del disegno.
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
    pub align_x: AlignX,
    pub align_y: AlignY,
    /// Interlinea in multipli del corpo (1.3 come nell'interfaccia).
    pub line_height: f32,
}

impl Text {
    pub fn new(content: impl Into<String>, position: Point, size: f32) -> Self {
        Self {
            content: content.into(),
            position,
            size,
            weight: Weight::Regular,
            color: Color::BLACK,
            align_x: AlignX::Left,
            align_y: AlignY::Top,
            line_height: 1.3,
        }
    }

    pub fn weight(mut self, w: Weight) -> Self {
        self.weight = w;
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }

    pub fn align(mut self, x: AlignX, y: AlignY) -> Self {
        self.align_x = x;
        self.align_y = y;
        self
    }
}

/// Trasformazione affine [a b c d e f]: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform(pub [f32; 6]);

impl Transform {
    pub const IDENTITY: Transform = Transform([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn translate(x: f32, y: f32) -> Self {
        Transform([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn scale(s: f32) -> Self {
        Transform([s, 0.0, 0.0, s, 0.0, 0.0])
    }

    /// Prima `other`, poi `self`.
    pub fn then(self, other: Transform) -> Transform {
        let [a, b, c, d, e, f] = other.0;
        let [a2, b2, c2, d2, e2, f2] = self.0;
        Transform([
            a2 * a + c2 * b,
            b2 * a + d2 * b,
            a2 * c + c2 * d,
            b2 * c + d2 * d,
            a2 * e + c2 * f + e2,
            b2 * e + d2 * f + f2,
        ])
    }

    pub fn apply(&self, p: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        Point::new(a * p.x + c * p.y + e, b * p.x + d * p.y + f)
    }
}

/// Un elemento del disegno.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Fill {
        path: Path,
        color: Color,
        even_odd: bool,
    },
    Stroke {
        path: Path,
        stroke: Stroke,
    },
    Text(Text),
    /// Elementi trasformati insieme e, se c'è, ritagliati sul rettangolo (nelle coordinate
    /// del gruppo, prima della trasformazione).
    Group {
        transform: Transform,
        clip: Option<Rect>,
        items: Vec<Item>,
    },
}

/// Un disegno di dimensioni `width` × `height`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawing {
    pub width: f32,
    pub height: f32,
    pub items: Vec<Item>,
}

impl Drawing {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            items: Vec::new(),
        }
    }

    pub fn fill(&mut self, path: Path, color: Color) {
        if !path.is_empty() && color.a > 0.0 {
            self.items.push(Item::Fill {
                path,
                color,
                even_odd: false,
            });
        }
    }

    pub fn stroke(&mut self, path: Path, stroke: Stroke) {
        if !path.is_empty() && stroke.color.a > 0.0 && stroke.width > 0.0 {
            self.items.push(Item::Stroke { path, stroke });
        }
    }

    pub fn text(&mut self, text: Text) {
        if !text.content.trim().is_empty() && text.color.a > 0.0 {
            self.items.push(Item::Text(text));
        }
    }

    pub fn fill_rect(&mut self, r: Rect, color: Color) {
        self.fill(Path::rect(r), color);
    }

    pub fn stroke_rect(&mut self, r: Rect, stroke: Stroke) {
        self.stroke(Path::rect(r), stroke);
    }

    pub fn line(&mut self, a: Point, b: Point, stroke: Stroke) {
        self.stroke(Path::line(a, b), stroke);
    }

    /// Il rettangolo che contiene tutti gli elementi (punti di controllo compresi, testi con
    /// la loro larghezza), nelle coordinate del disegno; `None` se è vuoto.
    pub fn bounds(&self) -> Option<Rect> {
        fn walk(items: &[Item], t: Transform, acc: &mut Option<(Point, Point)>) {
            fn grow(acc: &mut Option<(Point, Point)>, p: Point, pad: f32) {
                let (lo, hi) = acc.get_or_insert((p, p));
                lo.x = lo.x.min(p.x - pad);
                lo.y = lo.y.min(p.y - pad);
                hi.x = hi.x.max(p.x + pad);
                hi.y = hi.y.max(p.y + pad);
            }
            for item in items {
                match item {
                    Item::Fill { path, .. } | Item::Stroke { path, .. } => {
                        let pad = match item {
                            Item::Stroke { stroke, .. } => stroke.width / 2.0,
                            _ => 0.0,
                        };
                        for s in &path.segments {
                            match *s {
                                Segment::MoveTo(a) | Segment::LineTo(a) => {
                                    grow(acc, t.apply(a), pad)
                                }
                                Segment::QuadTo(c, a) => {
                                    grow(acc, t.apply(c), pad);
                                    grow(acc, t.apply(a), pad);
                                }
                                Segment::CubicTo(c1, c2, a) => {
                                    grow(acc, t.apply(c1), pad);
                                    grow(acc, t.apply(c2), pad);
                                    grow(acc, t.apply(a), pad);
                                }
                                Segment::Close => {}
                            }
                        }
                    }
                    Item::Text(text) => {
                        let (asc, desc) = font::metrics(text.weight);
                        for line in font::layout(text) {
                            let top = Point::new(line.origin.x, line.origin.y - asc * text.size);
                            let bottom = Point::new(
                                line.origin.x + line.width,
                                line.origin.y + desc * text.size,
                            );
                            grow(acc, t.apply(top), 0.0);
                            grow(acc, t.apply(bottom), 0.0);
                        }
                    }
                    Item::Group {
                        transform, items, ..
                    } => walk(items, t.then(*transform), acc),
                }
            }
        }
        let mut acc = None;
        walk(&self.items, Transform::IDENTITY, &mut acc);
        acc.map(|(lo, hi)| Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
    }

    /// Inserisce un altro disegno nel rettangolo `into`, scalato in modo uniforme per starci
    /// dentro e centrato; il contenuto è ritagliato sui bordi dell'altro disegno.
    pub fn place(&mut self, other: Drawing, into: Rect) {
        if other.width <= 0.0 || other.height <= 0.0 {
            return;
        }
        let k = (into.width / other.width).min(into.height / other.height);
        let dx = into.x + (into.width - other.width * k) / 2.0;
        let dy = into.y + (into.height - other.height * k) / 2.0;
        self.items.push(Item::Group {
            transform: Transform([k, 0.0, 0.0, k, dx, dy]),
            clip: Some(Rect::new(0.0, 0.0, other.width, other.height)),
            items: other.items,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingombro_di_forme_trasformate() {
        let mut d = Drawing::new(10.0, 10.0);
        d.fill_rect(Rect::new(-5.0, 2.0, 3.0, 4.0), Color::BLACK);
        d.items.push(Item::Group {
            transform: Transform::translate(100.0, 0.0),
            clip: None,
            items: vec![Item::Fill {
                path: Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
                color: Color::BLACK,
                even_odd: false,
            }],
        });
        assert_eq!(d.bounds(), Some(Rect::new(-5.0, 0.0, 106.0, 6.0)));
    }

    #[test]
    fn composizione_delle_trasformazioni() {
        let t = Transform::translate(10.0, 5.0).then(Transform::scale(2.0));
        assert_eq!(t.apply(Point::new(1.0, 1.0)), Point::new(12.0, 7.0));
    }

    #[test]
    fn un_disegno_inserito_si_adatta_al_rettangolo() {
        let mut page = Drawing::new(100.0, 100.0);
        let chart = Drawing::new(200.0, 100.0);
        page.place(chart, Rect::new(0.0, 0.0, 100.0, 100.0));
        let Item::Group { transform, .. } = &page.items[0] else {
            panic!()
        };
        // Scala 0,5 e centrato in verticale.
        assert_eq!(transform.0, [0.5, 0.0, 0.0, 0.5, 0.0, 25.0]);
    }
}
