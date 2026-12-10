//! I disegni delle procedure guidate: un grafico a curve con le etichette sulle curve
//! (anche in scala logaritmica), lo schema a blocchi del collegamento, il diagramma dei
//! livelli e lo schizzo del percorso radio.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::widget::text::Alignment as A;
use iced::{Color, Font, Point, Rectangle, Renderer, Size, Theme};

use crate::dsp::chart::nice_step;
use crate::export::Surface;
use crate::{theme, Message};

fn txt<S: Surface>(f: &mut S, s: &str, p: Point, c: Color, size: f32, font: Font, ax: A) {
    f.fill_text(Text {
        content: s.to_string(),
        position: p,
        color: c,
        size: size.into(),
        font,
        align_x: ax,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

fn stroke(c: Color, w: f32) -> Stroke<'static> {
    Stroke::default().with_color(c).with_width(w)
}

fn dashed(c: Color, w: f32) -> Stroke<'static> {
    Stroke {
        line_dash: LineDash {
            segments: &[5.0, 4.0],
            offset: 0,
        },
        ..stroke(c, w)
    }
}

/// Il colore sul tema: un po' più scuro sul chiaro.
fn ink(theme: &Theme, c: Color) -> Color {
    if theme.extended_palette().is_dark {
        c
    } else {
        Color::from_rgb(c.r * 0.72, c.g * 0.72, c.b * 0.72)
    }
}

// ======================================================================================
// Grafico a curve
// ======================================================================================

/// Una curva del grafico.
pub struct Curve {
    pub label: String,
    pub color: Color,
    pub points: Vec<(f64, f64)>,
    /// In evidenza (tratto spesso) o di confronto (tratteggio sottile).
    pub strong: bool,
}

/// Un punto con etichetta.
pub struct Dot {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub color: Color,
}

/// Una retta verticale o orizzontale con etichetta.
pub struct Rule {
    pub vertical: bool,
    pub at: f64,
    pub label: String,
    pub color: Color,
}

/// Una zona colorata.
pub struct Band {
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub color: Color,
}

/// Un grafico XY sullo schermo scuro, con le etichette scritte in fondo a ogni curva.
pub struct Plot {
    pub header: String,
    pub x_label: String,
    pub y_label: String,
    pub x_range: (f64, f64),
    pub y_range: (f64, f64),
    pub x_fmt: fn(f64) -> String,
    pub y_fmt: fn(f64) -> String,
    /// Passo della griglia: `None` per quello automatico.
    pub x_step: Option<f64>,
    pub y_step: Option<f64>,
    pub curves: Vec<Curve>,
    pub dots: Vec<Dot>,
    pub rules: Vec<Rule>,
    pub bands: Vec<Band>,
    /// Legenda in un riquadro in alto a destra invece delle etichette in fondo alle curve
    /// (quando molte curve escono dallo stesso lato).
    pub legend: bool,
}

impl Plot {
    pub fn new(x_range: (f64, f64), y_range: (f64, f64)) -> Plot {
        Plot {
            header: String::new(),
            x_label: String::new(),
            y_label: String::new(),
            x_range,
            y_range,
            x_fmt: |v| crate::power::num(v, 0),
            y_fmt: |v| crate::power::num(v, 0),
            x_step: None,
            y_step: None,
            curves: Vec::new(),
            dots: Vec::new(),
            rules: Vec::new(),
            bands: Vec::new(),
            legend: false,
        }
    }

    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        state: &PlotState,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        f.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_c = theme::SCREEN_TEXT;
        let muted = Color { a: 0.65, ..text_c };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.1);
        let grid_strong = Color::from_rgba(0.6, 0.7, 0.8, 0.3);
        let gutter = if self.legend { 24.0 } else { 150.0 };
        let plot = Rectangle {
            x: 64.0,
            y: 48.0,
            width: (bounds.width - 64.0 - gutter).max(10.0),
            height: (bounds.height - 48.0 - 44.0).max(10.0),
        };
        let (x0, x1) = self.x_range;
        let (y0, y1) = self.y_range;
        let sx = |x: f64| plot.x + ((x - x0) / (x1 - x0)) as f32 * plot.width;
        let sy = |y: f64| plot.y + plot.height - ((y - y0) / (y1 - y0)) as f32 * plot.height;
        let inside = |p: Point| {
            p.x >= plot.x - 0.5
                && p.x <= plot.x + plot.width + 0.5
                && p.y >= plot.y - 0.5
                && p.y <= plot.y + plot.height + 0.5
        };

        for b in &self.bands {
            let xa = sx(b.x.0.max(x0));
            let xb = sx(b.x.1.min(x1));
            let ya = sy(b.y.1.min(y1));
            let yb = sy(b.y.0.max(y0));
            if xb > xa && yb > ya {
                f.fill_rectangle(Point::new(xa, ya), Size::new(xb - xa, yb - ya), b.color);
            }
        }

        let xs = self
            .x_step
            .unwrap_or_else(|| nice_step(x1 - x0, (plot.width / 80.0).max(2.0) as f64));
        let mut v = (x0 / xs).ceil() * xs;
        while v <= x1 + xs * 1e-6 {
            let x = sx(v);
            f.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                stroke(grid, 1.0),
            );
            txt(
                f,
                &(self.x_fmt)(v),
                Point::new(x, plot.y + plot.height + 12.0),
                muted,
                11.0,
                theme::MONO,
                A::Center,
            );
            v += xs;
        }
        let ys = self
            .y_step
            .unwrap_or_else(|| nice_step(y1 - y0, (plot.height / 38.0).max(2.0) as f64));
        let mut v = (y0 / ys).ceil() * ys;
        while v <= y1 + ys * 1e-6 {
            let y = sy(v);
            f.stroke(
                &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                stroke(grid, 1.0),
            );
            txt(
                f,
                &(self.y_fmt)(v),
                Point::new(plot.x - 6.0, y),
                muted,
                11.0,
                theme::MONO,
                A::Right,
            );
            v += ys;
        }
        txt(
            f,
            &self.x_label,
            Point::new(plot.x + plot.width / 2.0, plot.y + plot.height + 30.0),
            muted,
            11.0,
            theme::SANS,
            A::Center,
        );
        txt(
            f,
            &self.y_label,
            Point::new(12.0, plot.y - 13.0),
            muted,
            11.0,
            theme::SANS,
            A::Left,
        );

        // Le curve: prima quelle di confronto, poi quelle in evidenza.
        let mut labels: Vec<(f32, String, Color, bool)> = Vec::new();
        for strong in [false, true] {
            for c in self.curves.iter().filter(|c| c.strong == strong) {
                let mut runs: Vec<Vec<Point>> = vec![Vec::new()];
                for (x, y) in &c.points {
                    if !x.is_finite() || !y.is_finite() {
                        continue;
                    }
                    let p = Point::new(sx(*x), sy(*y));
                    if inside(p) {
                        if let Some(r) = runs.last_mut() {
                            r.push(p);
                        }
                    } else if runs.last().is_some_and(|r| !r.is_empty()) {
                        runs.push(Vec::new());
                    }
                }
                for r in runs.iter().filter(|r| r.len() > 1) {
                    let path = Path::new(|b| {
                        b.move_to(r[0]);
                        for q in &r[1..] {
                            b.line_to(*q);
                        }
                    });
                    let alpha = if strong { 1.0 } else { 0.75 };
                    let color = Color {
                        a: alpha,
                        ..c.color
                    };
                    f.stroke(
                        &path,
                        if strong {
                            stroke(color, 2.6)
                        } else {
                            dashed(color, 1.3)
                        },
                    );
                }
                // L'etichetta va a destra del grafico, all'altezza dove la curva esce.
                if let Some(last) = runs
                    .iter()
                    .rev()
                    .find(|r| r.len() > 1)
                    .and_then(|r| r.last())
                {
                    if !c.label.is_empty() {
                        labels.push((last.y, c.label.clone(), c.color, strong));
                    }
                }
            }
        }
        if self.legend {
            // La legenda: prima le curve in evidenza.
            let mut items: Vec<&Curve> = self.curves.iter().filter(|c| c.strong).collect();
            items.extend(self.curves.iter().filter(|c| !c.strong));
            let items: Vec<&Curve> = items.into_iter().filter(|c| !c.label.is_empty()).collect();
            let w = items
                .iter()
                .map(|c| c.label.chars().count())
                .max()
                .unwrap_or(0) as f32
                * 6.4
                + 44.0;
            let h = items.len() as f32 * 15.0 + 10.0;
            let tl = Point::new(plot.x + plot.width - w - 8.0, plot.y + 8.0);
            f.fill(
                &Path::rounded_rectangle(tl, Size::new(w, h), 4.0.into()),
                Color::from_rgba(0.04, 0.05, 0.08, 0.88),
            );
            for (i, c) in items.iter().enumerate() {
                let y = tl.y + 12.0 + i as f32 * 15.0;
                let a = Point::new(tl.x + 8.0, y);
                let b = Point::new(tl.x + 28.0, y);
                f.stroke(
                    &Path::line(a, b),
                    if c.strong {
                        stroke(c.color, 2.6)
                    } else {
                        dashed(c.color, 1.3)
                    },
                );
                txt(
                    f,
                    &c.label,
                    Point::new(tl.x + 34.0, y),
                    if c.strong {
                        c.color
                    } else {
                        Color { a: 0.9, ..c.color }
                    },
                    10.5,
                    if c.strong {
                        theme::SANS_SEMIBOLD
                    } else {
                        theme::SANS
                    },
                    A::Left,
                );
            }
            labels.clear();
        }
        // Le etichette a destra, spostate perché non si sovrappongano.
        labels.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut prev = f32::MIN;
        for (y, l, c, strong) in labels.iter_mut() {
            let yy = (*y).max(prev + 13.0);
            prev = yy;
            txt(
                f,
                l,
                Point::new(plot.x + plot.width + 8.0, yy),
                if *strong { *c } else { Color { a: 0.85, ..*c } },
                if *strong { 11.5 } else { 10.5 },
                if *strong {
                    theme::SANS_SEMIBOLD
                } else {
                    theme::SANS
                },
                A::Left,
            );
        }

        for (k, r) in self.rules.iter().enumerate() {
            if r.vertical {
                if r.at < x0 || r.at > x1 {
                    continue;
                }
                let x = sx(r.at);
                f.stroke(
                    &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                    Stroke {
                        line_dash: LineDash {
                            segments: &[3.0, 3.0],
                            offset: 0,
                        },
                        ..stroke(r.color, 1.4)
                    },
                );
                let right = x < plot.x + plot.width * 0.7;
                txt(
                    f,
                    &r.label,
                    Point::new(
                        if right { x + 5.0 } else { x - 5.0 },
                        plot.y + 10.0 + 15.0 * k as f32,
                    ),
                    r.color,
                    11.0,
                    theme::SANS_MEDIUM,
                    if right { A::Left } else { A::Right },
                );
            } else {
                if r.at < y0 || r.at > y1 {
                    continue;
                }
                let y = sy(r.at);
                f.stroke(
                    &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                    Stroke {
                        line_dash: LineDash {
                            segments: &[3.0, 3.0],
                            offset: 0,
                        },
                        ..stroke(r.color, 1.4)
                    },
                );
                txt(
                    f,
                    &r.label,
                    Point::new(plot.x + 6.0, y - 9.0),
                    r.color,
                    11.0,
                    theme::SANS_MEDIUM,
                    A::Left,
                );
            }
        }

        for d in &self.dots {
            let p = Point::new(sx(d.x), sy(d.y));
            if !inside(p) {
                continue;
            }
            f.fill(&Path::circle(p, 5.0), d.color);
            f.stroke(&Path::circle(p, 5.0), stroke(theme::SCREEN_BG, 1.5));
            if !d.label.is_empty() {
                // Vicino al bordo destro l'etichetta va a sinistra del punto.
                let right = p.x > plot.x + plot.width * 0.7;
                // Un fondo scuro tiene leggibile l'etichetta sopra le curve.
                let w = d.label.chars().count() as f32 * 6.3 + 6.0;
                let x0 = if right { p.x - 11.0 - w } else { p.x + 5.0 };
                f.fill(
                    &Path::rounded_rectangle(
                        Point::new(x0, p.y - 17.0),
                        Size::new(w + 6.0, 16.0),
                        3.0.into(),
                    ),
                    Color::from_rgba(0.04, 0.05, 0.08, 0.8),
                );
                txt(
                    f,
                    &d.label,
                    Point::new(if right { p.x - 8.0 } else { p.x + 8.0 }, p.y - 9.0),
                    d.color,
                    11.0,
                    theme::SANS_MEDIUM,
                    if right { A::Right } else { A::Left },
                );
            }
        }

        f.stroke(
            &Path::rectangle(
                Point::new(plot.x, plot.y),
                Size::new(plot.width, plot.height),
            ),
            stroke(grid_strong, 1.0),
        );
        txt(
            f,
            &crate::dsp::fit(&self.header, bounds.width - 20.0),
            Point::new(12.0, 13.0),
            Color { a: 0.9, ..text_c },
            12.0,
            theme::MONO,
            A::Left,
        );

        // Lettura sotto il mouse.
        if let Some(h) = state.hover {
            if h.x >= plot.x
                && h.x <= plot.x + plot.width
                && h.y >= plot.y
                && h.y <= plot.y + plot.height
            {
                let xv = x0 + (h.x - plot.x) as f64 / plot.width as f64 * (x1 - x0);
                let yv = y0 + (plot.y + plot.height - h.y) as f64 / plot.height as f64 * (y1 - y0);
                f.stroke(
                    &Path::line(
                        Point::new(h.x, plot.y),
                        Point::new(h.x, plot.y + plot.height),
                    ),
                    stroke(muted, 1.0),
                );
                let s = format!("{}  ·  {}", (self.x_fmt)(xv), (self.y_fmt)(yv));
                let w = s.chars().count() as f32 * 7.0 + 14.0;
                let pos = Point::new(
                    if h.x + 12.0 + w < bounds.width {
                        h.x + 12.0
                    } else {
                        h.x - 12.0 - w
                    },
                    (h.y - 24.0).max(plot.y),
                );
                f.fill(
                    &Path::rounded_rectangle(pos, Size::new(w, 20.0), 4.0.into()),
                    Color::from_rgba(0.08, 0.1, 0.14, 0.94),
                );
                txt(
                    f,
                    &s,
                    Point::new(pos.x + 7.0, pos.y + 10.0),
                    text_c,
                    11.0,
                    theme::MONO,
                    A::Left,
                );
            }
        }
    }
}

