//! Il disegno dei segmenti ladder in millimetri, con `electron-doc`: lo stesso disegno va
//! sullo schermo (con la corrente colorata durante la simulazione) e nel PDF.

use electron_doc::{AlignX, AlignY, Color, Drawing, Item, Path, Point, Rect, Stroke, Text, Weight};

use crate::addr::Addr;
use crate::ladder::{Contact, Net, Output, Program, Rung};
use crate::sim::{ContactFlow, Plc};

pub const INK: Color = Color::rgb(0.08, 0.09, 0.11);
pub const MUTED: Color = Color::rgb(0.40, 0.43, 0.48);
pub const LIVE: Color = Color::rgb(0.09, 0.62, 0.30);
pub const WARN: Color = Color::rgb(0.80, 0.16, 0.12);
pub const SELECT: Color = Color::rgba(0.15, 0.39, 0.92, 0.14);

/// Larghezza di una casella della rete e altezza di una riga, mm.
pub const CW: f32 = 26.0;
pub const RH: f32 = 16.0;
/// La rotaia di sinistra e l'inizio della rete.
const RAIL: f32 = 6.0;
const NET_X: f32 = 12.0;
/// Lo spazio per le uscite a destra.
const OUT_W: f32 = 42.0;
const BLOCK_H: f32 = 30.0;
const HEADER: f32 = 9.0;
const GAP: f32 = 3.0;
const WIRE: f32 = 0.35;
/// Larghezza minima del disegno.
pub const MIN_WIDTH: f32 = 240.0;

/// Una zona cliccabile del disegno.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub rung: usize,
    pub part: Part,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Contact(usize),
    Output(usize),
    Rung,
}

/// Il tempo dei temporizzatori: "5 s", "100 ms", "2,3 s".
pub fn time(ms: u32) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else if ms % 1000 == 0 {
        format!("{} s", ms / 1000)
    } else {
        format!("{:.1} s", ms as f64 / 1000.0).replace('.', ",")
    }
}

/// Larghezza (caselle) e altezza (righe) di una rete.
pub fn size(n: &Net) -> (usize, usize) {
    match n {
        Net::Contact(..) => (1, 1),
        Net::Series(v) => v
            .iter()
            .map(size)
            .fold((0, 1), |(w, h), (a, b)| (w + a, h.max(b))),
        Net::Parallel(v) => v
            .iter()
            .map(size)
            .fold((1, 0), |(w, h), (a, b)| (w.max(a), h + b)),
    }
}

fn out_h(o: &Output) -> f32 {
    if o.is_block() {
        BLOCK_H
    } else {
        RH
    }
}

/// L'altezza di un segmento, intestazione compresa.
pub fn rung_height(r: &Rung) -> f32 {
    let (_, h) = size(&r.net);
    let outs: f32 = r.outputs.iter().map(out_h).sum();
    HEADER + (h as f32 * RH).max(outs) + GAP
}

/// La larghezza comune a tutti i segmenti del programma.
pub fn width(p: &Program) -> f32 {
    let w = p.rungs.iter().map(|r| size(&r.net).0).max().unwrap_or(1);
    (NET_X + w as f32 * CW + 14.0 + OUT_W + RAIL).max(MIN_WIDTH)
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n - 1).collect();
        format!("{}…", t.trim_end())
    }
}

struct Ctx<'a> {
    d: Drawing,
    /// I fili: (da, a, sotto tensione). Quelli sotto tensione si disegnano sopra.
    wires: Vec<(Point, Point, bool)>,
    prog: &'a Program,
    flow: Option<&'a [ContactFlow]>,
    plc: Option<&'a Plc>,
    rung: usize,
    k: usize,
    hits: Vec<Hit>,
    selected: Option<Part>,
}

