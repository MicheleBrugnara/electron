//! Il foglio dello schema: la carta bianca adattata allo spazio disponibile e le
//! primitive del disegno in millimetri. Un clic su una colonna sceglie il circuito.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{
    self, path, Action, Event, Frame, Geometry, LineDash, Path, Stroke, Text,
};
use iced::{Color, Point, Radians, Rectangle, Renderer, Size, Theme, Vector};

use electron_install::drawing::{Anchor, Drawing, Item, Pen, Pt};

use crate::{theme, Message};

/// L'inchiostro e il colore delle verifiche non superate.
const INK: Color = Color::from_rgb(0.10, 0.12, 0.17);
const WARN: Color = Color::from_rgb(0.80, 0.16, 0.12);
const PAPER: Color = Color::WHITE;
const HILITE: Color = Color::from_rgba(0.15, 0.39, 0.92, 0.08);
const HOVER: Color = Color::from_rgba(0.15, 0.39, 0.92, 0.04);

pub struct SheetView<'a> {
    pub drawing: &'a Drawing,
    pub selected: Option<usize>,
    pub on_select: fn(usize) -> Message,
}

pub struct SheetState {
    hover: Option<Point>,
    /// Ingrandimento rispetto al foglio intero (1 = tutto il foglio visibile).
    zoom: f32,
    /// Spostamento del foglio in pixel.
    pan: Vector,
    /// Dove è stato premuto il tasto, e se da allora il mouse si è spostato.
    press: Option<(Point, bool)>,
}

impl Default for SheetState {
    fn default() -> Self {
        SheetState {
            hover: None,
            // ELECTRON_SCHEMA_ZOOM=n apre il foglio ingrandito (per le schermate).
            zoom: std::env::var("ELECTRON_SCHEMA_ZOOM")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(1.0)
                .clamp(1.0, 8.0),
            pan: Vector::new(0.0, 0.0),
            press: None,
        }
    }
}

/// Dove sta il foglio dentro `bounds`: origine e pixel per millimetro.
fn placement(d: &Drawing, bounds: Size, state: &SheetState) -> (Point, f32) {
    let pad = 16.0;
    let fit = ((bounds.width - 2.0 * pad) / d.width as f32)
        .min((bounds.height - 2.0 * pad) / d.height as f32)
        .max(0.1);
    let k = fit * state.zoom;
    let w = d.width as f32 * k;
    let h = d.height as f32 * k;
    (
        Point::new(
            (bounds.width - w) / 2.0 + state.pan.x,
            (bounds.height - h) / 2.0 + state.pan.y,
        ),
        k,
    )
}