#[derive(Default)]
pub struct PlotState {
    hover: Option<Point>,
}

impl canvas::Program<Message> for Plot {
    type State = PlotState;

    fn update(
        &self,
        state: &mut PlotState,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hover = cursor.position_in(bounds);
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hover = None;
                Some(Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &PlotState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

crate::paintable!(Plot, PlotState);

// ======================================================================================
// Schema a blocchi
// ======================================================================================

/// Il simbolo di un blocco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Radio,
    Amplifier,
    Filter,
    Antenna,
}

/// Un blocco dello schema.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub symbol: Symbol,
    /// Il ruolo (PA, LNA, filtro…).
    pub role: String,
    pub part: String,
    pub detail: String,
    /// Il livello del segnale all'uscita del blocco (dBm), scritto sulla freccia.
    pub level: Option<f64>,
    pub color: Color,
}

/// Lo schema del collegamento: il nodo A in alto da sinistra a destra, il canale che
/// scende a destra, il nodo B in basso da destra a sinistra.
pub struct BlockDiagram {
    pub tx: Vec<Block>,
    pub rx: Vec<Block>,
    /// Le scritte sul canale.
    pub channel: Vec<String>,
    pub title_tx: String,
    pub title_rx: String,
}

fn level_text(p: f64) -> String {
    format!("{} dBm", electron_guide::signed(p, 1))
}

impl BlockDiagram {
    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let t = theme::tokens(theme);
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        let n = self.tx.len().max(self.rx.len()).max(1) as f32;
        let right_room = 170.0;
        let avail = bounds.width - 40.0 - right_room;
        let slot = (avail / n).clamp(110.0, 200.0);
        let box_w = (slot * 0.52).clamp(54.0, 76.0);
        let box_h = 46.0;
        let row_h = (bounds.height / 2.0).max(150.0);
        let y_tx = 72.0;
        let y_rx = row_h + 72.0;
        let x0 = 24.0 + slot / 2.0;
        let x_chan = 24.0 + n * slot + 12.0;

