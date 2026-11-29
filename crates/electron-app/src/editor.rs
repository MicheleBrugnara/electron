//! L'editor dello schema: griglia, componenti, fili, anteprime e misure al passaggio del mouse.

use iced::mouse::{self, Button, Cursor, ScrollDelta};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Vector};

use electron_core::units::format_si;
use electron_core::{Component, ComponentKind, Point as GridPoint};

use crate::symbols::{self, Placement};
use crate::{App, Message, Tool};

/// Pixel per unità di griglia con zoom 1.
pub const UNIT: f32 = 20.0;

/// Colori dei canali dell'oscilloscopio, usati anche per le sonde sullo schema.
pub const CHANNEL_COLORS: [Color; 2] = [
    Color::from_rgb(0.98, 0.82, 0.25),
    Color::from_rgb(0.35, 0.80, 0.98),
];

/// Stato interno della vista: spostamento, zoom e posizione del mouse.
pub struct ViewState {
    offset: Vector,
    zoom: f32,
    pan_from: Option<Point>,
    hover: Option<Point>,
    left_down: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            offset: Vector::new(60.0, 60.0),
            zoom: 1.0,
            pan_from: None,
            hover: None,
            left_down: false,
        }
    }
}

impl ViewState {
    fn unit(&self) -> f32 {
        UNIT * self.zoom
    }

    fn to_screen(&self, p: GridPoint) -> Point {
        Point::new(
            self.offset.x + p.x as f32 * self.unit(),
            self.offset.y + p.y as f32 * self.unit(),
        )
    }

    fn to_grid_exact(&self, p: Point) -> (f32, f32) {
        (
            (p.x - self.offset.x) / self.unit(),
            (p.y - self.offset.y) / self.unit(),
        )
    }

    fn to_grid(&self, p: Point) -> GridPoint {
        let (x, y) = self.to_grid_exact(p);
        GridPoint::new(x.round() as i32, y.round() as i32)
    }
}

pub struct Editor<'a> {
    pub app: &'a App,
}

/// Il componente sotto il punto (in unità di griglia), se c'è.
pub fn component_at(components: &[Component], x: f32, y: f32) -> Option<&Component> {
    components
        .iter()
        .filter(|c| {
            // Coordinate nel sistema locale del componente (rotazione inversa).
            let dx = x - c.position.x as f32;
            let dy = y - c.position.y as f32;
            let (lx, ly) = match c.rotation {
                electron_core::Rotation::R0 => (dx, dy),
                electron_core::Rotation::R90 => (dy, -dx),
                electron_core::Rotation::R180 => (-dx, -dy),
                electron_core::Rotation::R270 => (-dy, dx),
            };
            let (x0, x1, y0, y1) = match c.kind {
                ComponentKind::Ground => (-1.0, 1.0, -0.3, 1.8),
                ComponentKind::Bjt { .. } | ComponentKind::Mosfet { .. } => (-1.6, 1.6, -1.8, 1.8),
                ComponentKind::OpAmp { .. } => (-2.6, 2.6, -2.1, 2.1),
                ComponentKind::Regulator { .. } | ComponentKind::GateDriver { .. } => {
                    (-2.6, 2.6, -1.6, 1.8)
                }
                ComponentKind::LogicGate { .. } => (-2.6, 2.6, -1.8, 1.8),
                ComponentKind::FlipFlop { .. } => (-2.6, 2.6, -2.2, 2.2),
                ComponentKind::Timer { .. } => (-3.4, 3.4, -3.4, 3.4),
                _ => (-1.6, 1.6, -1.1, 1.1),
            };
            (x0..=x1).contains(&lx) && (y0..=y1).contains(&ly)
        })
        .min_by(|a, b| {
            let da = (x - a.position.x as f32).hypot(y - a.position.y as f32);
            let db = (x - b.position.x as f32).hypot(y - b.position.y as f32);
            da.total_cmp(&db)
        })
}

