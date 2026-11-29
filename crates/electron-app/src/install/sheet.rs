//! Il foglio dello schema: la carta bianca adattata allo spazio disponibile e le
//! primitive del disegno in millimetri. Un clic su una colonna sceglie il circuito.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{
    self, Action, Event, Frame, Geometry, LineCap, LineDash, LineJoin, Path, Stroke, Text,
};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Vector};

use electron_doc as doc;
use electron_install::drawing::{Hotspot, Pt};

use crate::{theme, Message};

const PAPER: Color = Color::WHITE;
const HILITE: Color = Color::from_rgba(0.15, 0.39, 0.92, 0.14);
const HOVER: Color = Color::from_rgba(0.15, 0.39, 0.92, 0.06);

pub struct SheetView<'a> {
    /// Il foglio completo, con cornice e cartiglio.
    pub page: &'a doc::Drawing,
    /// Le zone cliccabili delle colonne, in millimetri.
    pub hotspots: &'a [Hotspot],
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
fn placement(d: &doc::Drawing, bounds: Size, state: &SheetState) -> (Point, f32) {
    let pad = 16.0;
    let fit = ((bounds.width - 2.0 * pad) / d.width)
        .min((bounds.height - 2.0 * pad) / d.height)
        .max(0.1);
    let k = fit * state.zoom;
    let w = d.width * k;
    let h = d.height * k;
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
        let (o, k) = placement(self.page, bounds, state);
        let x = ((p.x - o.x) / k) as f64;
        let y = ((p.y - o.y) / k) as f64;
        self.hotspots
            .iter()
            .find(|h| x >= h.min.x && x <= h.max.x && y >= h.min.y && y <= h.max.y)
            .map(|h| h.id)
    }

    /// Disegna il foglio. È separato da `draw` perché lo stesso disegno serve anche
    /// all'esportazione.
    pub fn paint(&self, frame: &mut Frame, state: &SheetState, bounds: Size) {
        let d = self.page;
        let (o, k) = placement(d, bounds, state);
        let w = d.width * k;
        let h = d.height * k;
        // Ombra e carta.
        frame.fill_rectangle(
            Point::new(o.x + 3.0, o.y + 4.0),
            Size::new(w, h),
            Color::from_rgba(0.0, 0.0, 0.0, 0.28),
        );
        frame.fill_rectangle(o, Size::new(w, h), PAPER);

        // Colonna scelta e colonna sotto il mouse.
        let p = |q: Pt| Point::new(o.x + q.x as f32 * k, o.y + q.y as f32 * k);
        let hover = state.hover.and_then(|q| self.hotspot_at(q, bounds, state));
        for hs in self.hotspots {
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
        let t = doc::Transform::translate(o.x, o.y).then(doc::Transform::scale(k));
        paint_items(frame, &d.items, t, k, bounds);
    }
}

fn color(c: doc::Color) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

fn to_path(path: &doc::Path, t: doc::Transform) -> Path {
    let q = |p: doc::Point| {
        let r = t.apply(p);
        Point::new(r.x, r.y)
    };
    Path::new(|b| {
        for s in &path.segments {
            match *s {
                doc::Segment::MoveTo(p) => b.move_to(q(p)),
                doc::Segment::LineTo(p) => b.line_to(q(p)),
                doc::Segment::QuadTo(c, p) => b.quadratic_curve_to(q(c), q(p)),
                doc::Segment::CubicTo(c1, c2, p) => b.bezier_curve_to(q(c1), q(c2), q(p)),
                doc::Segment::Close => b.close(),
            }
        }
    })
}

/// Disegna gli elementi di un foglio con la trasformazione `t` (millimetri → pixel) e
/// la scala `k` (pixel per millimetro).
fn paint_items(frame: &mut Frame, items: &[doc::Item], t: doc::Transform, k: f32, bounds: Size) {
    for it in items {
        match it {
            doc::Item::Fill { path, color: c, .. } => {
                frame.fill(&to_path(path, t), color(*c));
            }
            doc::Item::Stroke { path, stroke } => {
                let dash: Vec<f32> = stroke.dash.iter().map(|v| v * k).collect();
                frame.stroke(
                    &to_path(path, t),
                    Stroke {
                        line_dash: LineDash {
                            segments: &dash,
                            offset: 0,
                        },
                        line_cap: match stroke.cap {
                            doc::LineCap::Round => LineCap::Round,
                            doc::LineCap::Square => LineCap::Square,
                            _ => LineCap::Butt,
                        },
                        line_join: match stroke.join {
                            doc::LineJoin::Round => LineJoin::Round,
                            doc::LineJoin::Bevel => LineJoin::Bevel,
                            _ => LineJoin::Miter,
                        },
                        ..Stroke::default()
                            .with_color(color(stroke.color))
                            .with_width((stroke.width * k).max(0.6))
                    },
                );
            }
            doc::Item::Text(tx) => {
                let px = tx.size * k;
                if px < 3.0 {
                    continue;
                }
                let at = t.apply(tx.position);
                // Il testo non viene tagliato dal riquadro: quello che ne uscirebbe (anche
                // in parte) non si disegna.
                let w = doc::font::width(tx.weight, px, &tx.content);
                let x0 = match tx.align_x {
                    doc::AlignX::Left => at.x,
                    doc::AlignX::Center => at.x - w / 2.0,
                    doc::AlignX::Right => at.x - w,
                };
                if x0 < 0.0 || x0 + w > bounds.width || at.y - px < 0.0 || at.y + px > bounds.height
                {
                    continue;
                }
                frame.fill_text(Text {
                    content: tx.content.clone(),
                    position: Point::new(at.x, at.y),
                    color: color(tx.color),
                    size: px.into(),
                    font: match tx.weight {
                        doc::Weight::Regular => theme::SANS,
                        doc::Weight::Medium => theme::SANS_MEDIUM,
                        doc::Weight::SemiBold => theme::SANS_SEMIBOLD,
                        doc::Weight::Mono => theme::MONO,
                    },
                    align_x: match tx.align_x {
                        doc::AlignX::Left => iced::widget::text::Alignment::Left,
                        doc::AlignX::Center => iced::widget::text::Alignment::Center,
                        doc::AlignX::Right => iced::widget::text::Alignment::Right,
                    },
                    align_y: match tx.align_y {
                        doc::AlignY::Top => iced::alignment::Vertical::Top,
                        doc::AlignY::Center => iced::alignment::Vertical::Center,
                        // iced non allinea sulla linea di base: la si approssima con il
                        // fondo del carattere.
                        doc::AlignY::Bottom | doc::AlignY::Baseline => {
                            iced::alignment::Vertical::Bottom
                        }
                    },
                    ..Text::default()
                });
            }
            doc::Item::Group {
                transform, items, ..
            } => {
                paint_items(frame, items, t.then(*transform), k, bounds);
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