        txt(
            f,
            &self.title_tx,
            Point::new(16.0, 16.0),
            t.text,
            12.5,
            theme::SANS_SEMIBOLD,
            A::Left,
        );
        txt(
            f,
            &self.title_rx,
            Point::new(16.0, 16.0 + row_h),
            t.text,
            12.5,
            theme::SANS_SEMIBOLD,
            A::Left,
        );
        f.stroke(
            &Path::line(
                Point::new(16.0, 4.0 + row_h),
                Point::new(bounds.width - 16.0, 4.0 + row_h),
            ),
            stroke(t.border, 1.0),
        );

        let arrow = |f: &mut S, a: Point, b: Point, c: Color| {
            f.stroke(&Path::line(a, b), stroke(c, 1.6));
            let dir = if b.x >= a.x { 1.0 } else { -1.0 };
            let head = Path::new(|p| {
                p.move_to(b);
                p.line_to(Point::new(b.x - 7.0 * dir, b.y - 4.0));
                p.line_to(Point::new(b.x - 7.0 * dir, b.y + 4.0));
                p.close();
            });
            f.fill(&head, c);
        };

        let draw_row = |f: &mut S, blocks: &[Block], y: f32, rtl: bool| -> Vec<Point> {
            let mut centers = Vec::new();
            let k = blocks.len();
            for (i, b) in blocks.iter().enumerate() {
                // Da destra a sinistra per il ricevitore: l'antenna sta sotto il canale.
                let pos = if rtl { k - 1 - i } else { i };
                let cx =
                    x0 + pos as f32 * slot + (n - k as f32) * slot * if rtl { 1.0 } else { 0.0 };
                let c = Point::new(cx, y);
                centers.push(c);
                draw_block(f, b, c, box_w, box_h, theme);
            }
            // Le frecce tra i blocchi con i livelli.
            for i in 0..k.saturating_sub(1) {
                let (a, b) = (centers[i], centers[i + 1]);
                let dir = if b.x > a.x { 1.0 } else { -1.0 };
                let pa = Point::new(a.x + dir * (box_w / 2.0 + 4.0), y);
                let pb = Point::new(b.x - dir * (box_w / 2.0 + 4.0), y);
                arrow(f, pa, pb, t.ink);
                if let Some(l) = blocks[i].level {
                    let mid = Point::new((pa.x + pb.x) / 2.0, y - 11.0);
                    txt(
                        f,
                        &level_text(l),
                        mid,
                        t.accent,
                        10.5,
                        theme::MONO,
                        A::Center,
                    );
                }
            }
            centers
        };
        let ctx = draw_row(f, &self.tx, y_tx, false);
        let crx = draw_row(f, &self.rx, y_rx, true);

