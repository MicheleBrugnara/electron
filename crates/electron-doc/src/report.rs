//! Impaginazione dei documenti di testo: titoli, paragrafi, tabelle e figure che scorrono
//! su più pagine. Il risultato sono i contenuti delle pagine, da mettere nei fogli con
//! cornice e cartiglio di [`crate::sheet`]. Le misure sono in millimetri.

use crate::{font, AlignX, AlignY, Color, Drawing, Item, Point, Rect, Stroke, Text, Weight};

const INK: Color = Color::rgb(0.08, 0.09, 0.11);
const MUTED: Color = Color::rgb(0.38, 0.41, 0.46);
const RULE: Color = Color::rgb(0.80, 0.82, 0.85);
const HEADER_BG: Color = Color::rgb(0.93, 0.94, 0.96);
const ACCENT: Color = Color::rgb(0.145, 0.388, 0.922);

/// Un blocco del documento.
#[derive(Debug, Clone)]
pub enum Block {
    /// Titolo di sezione: comincia sempre una pagina nuova se `new_page`.
    Heading { text: String, new_page: bool },
    /// Titolo piccolo dentro una sezione.
    Subheading(String),
    /// Testo normale, a capo sulle parole; le righe vuote separano i paragrafi.
    Paragraph(String),
    /// Testo piccolo e grigio.
    Note(String),
    /// Coppie etichetta/valore su due colonne.
    Facts(Vec<(String, String)>),
    /// Tabella con intestazione; `widths` sono le larghezze relative delle colonne.
    Table {
        headers: Vec<String>,
        widths: Vec<f32>,
        rows: Vec<Vec<String>>,
    },
    /// Un disegno (per esempio un grafico) adattato alla larghezza, con didascalia.
    Figure {
        drawing: Drawing,
        caption: String,
        /// Altezza massima in mm.
        max_height: f32,
    },
}

/// Pagine in costruzione.
struct Flow {
    area: Rect,
    pages: Vec<Vec<Item>>,
    y: f32,
}

impl Flow {
    fn page(&mut self) -> &mut Vec<Item> {
        self.pages.last_mut().expect("almeno una pagina")
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = self.area.y;
    }

    /// Fa spazio per `h` mm, passando alla pagina dopo se serve.
    fn need(&mut self, h: f32) {
        if self.y + h > self.area.bottom() && self.y > self.area.y + 0.1 {
            self.new_page();
        }
    }

    fn text(&mut self, t: Text) {
        self.page().push(Item::Text(t));
    }

    fn line(&mut self, a: Point, b: Point, s: Stroke) {
        self.page().push(Item::Stroke {
            path: crate::Path::line(a, b),
            stroke: s,
        });
    }

    fn rect(&mut self, r: Rect, c: Color) {
        self.page().push(Item::Fill {
            path: crate::Path::rect(r),
            color: c,
            even_odd: false,
        });
    }

    /// Righe di testo a capo nella larghezza `w`, a partire da `x`.
    fn wrapped(&mut self, s: &str, x: f32, w: f32, size: f32, weight: Weight, color: Color) {
        let lh = size * 1.45;
        for line in font::wrap(weight, size, s, w) {
            self.need(lh);
            self.text(
                Text::new(line, Point::new(x, self.y + size * 1.05), size)
                    .weight(weight)
                    .color(color)
                    .align(AlignX::Left, AlignY::Baseline),
            );
            self.y += lh;
        }
    }
}

fn ellipsize(s: &str, w: Weight, size: f32, max: f32) -> String {
    if font::width(w, size, s) <= max {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if font::width(w, size, &t) <= max {
            return t;
        }
    }
    String::new()
}