/// Il filo più vicino al punto, entro mezza unità di griglia.
pub fn wire_at(wires: &[electron_core::Wire], x: f32, y: f32) -> Option<usize> {
    let dist = |w: &electron_core::Wire| {
        let (ax, ay, bx, by) = (w.a.x as f32, w.a.y as f32, w.b.x as f32, w.b.y as f32);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (x - ax - t * dx).hypot(y - ay - t * dy)
    };
    wires
        .iter()
        .enumerate()
        .map(|(i, w)| (i, dist(w)))
        .filter(|&(_, d)| d <= 0.5)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// I due tratti ortogonali (prima orizzontale, poi verticale) che collegano `a` a `b`.
pub fn orthogonal(a: GridPoint, b: GridPoint) -> Vec<(GridPoint, GridPoint)> {
    let corner = GridPoint::new(b.x, a.y);
    [(a, corner), (corner, b)]
        .into_iter()
        .filter(|(p, q)| p != q)
        .collect()
}

impl canvas::Program<Message> for Editor<'_> {
    type State = ViewState;

    fn update(
        &self,
        state: &mut ViewState,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let Event::Mouse(event) = event else {
            return None;
        };
        let pos = cursor.position_in(bounds);
        match *event {
            mouse::Event::CursorMoved { .. } => {
                let pos = cursor.position_from(bounds.position());
                if let (Some(from), Some(p)) = (state.pan_from, pos) {
                    state.offset += p - from;
                    state.pan_from = Some(p);
                }
                state.hover = pos.filter(|_| cursor.is_over(bounds));
                if state.left_down {
                    if let Some(p) = pos {
                        return Some(Action::publish(Message::Dragged(state.to_grid(p))));
                    }
                }
                Some(Action::request_redraw())
            }
            mouse::Event::CursorLeft => {
                state.hover = None;
                Some(Action::request_redraw())
            }
            mouse::Event::ButtonPressed(Button::Left) => {
                let p = pos?;
                state.left_down = true;
                let (x, y) = state.to_grid_exact(p);
                Some(
                    Action::publish(Message::Pressed {
                        snapped: state.to_grid(p),
                        exact: (x, y),
                    })
                    .and_capture(),
                )
            }
            mouse::Event::ButtonReleased(Button::Left) => {
                if state.left_down {
                    state.left_down = false;
                    return Some(Action::publish(Message::Released));
                }
                None
            }
            mouse::Event::ButtonPressed(Button::Right | Button::Middle) => {
                let p = pos?;
                state.pan_from = Some(p);
                Some(Action::publish(Message::Cancel).and_capture())
            }
            mouse::Event::ButtonReleased(Button::Right | Button::Middle) => {
                state.pan_from = None;
                None
            }
            mouse::Event::WheelScrolled { delta } => {
                let p = pos?;
                let dy = match delta {
                    ScrollDelta::Lines { y, .. } => y,
                    ScrollDelta::Pixels { y, .. } => y / 40.0,
                };
                let old = state.zoom;
                let new = (old * 1.15f32.powf(dy)).clamp(0.3, 4.0);
                let k = new / old;
                state.offset = Vector::new(
                    p.x - (p.x - state.offset.x) * k,
                    p.y - (p.y - state.offset.y) * k,
                );
                state.zoom = new;
                Some(Action::request_redraw().and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &ViewState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let app = self.app;
        let palette = theme.extended_palette();
        let ink = palette.background.base.text;
        let muted = Color { a: 0.35, ..ink };
        let accent = palette.primary.strong.color;
        let unit = state.unit();
        let mut frame = Frame::new(renderer, bounds.size());

        frame.fill_rectangle(
            Point::ORIGIN,
            bounds.size(),
            palette.background.weakest.color,
        );

        // Griglia a punti.
        if unit >= 8.0 {
            let dot = Size::new(1.5, 1.5);
            let gx0 = (-state.offset.x / unit).floor() as i32;
            let gy0 = (-state.offset.y / unit).floor() as i32;
            let gx1 = gx0 + (bounds.width / unit) as i32 + 2;
            let gy1 = gy0 + (bounds.height / unit) as i32 + 2;
            let grid = Color { a: 0.18, ..ink };
            for gx in gx0..gx1 {
                for gy in gy0..gy1 {
                    let p = state.to_screen(GridPoint::new(gx, gy));
                    frame.fill_rectangle(Point::new(p.x - 0.75, p.y - 0.75), dot, grid);
                }
            }
        }

        let dc = app.dc_ok();
        let vmax = dc
            .map(|(_, op)| op.node_voltages.iter().fold(0.0f64, |m, v| m.max(v.abs())))
            .unwrap_or(0.0);
        let voltage_color = |v: f64| -> Color {
            if vmax <= 0.0 {
                return ink;
            }
            let t = (v.abs() / vmax).clamp(0.0, 1.0) as f32;
            let (r, g, b) = if v >= 0.0 {
                (0.30, 0.85, 0.45)
            } else {
                (0.95, 0.35, 0.35)
            };
            let base = Color { a: 1.0, ..muted };
            Color::from_rgb(
                base.r + (r - base.r) * t,
                base.g + (g - base.g) * t,
                base.b + (b - base.b) * t,
            )
        };

        // Fili, colorati in base alla tensione del nodo.
        for (i, w) in app.schematic.wires.iter().enumerate() {
            let color = if app.selected_wire == Some(i) || app.multi_wires.contains(&i) {
                accent
            } else if let Some(v) = app.node_voltage_at(w.a) {
                voltage_color(v)
            } else {
                ink
            };
            frame.stroke(
                &Path::line(state.to_screen(w.a), state.to_screen(w.b)),
                Stroke::default()
                    .with_color(color)
                    .with_width(2.0 * state.zoom.max(0.75)),
            );
        }

        // Correnti: puntini che scorrono nel verso della corrente convenzionale, più veloci
        // dove la corrente è più forte (in scala logaritmica, da 1 µA in su).
        if app.show_currents {
            let dot = Color::from_rgb(1.0, 0.85, 0.35);
            let r = 2.4 * state.zoom.max(0.6);
            for f in &app.flows {
                let i = f.current.abs();
                if i < 1e-9 {
                    continue;
                }
                let speed = 0.6 * (1.0 + i / 1e-6).log10() as f32;
                let (from, to) = if f.current > 0.0 {
                    (f.from, f.to)
                } else {
                    (f.to, f.from)
                };
                let (dx, dy) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
                let len = dx.hypot(dy);
                if len == 0.0 {
                    continue;
                }
                let offset = (app.anim_time * speed).fract();
                let mut d = offset;
                while d < len {
                    let p = Point::new(
                        state.offset.x + (from.x as f32 + dx * d / len) * unit,
                        state.offset.y + (from.y as f32 + dy * d / len) * unit,
                    );
                    frame.fill(&Path::circle(p, r), dot);
                    d += 1.0;
                }
            }
        }

        // Giunzioni: punti in cui si incontrano tre o più collegamenti.
        for (p, n) in app.connection_counts() {
            if n >= 3 {
                frame.fill(
                    &Path::circle(state.to_screen(p), 3.5 * state.zoom.max(0.6)),
                    ink,
                );
            }
        }

        // Componenti.
        for c in &app.schematic.components {
            let selected = app.selected == Some(c.id) || app.multi.contains(&c.id);
            let place = Placement {
                center: state.to_screen(c.position),
                unit,
                rotation: c.rotation,
            };
            let color = if selected { accent } else { ink };
            symbols::draw(&mut frame, c, &place, color, 2.0 * state.zoom.max(0.75));
            for pin in c.pins() {
                frame.fill(
                    &Path::circle(state.to_screen(pin), 2.2 * state.zoom.max(0.6)),
                    muted,
                );
            }
            let lines = vec![c.name.clone(), crate::parts::short_value(&c.kind)];
            symbols::label(&mut frame, c, &place, &lines, Color { a: 0.85, ..ink });
        }

        // Riquadro di selezione.
        if let Some((a, b)) = app.marquee {
            let (pa, pb) = (state.to_screen(a), state.to_screen(b));
            let rect = Path::rectangle(
                Point::new(pa.x.min(pb.x), pa.y.min(pb.y)),
                iced::Size::new((pa.x - pb.x).abs(), (pa.y - pb.y).abs()),
            );
            frame.fill(&rect, Color { a: 0.08, ..accent });
            frame.stroke(
                &rect,
                Stroke {
                    line_dash: canvas::LineDash {
                        segments: &[6.0, 4.0],
                        offset: 0,
                    },
                    ..Stroke::default().with_color(accent).with_width(1.2)
                },
            );
        }

        // Sonde dell'oscilloscopio.
        for (ch, p) in app.probes.iter().enumerate() {
            let s = state.to_screen(*p);
            let color = CHANNEL_COLORS[ch];
            frame.fill(&Path::circle(s, 6.0), color);
            frame.fill_text(Text {
                content: format!("CH{}", ch + 1),
                position: Point::new(s.x + 9.0, s.y - 12.0),
                color,
                size: 13.0.into(),
                ..Text::default()
            });
        }

        if let Some(h) = state.hover {
            let g = state.to_grid(h);
            match app.tool {
                Tool::Place(kind) => {
                    let ghost = Component {
                        id: electron_core::ComponentId(u32::MAX),
                        name: String::new(),
                        kind: kind.create(),
                        position: g,
                        rotation: app.place_rotation,
                    };
                    let place = Placement {
                        center: state.to_screen(g),
                        unit,
                        rotation: app.place_rotation,
                    };
                    symbols::draw(&mut frame, &ghost, &place, Color { a: 0.45, ..accent }, 2.0);
                }
                Tool::Wire => {
                    frame.fill(&Path::circle(state.to_screen(g), 4.0), accent);
                    if let Some(start) = app.wire_start {
                        for (a, b) in orthogonal(start, g) {
                            frame.stroke(
                                &Path::line(state.to_screen(a), state.to_screen(b)),
                                Stroke::default()
                                    .with_color(Color { a: 0.6, ..accent })
                                    .with_width(2.0),
                            );
                        }
                    }
                }
                Tool::Probe => {
                    frame.stroke(
                        &Path::circle(state.to_screen(g), 7.0),
                        Stroke::default().with_color(accent).with_width(2.0),
                    );
                }
                Tool::Select => {}
            }

            // Multimetro al passaggio del mouse.
            let (x, y) = state.to_grid_exact(h);
            let reading = component_at(&app.schematic.components, x, y)
                .and_then(|c| app.component_reading(c.id))
                .or_else(|| {
                    app.node_voltage_at(g)
                        .map(|v| format!("V = {}", format_si(v, "V")))
                });
            if let Some(text) = reading {
                draw_tooltip(&mut frame, h, &text, palette);
            }
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &ViewState,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        if state.pan_from.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if !cursor.is_over(bounds) {
            return mouse::Interaction::default();
        }
        match self.app.tool {
            Tool::Select => mouse::Interaction::Pointer,
            _ => mouse::Interaction::Crosshair,
        }
    }
}

fn draw_tooltip(
    frame: &mut Frame,
    at: Point,
    text: &str,
    palette: &iced::theme::palette::Extended,
) {
    let lines: Vec<&str> = text.lines().collect();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.4 + 16.0;
    let height = lines.len() as f32 * 18.0 + 10.0;
    let origin = Point::new(at.x + 16.0, at.y + 16.0);
    frame.fill(
        &Path::rounded_rectangle(origin, Size::new(width, height), 6.0.into()),
        Color {
            a: 0.95,
            ..palette.background.strong.color
        },
    );
    for (i, line) in lines.iter().enumerate() {
        frame.fill_text(Text {
            content: line.to_string(),
            position: Point::new(origin.x + 8.0, origin.y + 6.0 + i as f32 * 18.0),
            color: palette.background.strong.text,
            size: 13.0.into(),
            font: iced::Font::MONOSPACE,
            ..Text::default()
        });
    }
}