        // Il canale: dall'antenna di A a quella di B.
        if let (Some(a), Some(b)) = (ctx.last(), crx.first()) {
            let top = Point::new(a.x + box_w / 2.0 + 6.0, a.y);
            let corner_x = x_chan.max(top.x + 30.0);
            let c = ink(theme, Color::from_rgb(0.96, 0.62, 0.23));
            let path = Path::new(|p| {
                p.move_to(top);
                p.line_to(Point::new(corner_x, a.y));
                p.line_to(Point::new(corner_x, b.y));
                p.line_to(Point::new(b.x + box_w / 2.0 + 6.0, b.y));
            });
            f.stroke(&path, dashed(c, 1.8));
            let head = Path::new(|p| {
                let e = Point::new(b.x + box_w / 2.0 + 6.0, b.y);
                p.move_to(e);
                p.line_to(Point::new(e.x + 8.0, e.y - 4.5));
                p.line_to(Point::new(e.x + 8.0, e.y + 4.5));
                p.close();
            });
            f.fill(&head, c);
            // Onde radio.
            for k in 0..3 {
                let r = 8.0 + 6.0 * k as f32;
                let arc = Path::new(|p| {
                    p.arc(canvas::path::Arc {
                        center: Point::new(corner_x, a.y + 36.0),
                        radius: r,
                        start_angle: iced::Radians(-2.4),
                        end_angle: iced::Radians(-0.74),
                    });
                });
                f.stroke(
                    &arc,
                    stroke(
                        Color {
                            a: 0.8 - 0.2 * k as f32,
                            ..c
                        },
                        1.4,
                    ),
                );
            }
            if let Some(l) = self.tx.last().and_then(|b| b.level) {
                txt(
                    f,
                    &format!("EIRP {}", level_text(l)),
                    Point::new(corner_x + 8.0, a.y),
                    t.accent,
                    10.5,
                    theme::MONO,
                    A::Left,
                );
            }
            // Sotto le onde e lontano dal titolo del nodo B.
            let mut y = a.y + 54.0;
            for line in &self.channel {
                txt(
                    f,
                    line,
                    Point::new(corner_x + 8.0, y),
                    c,
                    11.0,
                    theme::SANS_MEDIUM,
                    A::Left,
                );
                y += 15.0;
            }
        }
    }
}

fn draw_block<S: Surface>(f: &mut S, b: &Block, c: Point, w: f32, h: f32, theme: &Theme) {
    let t = theme::tokens(theme);
    let col = ink(theme, b.color);
    let tl = Point::new(c.x - w / 2.0, c.y - h / 2.0);
    f.fill(
        &Path::rounded_rectangle(tl, Size::new(w, h), 6.0.into()),
        theme::with_alpha(b.color, 0.12),
    );
    f.stroke(
        &Path::rounded_rectangle(tl, Size::new(w, h), 6.0.into()),
        stroke(col, 1.5),
    );
    let s = stroke(col, 1.6);
    match b.symbol {
        Symbol::Amplifier => {
            let tri = Path::new(|p| {
                p.move_to(Point::new(c.x - 13.0, c.y - 14.0));
                p.line_to(Point::new(c.x + 15.0, c.y));
                p.line_to(Point::new(c.x - 13.0, c.y + 14.0));
                p.close();
            });
            f.stroke(&tri, s);
        }
        Symbol::Filter => {
            // Il simbolo del passa-banda: tre onde, quelle estreme barrate.
            for k in -1..=1 {
                let yy = c.y + k as f32 * 9.0;
                let wave = Path::new(|p| {
                    for i in 0..=12 {
                        let u = i as f32 / 12.0;
                        let pt = Point::new(
                            c.x - 12.0 + 24.0 * u,
                            yy - 3.0 * (u * std::f32::consts::TAU).sin(),
                        );
                        if i == 0 {
                            p.move_to(pt);
                        } else {
                            p.line_to(pt);
                        }
                    }
                });
                f.stroke(&wave, s);
                if k != 0 {
                    f.stroke(
                        &Path::line(
                            Point::new(c.x - 3.0, yy + 5.0),
                            Point::new(c.x + 3.0, yy - 5.0),
                        ),
                        s,
                    );
                }
            }
        }
        Symbol::Antenna => {
            f.stroke(
                &Path::line(Point::new(c.x, c.y + 15.0), Point::new(c.x, c.y - 12.0)),
                s,
            );
            let v = Path::new(|p| {
                p.move_to(Point::new(c.x - 11.0, c.y - 16.0));
                p.line_to(Point::new(c.x, c.y - 2.0));
                p.line_to(Point::new(c.x + 11.0, c.y - 16.0));
            });
            f.stroke(&v, s);
        }
        Symbol::Radio => {
            let r = Rectangle {
                x: c.x - 14.0,
                y: c.y - 12.0,
                width: 28.0,
                height: 24.0,
            };
            f.stroke(&Path::rectangle(Point::new(r.x, r.y), r.size()), s);
            for i in 0..3 {
                let x = r.x + 6.0 + 8.0 * i as f32;
                f.stroke(&Path::line(Point::new(x, r.y - 4.0), Point::new(x, r.y)), s);
                f.stroke(
                    &Path::line(
                        Point::new(x, r.y + r.height),
                        Point::new(x, r.y + r.height + 4.0),
                    ),
                    s,
                );
            }
            txt(f, "RF", c, col, 10.0, theme::SANS_SEMIBOLD, A::Center);
        }
    }
    let below = c.y + h / 2.0 + 12.0;
    txt(
        f,
        &b.role,
        Point::new(c.x, below),
        t.text_2,
        10.5,
        theme::SANS_MEDIUM,
        A::Center,
    );
    txt(
        f,
        &short(&b.part, 22),
        Point::new(c.x, below + 15.0),
        t.text,
        11.0,
        theme::SANS_SEMIBOLD,
        A::Center,
    );
    for (i, l) in b.detail.lines().enumerate() {
        txt(
            f,
            &short(l, 24),
            Point::new(c.x, below + 30.0 + 13.5 * i as f32),
            t.text_3,
            10.0,
            theme::MONO,
            A::Center,
        );
    }
}