impl SheetView<'_> {
    fn hotspot_at(&self, p: Point, bounds: Size, state: &SheetState) -> Option<usize> {
        let (o, k) = placement(self.drawing, bounds, state);
        let x = ((p.x - o.x) / k) as f64;
        let y = ((p.y - o.y) / k) as f64;
        self.drawing
            .hotspots
            .iter()
            .find(|h| x >= h.min.x && x <= h.max.x && y >= h.min.y && y <= h.max.y)
            .map(|h| h.id)
    }

    /// Disegna il foglio. È separato da `draw` perché lo stesso disegno serve anche
    /// all'esportazione.
    pub fn paint(&self, frame: &mut Frame, state: &SheetState, bounds: Size) {
        let d = self.drawing;
        let (o, k) = placement(d, bounds, state);
        let p = |q: Pt| Point::new(o.x + q.x as f32 * k, o.y + q.y as f32 * k);
        let w = d.width as f32 * k;
        let h = d.height as f32 * k;
        // Ombra e carta.
        frame.fill_rectangle(
            Point::new(o.x + 3.0, o.y + 4.0),
            Size::new(w, h),
            Color::from_rgba(0.0, 0.0, 0.0, 0.28),
        );
        frame.fill_rectangle(o, Size::new(w, h), PAPER);

        // Colonna scelta e colonna sotto il mouse.
        let hover = state.hover.and_then(|q| self.hotspot_at(q, bounds, state));
        for hs in &d.hotspots {
            let fill = if Some(hs.id) == self.selected {
                HILITE
            } else if Some(hs.id) == hover {
                HOVER
            } else {
                continue;
            };
            let a = p(hs.min);
            let b = p(hs.max);
            frame.fill_rectangle(a, Size::new(b.x - a.x, b.y - a.y), fill);
        }

        let stroke = |pen: Pen| {
            let width = (pen.width_mm() as f32 * k).max(0.6);
            let color = if pen == Pen::Warn { WARN } else { INK };
            Stroke {
                line_dash: if pen == Pen::Dashed {
                    LineDash {
                        segments: &[3.0, 2.0],
                        offset: 0,
                    }
                } else {
                    LineDash::default()
                },
                ..Stroke::default().with_color(color).with_width(width)
            }
        };
        for it in &d.items {
            match it {
                Item::Line { a, b, pen } => {
                    frame.stroke(&Path::line(p(*a), p(*b)), stroke(*pen));
                }
                Item::Poly { pts, closed, pen } => {
                    if pts.len() < 2 {
                        continue;
                    }
                    let path = Path::new(|b| {
                        b.move_to(p(pts[0]));
                        for q in &pts[1..] {
                            b.line_to(p(*q));
                        }
                        if *closed {
                            b.close();
                        }
                    });
                    frame.stroke(&path, stroke(*pen));
                }
                Item::Circle { c, r, pen, filled } => {
                    let path = Path::circle(p(*c), *r as f32 * k);
                    if *filled {
                        frame.fill(&path, INK);
                    } else {
                        frame.stroke(&path, stroke(*pen));
                    }
                }
                Item::Arc { c, r, a0, a1, pen } => {
                    let path = Path::new(|b| {
                        b.arc(path::Arc {
                            center: p(*c),
                            radius: *r as f32 * k,
                            start_angle: Radians(*a0 as f32),
                            end_angle: Radians(*a1 as f32),
                        })
                    });
                    frame.stroke(&path, stroke(*pen));
                }
                Item::Ellipse { c, rx, ry, pen } => {
                    let path = Path::new(|b| {
                        b.ellipse(path::arc::Elliptical {
                            center: p(*c),
                            radii: Vector::new(*rx as f32 * k, *ry as f32 * k),
                            rotation: Radians(0.0),
                            start_angle: Radians(0.0),
                            end_angle: Radians(std::f32::consts::TAU),
                        })
                    });
                    frame.stroke(&path, stroke(*pen));
                }
                Item::Text {
                    p: at,
                    s,
                    size,
                    anchor,
                    bold,
                    pen,
                } => {
                    // L'altezza normalizzata è quella delle maiuscole: il corpo del
                    // carattere è circa 1,4 volte tanto.
                    let px = *size as f32 * k * 1.4;
                    if px < 3.0 {
                        continue;
                    }
                    // Il testo non viene tagliato dal riquadro: quello che ne uscirebbe
                    // (anche in parte) non si disegna.
                    let at_px = p(*at);
                    let w = s.chars().count() as f32 * px * 0.56;
                    let x0 = match anchor {
                        Anchor::Left => at_px.x,
                        Anchor::Center => at_px.x - w / 2.0,
                        Anchor::Right => at_px.x - w,
                    };
                    if x0 < 0.0
                        || x0 + w > bounds.width
                        || at_px.y - px / 2.0 < 0.0
                        || at_px.y + px / 2.0 > bounds.height
                    {
                        continue;
                    }
                    frame.fill_text(Text {
                        content: s.clone(),
                        position: p(*at),
                        color: if *pen == Pen::Warn { WARN } else { INK },
                        size: px.into(),
                        font: if *bold {
                            theme::SANS_SEMIBOLD
                        } else {
                            theme::SANS
                        },
                        align_x: match anchor {
                            Anchor::Left => iced::widget::text::Alignment::Left,
                            Anchor::Center => iced::widget::text::Alignment::Center,
                            Anchor::Right => iced::widget::text::Alignment::Right,
                        },
                        align_y: iced::alignment::Vertical::Center,
                        ..Text::default()
                    });
                }
            }
        }
    }
}

impl canvas::Program<Message> for SheetView<'_> {
    type State = SheetState;

    fn update(
        &self,
        state: &mut SheetState,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let q = cursor.position_in(bounds);
                if let (Some(q), Some((p0, moved))) = (q, state.press.as_mut()) {
                    // Trascinando si sposta il foglio (quando è ingrandito).
                    if *moved || q.distance(*p0) > 4.0 {
                        *moved = true;
                        if let Some(h) = state.hover {
                            state.pan += q - h;
                        }
                    }
                }
                state.hover = q;
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hover = None;
                state.press = None;
                Some(Action::request_redraw())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let q = cursor.position_in(bounds)?;
                state.press = Some((q, false));
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let (_, moved) = state.press.take()?;
                if moved {
                    return Some(Action::request_redraw().and_capture());
                }
                let q = cursor.position_in(bounds)?;
                let id = self.hotspot_at(q, bounds.size(), state)?;
                Some(Action::publish((self.on_select)(id)).and_capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let q = cursor.position_in(bounds)?;
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                let old = state.zoom;
                let new = (old * 1.2f32.powf(dy)).clamp(1.0, 8.0);
                if (new - old).abs() < 1e-4 {
                    return None;
                }
                // Il punto sotto il mouse resta fermo.
                let c = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                let r = new / old;
                let off = q - c;
                state.pan = Vector::new(
                    off.x - (off.x - state.pan.x) * r,
                    off.y - (off.y - state.pan.y) * r,
                );
                state.zoom = new;
                if new <= 1.0 {
                    state.pan = Vector::new(0.0, 0.0);
                }
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                // Il tasto destro torna al foglio intero.
                cursor.position_in(bounds)?;
                state.zoom = 1.0;
                state.pan = Vector::new(0.0, 0.0);
                Some(Action::request_redraw().and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &SheetState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        // Il foglio ingrandito non deve uscire dal suo riquadro (il testo non viene
        // tagliato da solo).
        frame.with_clip(Rectangle::with_size(bounds.size()), |f| {
            self.paint(f, state, bounds.size())
        });
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &SheetState,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> mouse::Interaction {
        if matches!(state.press, Some((_, true))) {
            return mouse::Interaction::Grabbing;
        }
        match state.hover {
            Some(q) if self.hotspot_at(q, bounds.size(), state).is_some() => {
                mouse::Interaction::Pointer
            }
            Some(_) if state.zoom > 1.0 => mouse::Interaction::Grab,
            _ => mouse::Interaction::default(),
        }
    }
}
