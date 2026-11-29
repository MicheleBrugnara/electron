//! Un disegno tecnico come lista di primitive in millimetri, con l'origine in alto a
//! sinistra e la y verso il basso (come sul foglio).

/// Un punto in millimetri.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

pub const fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Il tratto: lo spessore segue la norma dei disegni tecnici (linee grosse per i
/// circuiti di potenza, sottili per quote e tabelle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pen {
    /// 0,5 mm: conduttori e simboli.
    Thick,
    /// 0,25 mm: tabelle, cornici, richiami.
    Thin,
    /// Tratteggio fine: collegamenti meccanici (per esempio il differenziale che apre
    /// l'interruttore).
    Dashed,
    /// Come Thick ma nel colore di evidenza: una verifica non superata.
    Warn,
}

impl Pen {
    pub fn width_mm(&self) -> f64 {
        match self {
            Pen::Thick | Pen::Warn => 0.5,
            Pen::Thin | Pen::Dashed => 0.25,
        }
    }
}

/// Allineamento orizzontale di un testo rispetto al suo punto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Line {
        a: Pt,
        b: Pt,
        pen: Pen,
    },
    /// Spezzata, chiusa se `closed`.
    Poly {
        pts: Vec<Pt>,
        closed: bool,
        pen: Pen,
    },
    Circle {
        c: Pt,
        r: f64,
        pen: Pen,
        filled: bool,
    },
    /// Arco da `a0` ad `a1` (radianti, in senso orario sul foglio perché la y scende).
    Arc {
        c: Pt,
        r: f64,
        a0: f64,
        a1: f64,
        pen: Pen,
    },
    Ellipse {
        c: Pt,
        rx: f64,
        ry: f64,
        pen: Pen,
    },
    /// Testo: `p` è la linea di base a metà altezza del carattere.
    Text {
        p: Pt,
        s: String,
        /// Altezza del carattere in mm (2,5 e 3,5 sono le altezze normalizzate).
        size: f64,
        anchor: Anchor,
        bold: bool,
        pen: Pen,
    },
}

/// Una zona cliccabile del disegno, per esempio la colonna di un circuito.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hotspot {
    pub id: usize,
    pub min: Pt,
    pub max: Pt,
}

/// Un foglio disegnato.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawing {
    /// Dimensioni del foglio in mm.
    pub width: f64,
    pub height: f64,
    pub items: Vec<Item>,
    pub hotspots: Vec<Hotspot>,
}

impl Drawing {
    pub fn new(width: f64, height: f64) -> Self {
        Drawing {
            width,
            height,
            ..Default::default()
        }
    }

    pub fn line(&mut self, a: Pt, b: Pt, pen: Pen) {
        self.items.push(Item::Line { a, b, pen });
    }

    pub fn poly(&mut self, pts: &[Pt], closed: bool, pen: Pen) {
        self.items.push(Item::Poly {
            pts: pts.to_vec(),
            closed,
            pen,
        });
    }

    pub fn rect(&mut self, a: Pt, b: Pt, pen: Pen) {
        self.poly(&[a, pt(b.x, a.y), b, pt(a.x, b.y)], true, pen);
    }

    pub fn circle(&mut self, c: Pt, r: f64, pen: Pen) {
        self.items.push(Item::Circle {
            c,
            r,
            pen,
            filled: false,
        });
    }

    pub fn dot(&mut self, c: Pt, r: f64) {
        self.items.push(Item::Circle {
            c,
            r,
            pen: Pen::Thick,
            filled: true,
        });
    }

    pub fn arc(&mut self, c: Pt, r: f64, a0: f64, a1: f64, pen: Pen) {
        self.items.push(Item::Arc { c, r, a0, a1, pen });
    }

    pub fn ellipse(&mut self, c: Pt, rx: f64, ry: f64, pen: Pen) {
        self.items.push(Item::Ellipse { c, rx, ry, pen });
    }

    pub fn text(&mut self, p: Pt, s: impl Into<String>, size: f64, anchor: Anchor) {
        self.items.push(Item::Text {
            p,
            s: s.into(),
            size,
            anchor,
            bold: false,
            pen: Pen::Thin,
        });
    }

    pub fn bold(&mut self, p: Pt, s: impl Into<String>, size: f64, anchor: Anchor) {
        self.items.push(Item::Text {
            p,
            s: s.into(),
            size,
            anchor,
            bold: true,
            pen: Pen::Thin,
        });
    }

    pub fn warn_text(&mut self, p: Pt, s: impl Into<String>, size: f64, anchor: Anchor) {
        self.items.push(Item::Text {
            p,
            s: s.into(),
            size,
            anchor,
            bold: true,
            pen: Pen::Warn,
        });
    }
}