/// Accorcia un testo lungo con i puntini.
pub fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n - 1).collect();
        t.push('…');
        t
    }
}

impl canvas::Program<Message> for BlockDiagram {
    type State = ();

    fn draw(
        &self,
        state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

crate::paintable!(BlockDiagram, ());

// ======================================================================================
// Diagramma dei livelli
// ======================================================================================

/// Un punto della catena con il livello del segnale e (in ricezione) del rumore.
pub struct Step {
    pub label: String,
    pub signal: f64,
    pub noise: Option<f64>,
    /// Il primo punto del ricevitore: il salto prima è il percorso.
    pub rx_start: bool,
}

/// Il diagramma dei livelli: come cambia la potenza dal chip che trasmette a quello che
/// riceve, con il rumore e la sensibilità.
pub struct Levels {
    pub steps: Vec<Step>,
    pub sensitivity: f64,
    pub fade: f64,
    pub path_loss: f64,
    /// Guadagno dell'antenna di B, compreso nel salto disegnato.
    pub rx_gain: f64,
    pub header: String,
}

impl Levels {
    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        f.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_c = theme::SCREEN_TEXT;
        let muted = Color { a: 0.65, ..text_c };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.1);
        let sig_c = theme::CHANNELS[0];
        let noise_c = Color::from_rgb(0.58, 0.64, 0.72);
        let sens_c = Color::from_rgb(0.97, 0.45, 0.45);
        let fade_c = Color::from_rgb(0.96, 0.62, 0.23);
        let plot = Rectangle {
            x: 70.0,
            y: 40.0,
            width: (bounds.width - 70.0 - 30.0).max(10.0),
            height: (bounds.height - 40.0 - 64.0).max(10.0),
        };
        let mut lo = self.sensitivity - 15.0;
        let mut hi = f64::MIN;
        for s in &self.steps {
            hi = hi.max(s.signal);
            lo = lo.min(s.signal);
            if let Some(nz) = s.noise {
                lo = lo.min(nz);
            }
        }
        let step = nice_step(hi - lo, 8.0);
        let y0 = (lo / step).floor() * step - step * 0.5;
        let y1 = (hi / step).ceil() * step + step * 0.5;
        let k = self.steps.len().max(2);
        let sx = |i: usize| plot.x + plot.width * (i as f32 + 0.5) / k as f32;
        let sy = |v: f64| plot.y + plot.height - ((v - y0) / (y1 - y0)) as f32 * plot.height;

        let mut v = (y0 / step).ceil() * step;
        while v <= y1 {
            let y = sy(v);
            f.stroke(
                &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                stroke(grid, 1.0),
            );
            txt(
                f,
                &format!("{} dBm", crate::power::num(v, 0)),
                Point::new(plot.x - 6.0, y),
                muted,
                11.0,
                theme::MONO,
                A::Right,
            );
            v += step;
        }

        // Zona del ricevitore e sensibilità con il margine di evanescenza: dopo ogni
        // blocco la sensibilità si sposta del guadagno accumulato, come il segnale.
        if let Some(r) = self.steps.iter().position(|s| s.rx_start) {
            let xa = sx(r) - plot.width / k as f32 * 0.45;
            f.fill_rectangle(
                Point::new(xa, plot.y),
                Size::new(plot.x + plot.width - xa, plot.height),
                Color::from_rgba(0.35, 0.6, 1.0, 0.05),
            );
            let p0 = self.steps[r].signal;
            let sens: Vec<(f32, f64)> = self.steps[r..]
                .iter()
                .enumerate()
                .map(|(i, s)| (sx(r + i), self.sensitivity + (s.signal - p0)))
                .collect();
            let band = Path::new(|p| {
                for (i, (x, v)) in sens.iter().enumerate() {
                    let pt = Point::new(*x, sy(v + self.fade));
                    if i == 0 {
                        p.move_to(pt);
                    } else {
                        p.line_to(pt);
                    }
                }
                for (x, v) in sens.iter().rev() {
                    p.line_to(Point::new(*x, sy(*v)));
                }
                p.close();
            });
            f.fill(&band, Color { a: 0.2, ..fade_c });
            let line = Path::new(|p| {
                for (i, (x, v)) in sens.iter().enumerate() {
                    let pt = Point::new(*x, sy(*v));
                    if i == 0 {
                        p.move_to(pt);
                    } else {
                        p.line_to(pt);
                    }
                }
            });
            f.stroke(&line, dashed(sens_c, 1.5));
            if let Some((x, v)) = sens.last() {
                txt(
                    f,
                    &format!(
                        "sensibilità (all'antenna {} dBm)",
                        electron_guide::signed(self.sensitivity, 1)
                    ),
                    Point::new(*x + 10.0, sy(*v) + 11.0),
                    sens_c,
                    11.0,
                    theme::SANS_MEDIUM,
                    A::Right,
                );
                txt(
                    f,
                    &format!("+ evanescenza {} dB", crate::power::num(self.fade, 1)),
                    Point::new(*x + 10.0, sy(v + self.fade) + 12.0),
                    fade_c,
                    10.5,
                    theme::SANS_MEDIUM,
                    A::Right,
                );
            }
            // Il margine all'antenna di B.
            let s = &self.steps[r];
            let x = sx(r) - 10.0;
            let yf = sy(self.sensitivity + self.fade);
            let (ya, yb) = (sy(s.signal), yf);
            let ok = s.signal >= self.sensitivity + self.fade;
            let mc = if ok {
                Color::from_rgb(0.29, 0.87, 0.5)
            } else {
                sens_c
            };
            f.stroke(
                &Path::line(Point::new(x, ya), Point::new(x, yb)),
                stroke(mc, 1.6),
            );
            for yy in [ya, yb] {
                f.stroke(
                    &Path::line(Point::new(x - 4.0, yy), Point::new(x + 4.0, yy)),
                    stroke(mc, 1.6),
                );
            }
            txt(
                f,
                &format!(
                    "margine {} dB",
                    electron_guide::signed(s.signal - self.sensitivity - self.fade, 1)
                ),
                Point::new(x - 7.0, (ya + yb) / 2.0),
                mc,
                11.0,
                theme::SANS_SEMIBOLD,
                A::Right,
            );
        }

        // Il rumore.
        let noise: Vec<Point> = self
            .steps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.noise.map(|n| Point::new(sx(i), sy(n))))
            .collect();
        if noise.len() > 1 {
            let path = Path::new(|p| {
                p.move_to(noise[0]);
                for q in &noise[1..] {
                    p.line_to(*q);
                }
            });
            f.stroke(&path, dashed(noise_c, 1.6));
            if let Some(last) = noise.last() {
                txt(
                    f,
                    "rumore",
                    Point::new(last.x + 8.0, last.y),
                    noise_c,
                    10.5,
                    theme::SANS_MEDIUM,
                    A::Left,
                );
            }
        }