impl Ctx<'_> {
    fn sim(&self) -> bool {
        self.plc.is_some()
    }

    fn wire(&mut self, a: Point, b: Point, live: bool) {
        let live = live && self.sim();
        self.wires.push((a, b, live));
    }

    fn line(&mut self, a: Point, b: Point, c: Color, w: f32) {
        self.d.line(a, b, Stroke::new(c, w).round());
    }

    fn text(
        &mut self,
        s: impl Into<String>,
        at: Point,
        size: f32,
        c: Color,
        x: AlignX,
        bold: bool,
    ) {
        self.d.text(
            Text::new(s, at, size)
                .color(c)
                .weight(if bold {
                    Weight::SemiBold
                } else {
                    Weight::Regular
                })
                .align(x, AlignY::Center),
        );
    }

    fn labels(&mut self, a: Addr, cx: f32, cy: f32, above: f32, below: f32) {
        self.text(
            a.to_string(),
            Point::new(cx, cy - above),
            2.6,
            INK,
            AlignX::Center,
            true,
        );
        if let Some(s) = self.prog.symbol(a) {
            let name = short(&s.name, 16);
            self.text(
                name,
                Point::new(cx, cy + below),
                2.3,
                MUTED,
                AlignX::Center,
                false,
            );
        }
    }

    fn hit(&mut self, part: Part, rect: Rect) {
        if self.selected == Some(part) {
            self.d.fill_rect(rect, SELECT);
        }
        self.hits.push(Hit {
            rung: self.rung,
            part,
            rect,
        });
    }

    /// Un contatto nella casella con l'angolo in (x, y).
    #[allow(clippy::too_many_arguments)]
    fn contact(&mut self, kind: Contact, a: Addr, x: f32, y: f32, fed: bool, closed: bool) {
        let k = self.k;
        self.hit(
            Part::Contact(k),
            Rect::new(x + 1.0, y + 0.5, CW - 2.0, RH - 1.0),
        );
        let cy = y + RH / 2.0;
        let cx = x + CW / 2.0;
        let (b1, b2) = (cx - 2.2, cx + 2.2);
        let on = self.sim() && closed;
        if on {
            self.d
                .fill_rect(Rect::new(b1, cy - 2.6, b2 - b1, 5.2), LIVE.with_alpha(0.22));
        }
        self.wire(Point::new(x, cy), Point::new(b1, cy), fed);
        self.wire(Point::new(b2, cy), Point::new(x + CW, cy), fed && closed);
        let bar = if on { LIVE } else { INK };
        self.line(Point::new(b1, cy - 2.6), Point::new(b1, cy + 2.6), bar, 0.5);
        self.line(Point::new(b2, cy - 2.6), Point::new(b2, cy + 2.6), bar, 0.5);
        match kind {
            Contact::No => {}
            Contact::Nc => self.line(
                Point::new(b1 - 1.0, cy + 3.0),
                Point::new(b2 + 1.0, cy - 3.0),
                bar,
                0.35,
            ),
            Contact::Rising => self.text("P", Point::new(cx, cy), 2.4, bar, AlignX::Center, true),
            Contact::Falling => self.text("N", Point::new(cx, cy), 2.4, bar, AlignX::Center, true),
        }
        self.labels(a, cx, cy, 5.0, 5.2);
    }

    /// Disegna la rete in (x, y) larga `w` caselle; restituisce se la corrente esce.
    fn net(&mut self, n: &Net, x: f32, y: f32, w: usize, fed: bool) -> bool {
        let (nw, _) = size(n);
        let cy = y + RH / 2.0;
        let out = match n {
            Net::Contact(kind, a) => {
                let f = self.flow.and_then(|f| f.get(self.k)).copied();
                let fed = f.map(|f| f.fed).unwrap_or(fed);
                let closed = f.map(|f| f.closed).unwrap_or(false);
                self.contact(*kind, *a, x, y, fed, closed);
                self.k += 1;
                fed && closed
            }
            Net::Series(v) => {
                let mut used = 0;
                let mut p = fed;
                for m in v {
                    let (mw, _) = size(m);
                    p = self.net(m, x + used as f32 * CW, y, mw, p);
                    used += mw;
                }
                p
            }
            Net::Parallel(v) => {
                let mut row = y;
                let mut any = false;
                let xr = x + w as f32 * CW;
                for (i, m) in v.iter().enumerate() {
                    let (_, mh) = size(m);
                    let out = self.net(m, x, row, w, fed);
                    let ry = row + RH / 2.0;
                    if i > 0 {
                        self.wire(Point::new(x, cy), Point::new(x, ry), fed);
                        self.wire(Point::new(xr, cy), Point::new(xr, ry), out);
                    }
                    any |= out;
                    row += mh as f32 * RH;
                }
                return any;
            }
        };
        // Riempie fino alla larghezza assegnata.
        if w > nw {
            self.wire(
                Point::new(x + nw as f32 * CW, cy),
                Point::new(x + w as f32 * CW, cy),
                out,
            );
        }
        out
    }

    fn paren(&mut self, cx: f32, cy: f32, c: Color) {
        let arc = |sign: f32| -> Vec<Point> {
            (0..=12)
                .map(|i| {
                    let a = (-50.0 + 100.0 * i as f32 / 12.0).to_radians();
                    Point::new(cx + sign * 3.4 * a.cos(), cy + 3.4 * a.sin())
                })
                .collect()
        };
        for sign in [-1.0, 1.0] {
            let pts = arc(sign);
            self.d
                .stroke(Path::polyline(&pts, false), Stroke::new(c, 0.5).round());
        }
    }

    fn output(&mut self, i: usize, o: &Output, xo: f32, xr: f32, y: f32, power: bool) {
        let cy = y + RH / 2.0;
        let h = out_h(o);
        self.hit(
            Part::Output(i),
            Rect::new(xo + 2.0, y + 0.5, xr - xo - 3.0, h - 1.0),
        );
        let cx = (xo + xr) / 2.0;
        let plc = self.plc;
        match *o {
            Output::Coil(a) | Output::NegCoil(a) | Output::Set(a) | Output::Reset(a) => {
                let state = plc.map(|p| p.get(a)).unwrap_or(false);
                let c = if self.sim() && state { LIVE } else { INK };
                self.wire(Point::new(xo, cy), Point::new(cx - 3.4, cy), power);
                self.wire(Point::new(cx + 3.4, cy), Point::new(xr, cy), power);
                if self.sim() && state {
                    self.d
                        .fill(Path::circle(Point::new(cx, cy), 2.6), LIVE.with_alpha(0.22));
                }
                self.paren(cx, cy, c);
                let mark = match o {
                    Output::NegCoil(_) => "/",
                    Output::Set(_) => "S",
                    Output::Reset(_) => "R",
                    _ => "",
                };
                self.text(mark, Point::new(cx, cy), 2.4, c, AlignX::Center, true);
                self.labels(a, cx, cy, 5.0, 5.2);
            }
            Output::Ton(t, pt) | Output::Tof(t, pt) | Output::Tp(t, pt) => {
                let tm = plc.map(|p| p.timers[t as usize]);
                let q = tm.map(|t| t.q).unwrap_or(false);
                let kind = match o {
                    Output::Ton(..) => "TON",
                    Output::Tof(..) => "TOF",
                    _ => "TP",
                };
                let mut lines = vec![format!("PT {}", time(pt))];
                if let Some(t) = tm {
                    lines.push(format!("ET {}", time(t.et)));
                }
                self.block(Addr::T(t), kind, "IN", &lines, xo, cx, cy, y, power, q);
            }
            Output::Ctu(c, pv) | Output::Ctd(c, pv) => {
                let k = plc.map(|p| p.counters[c as usize]);
                let q = k.map(|k| k.q).unwrap_or(false);
                let (kind, pin) = match o {
                    Output::Ctu(..) => ("CTU", "CU"),
                    _ => ("CTD", "CD"),
                };
                let mut lines = vec![format!("PV {pv}")];
                if let Some(k) = k {
                    lines.push(format!("CV {}", k.cv));
                }
                self.block(Addr::C(c), kind, pin, &lines, xo, cx, cy, y, power, q);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn block(
        &mut self,
        a: Addr,
        kind: &str,
        pin: &str,
        lines: &[String],
        xo: f32,
        cx: f32,
        cy: f32,
        y: f32,
        power: bool,
        q: bool,
    ) {
        let bw = 22.0;
        let bx = cx - bw / 2.0;
        let top = y + 5.5;
        let bh = BLOCK_H - 9.0;
        let c = if self.sim() && q { LIVE } else { INK };
        if self.sim() && q {
            self.d
                .fill_rect(Rect::new(bx, top, bw, bh), LIVE.with_alpha(0.12));
        }
        self.wire(Point::new(xo, cy), Point::new(bx, cy), power);
        self.d
            .stroke_rect(Rect::new(bx, top, bw, bh), Stroke::new(c, 0.45));
        self.text(
            kind,
            Point::new(cx, top + 3.0),
            2.6,
            c,
            AlignX::Center,
            true,
        );
        self.text(
            pin,
            Point::new(bx + 1.2, cy),
            2.0,
            MUTED,
            AlignX::Left,
            false,
        );
        self.text(
            "Q",
            Point::new(bx + bw - 1.2, cy),
            2.0,
            MUTED,
            AlignX::Right,
            false,
        );
        self.line(
            Point::new(bx + bw, cy),
            Point::new(bx + bw + 3.0, cy),
            c,
            WIRE,
        );
        for (i, l) in lines.iter().enumerate() {
            self.text(
                l.clone(),
                Point::new(cx, cy + 4.2 + i as f32 * 3.6),
                2.2,
                INK,
                AlignX::Center,
                false,
            );
        }
        self.text(
            a.to_string(),
            Point::new(cx, top - 1.8),
            2.6,
            INK,
            AlignX::Center,
            true,
        );
        if let Some(s) = self.prog.symbol(a) {
            let name = short(&s.name, 16);
            self.text(
                name,
                Point::new(cx, top + bh + 2.2),
                2.2,
                MUTED,
                AlignX::Center,
                false,
            );
        }
    }
}

/// Un segmento disegnato da y = 0, largo `width`: il disegno e le zone cliccabili.
pub fn rung(
    prog: &Program,
    idx: usize,
    plc: Option<&Plc>,
    selected: Option<Part>,
    width: f32,
) -> (Drawing, Vec<Hit>) {
    let r = &prog.rungs[idx];
    let h = rung_height(r);
    let flow = plc.and_then(|p| p.flow.get(idx));
    let mut c = Ctx {
        d: Drawing::new(width, h),
        wires: Vec::new(),
        prog,
        flow: flow.map(|f| f.contacts.as_slice()),
        plc,
        rung: idx,
        k: 0,
        hits: Vec::new(),
        selected,
    };
    let power = flow.map(|f| f.power).unwrap_or(false);
    let xr = width - RAIL;
    let xo = xr - OUT_W;
    if selected == Some(Part::Rung) {
        c.d.fill_rect(Rect::new(RAIL, 0.5, xr - RAIL, HEADER - 1.0), SELECT);
    }
    c.hits.push(Hit {
        rung: idx,
        part: Part::Rung,
        rect: Rect::new(RAIL, 0.0, xr - RAIL, HEADER),
    });
    c.text(
        format!("Segmento {}", idx + 1),
        Point::new(NET_X - 2.0, 4.5),
        2.8,
        INK,
        AlignX::Left,
        true,
    );
    c.text(
        short(&r.comment, 110),
        Point::new(NET_X + 24.0, 4.5),
        2.5,
        MUTED,
        AlignX::Left,
        false,
    );
    // Le rotaie di alimentazione per tutta l'altezza del segmento.
    c.line(Point::new(RAIL, 0.0), Point::new(RAIL, h), INK, 0.7);
    c.line(Point::new(xr, 0.0), Point::new(xr, h), INK, 0.7);

    let y = HEADER;
    let cy = y + RH / 2.0;
    let (w, _) = size(&r.net);
    c.wire(Point::new(RAIL, cy), Point::new(NET_X, cy), true);
    let out = c.net(&r.net, NET_X, y, w, true);
    let xe = NET_X + w as f32 * CW;
    c.wire(Point::new(xe, cy), Point::new(xo, cy), out);
    let mut oy = y;
    for (i, o) in r.outputs.iter().enumerate() {
        let ocy = oy + RH / 2.0;
        if i > 0 {
            c.wire(Point::new(xo, cy), Point::new(xo, ocy), power);
        }
        // Le bobine si chiudono sulla rotaia destra, i blocchi no.
        c.output(i, o, xo, xr, oy, power);
        oy += out_h(o);
    }

    // Prima i fili spenti, poi quelli sotto tensione.
    let mut wires = std::mem::take(&mut c.wires);
    wires.sort_by_key(|w| w.2);
    let mut items: Vec<Item> = Vec::new();
    for (a, b, live) in wires {
        let s = if live {
            Stroke::new(LIVE, 0.7).round()
        } else {
            Stroke::new(INK, WIRE).round()
        };
        items.push(Item::Stroke {
            path: Path::line(a, b),
            stroke: s,
        });
    }
    // I fili sotto ai simboli.
    items.append(&mut c.d.items);
    c.d.items = items;
    (c.d, c.hits)
}

/// Tutto il programma, un segmento sotto l'altro.
pub fn program(
    prog: &Program,
    plc: Option<&Plc>,
    selected: Option<(usize, Part)>,
) -> (Drawing, Vec<Hit>) {
    let w = width(prog);
    let h: f32 = prog.rungs.iter().map(rung_height).sum::<f32>() + 4.0;
    let mut d = Drawing::new(w, h.max(40.0));
    let mut hits = Vec::new();
    let mut y = 2.0;
    for i in 0..prog.rungs.len() {
        let sel = selected.and_then(|(r, p)| (r == i).then_some(p));
        let (r, hs) = rung(prog, i, plc, sel, w);
        let rh = r.height;
        d.items.push(Item::Group {
            transform: electron_doc::Transform::translate(0.0, y),
            clip: None,
            items: r.items,
        });
        hits.extend(hs.into_iter().map(|mut h| {
            h.rect.y += y;
            h
        }));
        y += rh;
    }
    (d, hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples;

    #[test]
    fn sizes() {
        let p = examples::traffic_light();
        assert_eq!(size(&p.rungs[4].net), (3, 2));
        let p = examples::start_stop();
        assert_eq!(size(&p.rungs[0].net), (3, 2));
    }

    #[test]
    fn hits_for_every_element() {
        for p in examples::all() {
            let (_, hits) = program(&p, None, None);
            let contacts: usize = p.rungs.iter().map(|r| r.net.count()).sum();
            let outputs: usize = p.rungs.iter().map(|r| r.outputs.len()).sum();
            let n = |f: fn(&Part) -> bool| hits.iter().filter(|h| f(&h.part)).count();
            assert_eq!(n(|p| matches!(p, Part::Contact(_))), contacts);
            assert_eq!(n(|p| matches!(p, Part::Output(_))), outputs);
        }
    }

    #[test]
    fn live_wires_only_when_simulating() {
        let p = examples::start_stop();
        let (d, _) = program(&p, None, None);
        let s = format!("{:?}", d.items);
        assert!(!s.contains(&format!("{:?}", LIVE)));
        let mut plc = Plc::for_program(&p);
        plc.run(&p, 20, 10);
        let (d, _) = program(&p, Some(&plc), None);
        let s = format!("{:?}", d.items);
        assert!(s.contains(&format!("{:?}", LIVE)));
    }
}