/// Impagina i blocchi nell'area `area` (la stessa su tutte le pagine).
pub fn flow(blocks: &[Block], area: Rect) -> Vec<Vec<Item>> {
    let mut f = Flow {
        area,
        pages: vec![Vec::new()],
        y: area.y,
    };
    let (x, w) = (area.x, area.width);
    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading { text, new_page } => {
                if *new_page && i > 0 && f.y > area.y + 0.1 {
                    f.new_page();
                }
                f.need(16.0);
                if f.y > area.y + 0.1 {
                    f.y += 4.0;
                }
                f.text(
                    Text::new(text.clone(), Point::new(x, f.y + 6.0), 6.0)
                        .weight(Weight::SemiBold)
                        .color(INK)
                        .align(AlignX::Left, AlignY::Baseline),
                );
                f.y += 9.0;
                let bar = Rect::new(x, f.y, 14.0, 0.8);
                f.rect(bar, ACCENT);
                f.y += 5.0;
            }
            Block::Subheading(t) => {
                f.need(12.0);
                f.y += 2.0;
                f.text(
                    Text::new(t.clone(), Point::new(x, f.y + 4.0), 4.0)
                        .weight(Weight::SemiBold)
                        .color(INK)
                        .align(AlignX::Left, AlignY::Baseline),
                );
                f.y += 7.0;
            }
            Block::Paragraph(t) => {
                for (k, para) in t.split("\n\n").enumerate() {
                    if k > 0 {
                        f.y += 2.0;
                    }
                    f.wrapped(para, x, w, 3.4, Weight::Regular, INK);
                }
                f.y += 3.0;
            }
            Block::Note(t) => {
                f.wrapped(t, x, w, 2.8, Weight::Regular, MUTED);
                f.y += 2.0;
            }
            Block::Facts(items) => {
                let lw = 42.0;
                for (label, value) in items {
                    let lines = font::wrap(Weight::Regular, 3.4, value, w - lw);
                    let h = 3.4 * 1.45 * lines.len().max(1) as f32 + 1.6;
                    f.need(h);
                    f.text(
                        Text::new(label.clone(), Point::new(x, f.y + 3.6), 3.0)
                            .color(MUTED)
                            .align(AlignX::Left, AlignY::Baseline),
                    );
                    for (k, line) in lines.iter().enumerate() {
                        f.text(
                            Text::new(
                                line.clone(),
                                Point::new(x + lw, f.y + 3.6 + k as f32 * 3.4 * 1.45),
                                3.4,
                            )
                            .weight(if k == 0 {
                                Weight::Medium
                            } else {
                                Weight::Regular
                            })
                            .color(INK)
                            .align(AlignX::Left, AlignY::Baseline),
                        );
                    }
                    f.y += h;
                    f.line(
                        Point::new(x, f.y - 0.8),
                        Point::new(x + w, f.y - 0.8),
                        Stroke::new(RULE, 0.2),
                    );
                }
                f.y += 4.0;
            }
            Block::Table {
                headers,
                widths,
                rows,
            } => {
                let total: f32 = widths.iter().sum::<f32>().max(1e-6);
                let cols: Vec<f32> = widths.iter().map(|c| c / total * w).collect();
                let rh = 6.5;
                let size = 3.0;
                let header = |f: &mut Flow| {
                    f.rect(Rect::new(x, f.y, w, rh), HEADER_BG);
                    let mut cx = x;
                    for (h, cw) in headers.iter().zip(&cols) {
                        let t = ellipsize(h, Weight::SemiBold, size, cw - 3.0);
                        f.text(
                            Text::new(t, Point::new(cx + 1.5, f.y + rh / 2.0), size)
                                .weight(Weight::SemiBold)
                                .color(INK)
                                .align(AlignX::Left, AlignY::Center),
                        );
                        cx += cw;
                    }
                    f.y += rh;
                };
                f.need(rh * 2.0);
                header(&mut f);
                // Le celle lunghe vanno a capo (al massimo quattro righe): la riga si
                // allunga quanto la cella più alta.
                let lh = size * 1.4;
                for row in rows {
                    let cells: Vec<Vec<String>> = row
                        .iter()
                        .zip(&cols)
                        .map(|(cell, cw)| {
                            let mut lines = font::wrap(Weight::Regular, size, cell, cw - 3.0);
                            if lines.len() > 4 {
                                let rest = lines[3..].join(" ");
                                lines.truncate(3);
                                lines.push(ellipsize(&rest, Weight::Regular, size, cw - 3.0));
                            }
                            lines
                        })
                        .collect();
                    let n = cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
                    let h = rh.max(n as f32 * lh + (rh - lh));
                    if f.y + h > area.bottom() {
                        f.new_page();
                        header(&mut f);
                    }
                    let mut cx = x;
                    for (lines, cw) in cells.iter().zip(&cols) {
                        for (k, line) in lines.iter().enumerate() {
                            let t = ellipsize(line, Weight::Regular, size, cw - 3.0);
                            let cy = if n == 1 {
                                f.y + rh / 2.0
                            } else {
                                f.y + (rh - lh) / 2.0 + lh * (k as f32 + 0.5)
                            };
                            f.text(
                                Text::new(t, Point::new(cx + 1.5, cy), size)
                                    .color(INK)
                                    .align(AlignX::Left, AlignY::Center),
                            );
                        }
                        cx += cw;
                    }
                    f.y += h;
                    f.line(
                        Point::new(x, f.y),
                        Point::new(x + w, f.y),
                        Stroke::new(RULE, 0.2),
                    );
                }
                f.y += 5.0;
            }
            Block::Figure {
                drawing,
                caption,
                max_height,
            } => {
                if drawing.width <= 0.0 || drawing.height <= 0.0 {
                    continue;
                }
                let k = (w / drawing.width).min(max_height / drawing.height);
                let (dw, dh) = (drawing.width * k, drawing.height * k);
                let cap = font::wrap(Weight::Regular, 3.0, caption, w);
                let ch = if caption.is_empty() {
                    0.0
                } else {
                    cap.len() as f32 * 3.0 * 1.45 + 2.0
                };
                f.need(dh + ch + 2.0);
                let r = Rect::new(x + (w - dw) / 2.0, f.y, dw, dh);
                let mut tmp = Drawing::new(1.0, 1.0);
                tmp.place(drawing.clone(), r);
                f.page().extend(tmp.items);
                f.y += dh + 2.0;
                if !caption.is_empty() {
                    f.wrapped(caption, x, w, 3.0, Weight::Regular, MUTED);
                }
                f.y += 5.0;
            }
        }
    }
    f.pages.retain(|p| !p.is_empty());
    if f.pages.is_empty() {
        f.pages.push(Vec::new());
    }
    f.pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_tabella_lunga_va_su_piu_pagine() {
        let rows: Vec<Vec<String>> = (0..80)
            .map(|i| vec![format!("R{i}"), "10 kΩ".into()])
            .collect();
        let pages = flow(
            &[
                Block::Heading {
                    text: "Distinta materiali".into(),
                    new_page: false,
                },
                Block::Table {
                    headers: vec!["Rif.".into(), "Valore".into()],
                    widths: vec![1.0, 2.0],
                    rows,
                },
            ],
            Rect::new(0.0, 0.0, 170.0, 200.0),
        );
        assert!(pages.len() >= 2);
    }

    #[test]
    fn un_titolo_con_new_page_apre_una_pagina() {
        let pages = flow(
            &[
                Block::Paragraph("Introduzione".into()),
                Block::Heading {
                    text: "Analisi".into(),
                    new_page: true,
                },
                Block::Figure {
                    drawing: Drawing::new(1200.0, 600.0),
                    caption: "Bode".into(),
                    max_height: 90.0,
                },
            ],
            Rect::new(0.0, 0.0, 170.0, 200.0),
        );
        assert_eq!(pages.len(), 2);
    }
}