        // Il segnale: a gradini.
        let pts: Vec<Point> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| Point::new(sx(i), sy(s.signal)))
            .collect();
        for (i, w) in pts.windows(2).enumerate() {
            let jump = self.steps[i + 1].rx_start;
            f.stroke(
                &Path::line(w[0], w[1]),
                if jump {
                    dashed(Color { a: 0.8, ..fade_c }, 1.8)
                } else {
                    stroke(sig_c, 2.4)
                },
            );
            if jump {
                let mid = Point::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0);
                txt(
                    f,
                    &format!(
                        "percorso −{} dB, antenna B {} dBi",
                        crate::power::num(self.path_loss, 1),
                        electron_guide::signed(self.rx_gain, 1)
                    ),
                    Point::new(mid.x + 6.0, mid.y),
                    fade_c,
                    11.0,
                    theme::SANS_SEMIBOLD,
                    A::Left,
                );
            }
        }
        for (i, p) in pts.iter().enumerate() {
            f.fill(&Path::circle(*p, 4.0), sig_c);
            txt(
                f,
                &electron_guide::signed(self.steps[i].signal, 1),
                Point::new(p.x, p.y - 12.0),
                sig_c,
                10.5,
                theme::MONO,
                A::Center,
            );
            let lbl = short(&self.steps[i].label, 16);
            txt(
                f,
                &lbl,
                Point::new(
                    p.x,
                    plot.y + plot.height + 16.0 + if i % 2 == 1 { 14.0 } else { 0.0 },
                ),
                muted,
                10.5,
                theme::SANS,
                A::Center,
            );
        }
        txt(
            f,
            &crate::dsp::fit(&self.header, bounds.width - 20.0),
            Point::new(12.0, 14.0),
            Color { a: 0.9, ..text_c },
            12.0,
            theme::MONO,
            A::Left,
        );
    }
}

impl canvas::Program<Message> for Levels {
    type State = ();

    fn draw(
        &self,
        state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

crate::paintable!(Levels, ());

// ======================================================================================
// Schizzo del percorso
// ======================================================================================

/// Lo schizzo del collegamento: i due nodi con le antenne alla loro altezza, la distanza,
/// i muri o la zona di Fresnel.
pub struct Sketch {
    pub ht: f64,
    pub hr: f64,
    pub distance: String,
    pub walls: u32,
    pub indoor: bool,
    /// Raggio della prima zona di Fresnel a metà (m), per gli esterni.
    pub fresnel: Option<f64>,
    pub d_m: f64,
    pub env: String,
    pub a_label: String,
    pub b_label: String,
}

impl Sketch {
    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let t = theme::tokens(theme);
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        let ground = bounds.height - 34.0;
        let xa = 70.0;
        let xb = bounds.width - 70.0;
        let hmax = self.ht.max(self.hr).max(0.5);
        // Le altezze in scala, con un minimo perché si vedano.
        let scale = ((ground - 70.0) / hmax as f32).min(40.0);
        let ya = ground - (self.ht as f32 * scale).max(18.0);
        let yb = ground - (self.hr as f32 * scale).max(18.0);
        let earth = ink(theme, Color::from_rgb(0.55, 0.45, 0.32));
        f.stroke(
            &Path::line(
                Point::new(20.0, ground),
                Point::new(bounds.width - 20.0, ground),
            ),
            stroke(earth, 2.0),
        );
        for i in 0..((bounds.width - 40.0) / 14.0) as i32 {
            let x = 24.0 + i as f32 * 14.0;
            f.stroke(
                &Path::line(
                    Point::new(x, ground + 1.0),
                    Point::new(x - 6.0, ground + 7.0),
                ),
                stroke(Color { a: 0.5, ..earth }, 1.0),
            );
        }
        let accent = t.accent;
        let mast = |f: &mut S, x: f32, y: f32, label: &str, h: f64| {
            f.stroke(
                &Path::line(Point::new(x, ground), Point::new(x, y)),
                stroke(t.ink, 2.0),
            );
            let v = Path::new(|p| {
                p.move_to(Point::new(x - 10.0, y - 12.0));
                p.line_to(Point::new(x, y));
                p.line_to(Point::new(x + 10.0, y - 12.0));
            });
            f.stroke(&v, stroke(t.ink, 2.0));
            txt(
                f,
                label,
                Point::new(x, y - 24.0),
                t.text,
                12.0,
                theme::SANS_SEMIBOLD,
                A::Center,
            );
            txt(
                f,
                &format!("{} m", crate::power::num(h, 1)),
                Point::new(x + 8.0, (y + ground) / 2.0),
                t.text_3,
                10.5,
                theme::MONO,
                A::Left,
            );
        };
        mast(f, xa, ya, &self.a_label, self.ht);
        mast(f, xb, yb, &self.b_label, self.hr);

        // Muri.
        if self.indoor && self.walls > 0 {
            let n = self.walls.min(8);
            for i in 0..n {
                let x = xa + (xb - xa) * (i as f32 + 1.0) / (n as f32 + 1.0);
                f.fill_rectangle(
                    Point::new(x - 5.0, ground - 120.0_f32.min(ground - 40.0)),
                    Size::new(10.0, 120.0_f32.min(ground - 40.0)),
                    theme::with_alpha(ink(theme, Color::from_rgb(0.8, 0.45, 0.35)), 0.55),
                );
            }
        }
        // Ellissoide di Fresnel (in scala verticale propria, solo indicativo).
        if let Some(r1) = self.fresnel {
            let mid = Point::new((xa + xb) / 2.0, (ya + yb) / 2.0);
            let half_w = (xb - xa) / 2.0;
            let rpx = (r1 as f32 * scale).clamp(6.0, (mid.y - 30.0).max(8.0));
            let ell = Path::new(|p| {
                for i in 0..=60 {
                    let u = i as f32 / 60.0 * std::f32::consts::TAU;
                    let pt = Point::new(
                        mid.x + half_w * u.cos(),
                        mid.y + (yb - ya) / 2.0 * u.cos() + rpx * u.sin(),
                    );
                    if i == 0 {
                        p.move_to(pt);
                    } else {
                        p.line_to(pt);
                    }
                }
            });
            f.fill(&ell, theme::with_alpha(accent, 0.08));
            f.stroke(&ell, dashed(theme::with_alpha(accent, 0.6), 1.2));
            txt(
                f,
                &format!(
                    "1ª zona di Fresnel: r₁ = {} m a metà",
                    crate::power::num(r1, 1)
                ),
                Point::new(mid.x, mid.y - rpx - 10.0),
                accent,
                11.0,
                theme::SANS_MEDIUM,
                A::Center,
            );
        }
        // Raggio diretto.
        f.stroke(
            &Path::line(Point::new(xa, ya), Point::new(xb, yb)),
            stroke(theme::with_alpha(accent, 0.9), 1.6),
        );
        // Distanza.
        let yd = ground + 20.0;
        f.stroke(
            &Path::line(Point::new(xa, yd), Point::new(xb, yd)),
            stroke(t.text_3, 1.0),
        );
        for x in [xa, xb] {
            f.stroke(
                &Path::line(Point::new(x, yd - 4.0), Point::new(x, yd + 4.0)),
                stroke(t.text_3, 1.0),
            );
        }
        let lbl = format!("{} · {}", self.distance, self.env);
        let w = lbl.chars().count() as f32 * 6.6 + 16.0;
        f.fill_rectangle(
            Point::new((xa + xb) / 2.0 - w / 2.0, yd - 8.0),
            Size::new(w, 16.0),
            t.canvas,
        );
        txt(
            f,
            &lbl,
            Point::new((xa + xb) / 2.0, yd),
            t.text_2,
            11.0,
            theme::SANS_MEDIUM,
            A::Center,
        );
        let _ = self.d_m;
    }
}

impl canvas::Program<Message> for Sketch {
    type State = ();

    fn draw(
        &self,
        state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

crate::paintable!(Sketch, ());

// ======================================================================================
// Costellazione
// ======================================================================================

/// La costellazione di una modulazione: i punti ideali, le soglie di decisione e la
/// nuvola dei simboli ricevuti con il rumore del collegamento.
pub struct Constellation {
    /// I punti ideali, con energia media 1.
    pub points: Vec<(f64, f64)>,
    /// I simboli ricevuti (punto ideale più rumore) e se sono stati decisi giusti.
    pub received: Vec<(f64, f64, bool)>,
    pub header: String,
    /// Le etichette degli assi (I e Q, o i due toni della FSK).
    pub axes: (String, String),
    /// Una riga di riepilogo in basso (Es/N0, simboli sbagliati).
    pub footer: String,
    /// Se le soglie di decisione sono a griglia (QAM, ASK) invece che a settori (PSK).
    pub grid: bool,
}

/// I punti ideali, se le soglie sono a griglia e se gli assi sono i due toni della FSK.
type Ideal = (Vec<(f64, f64)>, bool, bool);

/// Un generatore pseudocasuale fisso (xorshift), perché la nuvola non tremi a ogni
/// ridisegno.
struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Una coppia gaussiana (Box–Muller).
    fn gauss(&mut self) -> (f64, f64) {
        let (u, v) = (self.uniform(), self.uniform());
        let r = (-2.0 * u.ln()).sqrt();
        let a = std::f64::consts::TAU * v;
        (r * a.cos(), r * a.sin())
    }
}

impl Constellation {
    /// I punti ideali di una modulazione, con energia media per simbolo 1. `None` per
    /// le modulazioni che non stanno su un piano (M segnali ortogonali con M > 2).
    pub fn ideal(d: electron_rf::modulation::Digital) -> Option<Ideal> {
        use electron_rf::modulation::Digital as D;
        // (punti, griglia, assi FSK)
        let psk = |m: u32| -> Vec<(f64, f64)> {
            let off = if m == 4 {
                std::f64::consts::FRAC_PI_4
            } else {
                0.0
            };
            (0..m)
                .map(|k| {
                    let a = off + std::f64::consts::TAU * k as f64 / m as f64;
                    (a.cos(), a.sin())
                })
                .collect()
        };
        let qam = |m: u32| -> Vec<(f64, f64)> {
            let n = (m as f64).sqrt().round() as i32;
            let mut v = Vec::new();
            for i in 0..n {
                for q in 0..n {
                    v.push(((2 * i - n + 1) as f64, (2 * q - n + 1) as f64));
                }
            }
            let e = v.iter().map(|p| p.0 * p.0 + p.1 * p.1).sum::<f64>() / v.len() as f64;
            v.into_iter()
                .map(|p| (p.0 / e.sqrt(), p.1 / e.sqrt()))
                .collect()
        };
        Some(match d {
            D::Bpsk | D::Dbpsk | D::Ofdm(2) => (vec![(-1.0, 0.0), (1.0, 0.0)], true, false),
            D::Qpsk | D::Ofdm(4) => (psk(4), true, false),
            D::Psk(m) => (psk(m), false, false),
            D::Qam(m) | D::Ofdm(m) => (qam(m), true, false),
            // OOK: spento e acceso, con energia media 1.
            D::Ook => (vec![(0.0, 0.0), (2f64.sqrt(), 0.0)], true, false),
            // FSK: due segnali ortogonali, uno per asse.
            D::Fsk | D::Gfsk => (vec![(1.0, 0.0), (0.0, 1.0)], false, true),
            D::Orthogonal(_) => return None,
        })
    }

    /// La costellazione con il rumore di un collegamento a `es_n0_db` (Es/N0 in dB).
    pub fn new(d: electron_rf::modulation::Digital, es_n0_db: f64, header: String) -> Option<Self> {
        let (points, grid, fsk) = Self::ideal(d)?;
        let es_n0 = 10f64.powf(es_n0_db / 10.0);
        // Energia media 1: N0 = 1/(Es/N0), σ² = N0/2 per dimensione.
        let sigma = (0.5 / es_n0).sqrt();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let n = 2400;
        let mut received = Vec::with_capacity(n);
        let mut wrong = 0;
        for k in 0..n {
            let i = k % points.len();
            let (gx, gy) = rng.gauss();
            let p = (points[i].0 + sigma * gx, points[i].1 + sigma * gy);
            let best = points
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    let da = (a.1 .0 - p.0).powi(2) + (a.1 .1 - p.1).powi(2);
                    let db = (b.1 .0 - p.0).powi(2) + (b.1 .1 - p.1).powi(2);
                    da.total_cmp(&db)
                })
                .map(|(j, _)| j)
                .unwrap_or(i);
            let ok = best == i;
            if !ok {
                wrong += 1;
            }
            received.push((p.0, p.1, ok));
        }
        let footer = format!(
            "Es/N0 = {} dB · {} simboli su {} decisi sbagliati prima della correzione d'errore",
            crate::power::num(es_n0_db, 1),
            wrong,
            n
        );
        let axes = if fsk {
            ("tono 1".to_string(), "tono 2".to_string())
        } else {
            ("I (in fase)".to_string(), "Q (in quadratura)".to_string())
        };
        Some(Constellation {
            points,
            received,
            header,
            axes,
            footer,
            grid,
        })
    }

    pub fn paint<S: Surface>(
        &self,
        f: &mut S,
        _state: &(),
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        f.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let top = 34.0;
        let bottom = 30.0;
        let side = (bounds.height - top - bottom)
            .min(bounds.width - 40.0)
            .max(50.0);
        let cx = bounds.width / 2.0;
        let cy = top + side / 2.0;
        let extent = self
            .points
            .iter()
            .map(|p| p.0.abs().max(p.1.abs()))
            .fold(0.0, f64::max)
            .max(0.5)
            * 1.45;
        let k = side as f64 / 2.0 / extent;
        let at = |x: f64, y: f64| Point::new(cx + (x * k) as f32, cy - (y * k) as f32);
        let grid_c = Color::from_rgba(1.0, 1.0, 1.0, 0.07);
        let axis_c = Color::from_rgba(1.0, 1.0, 1.0, 0.3);
        // Riquadro e assi.
        f.stroke(
            &Path::rectangle(
                Point::new(cx - side / 2.0, cy - side / 2.0),
                Size::new(side, side),
            ),
            stroke(grid_c, 1.0),
        );
        f.stroke(
            &Path::line(at(-extent, 0.0), at(extent, 0.0)),
            stroke(axis_c, 1.0),
        );
        f.stroke(
            &Path::line(at(0.0, -extent), at(0.0, extent)),
            stroke(axis_c, 1.0),
        );
        // Soglie di decisione: a metà tra i punti vicini (griglia) o tra i settori (PSK).
        let soglia = Color::from_rgba(0.98, 0.75, 0.2, 0.35);
        if self.grid {
            let mut xs: Vec<f64> = self.points.iter().map(|p| p.0).collect();
            let mut ys: Vec<f64> = self.points.iter().map(|p| p.1).collect();
            for v in [&mut xs, &mut ys] {
                v.sort_by(f64::total_cmp);
                v.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            }
            for w in xs.windows(2) {
                let x = (w[0] + w[1]) / 2.0;
                f.stroke(
                    &Path::line(at(x, -extent), at(x, extent)),
                    dashed(soglia, 1.0),
                );
            }
            for w in ys.windows(2) {
                let y = (w[0] + w[1]) / 2.0;
                f.stroke(
                    &Path::line(at(-extent, y), at(extent, y)),
                    dashed(soglia, 1.0),
                );
            }
        } else {
            let n = self.points.len();
            for j in 0..n {
                let (a, b) = (self.points[j], self.points[(j + 1) % n]);
                let ang = ((a.1 + b.1) / 2.0).atan2((a.0 + b.0) / 2.0);
                if n == 2 {
                    // FSK: la soglia è la bisettrice.
                    f.stroke(
                        &Path::line(at(-extent, -extent), at(extent, extent)),
                        dashed(soglia, 1.0),
                    );
                    break;
                }
                f.stroke(
                    &Path::line(
                        at(0.0, 0.0),
                        at(extent * 1.5 * ang.cos(), extent * 1.5 * ang.sin()),
                    ),
                    dashed(soglia, 1.0),
                );
            }
        }
        // La nuvola dei simboli ricevuti.
        let ok_c = Color::from_rgba(0.36, 0.62, 1.0, 0.35);
        let bad_c = Color::from_rgba(0.97, 0.45, 0.45, 0.8);
        let half = (extent * 1.02) as f32;
        for &(x, y, ok) in &self.received {
            if x.abs() as f32 > half || y.abs() as f32 > half {
                continue;
            }
            f.fill_rectangle(
                at(x, y) - iced::Vector::new(1.0, 1.0),
                Size::new(2.2, 2.2),
                if ok { ok_c } else { bad_c },
            );
        }
        // I punti ideali.
        for &(x, y) in &self.points {
            f.fill(&Path::circle(at(x, y), 4.0), Color::WHITE);
            f.stroke(&Path::circle(at(x, y), 4.0), stroke(theme::SCREEN_BG, 1.0));
        }
        let text_c = theme::SCREEN_TEXT;
        txt(
            f,
            &self.header,
            Point::new(14.0, 16.0),
            text_c,
            12.0,
            theme::SANS_MEDIUM,
            A::Left,
        );
        txt(
            f,
            &self.axes.0,
            Point::new(cx + side / 2.0 - 4.0, cy - 10.0),
            Color { a: 0.7, ..text_c },
            10.5,
            theme::MONO,
            A::Right,
        );
        txt(
            f,
            &self.axes.1,
            Point::new(cx + 6.0, cy - side / 2.0 + 10.0),
            Color { a: 0.7, ..text_c },
            10.5,
            theme::MONO,
            A::Left,
        );
        txt(
            f,
            &self.footer,
            Point::new(cx, bounds.height - 14.0),
            Color { a: 0.85, ..text_c },
            11.0,
            theme::SANS,
            A::Center,
        );
        let _ = ink(theme, text_c);
    }
}

impl canvas::Program<Message> for Constellation {
    type State = ();

    fn draw(
        &self,
        state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

crate::paintable!(Constellation, ());
