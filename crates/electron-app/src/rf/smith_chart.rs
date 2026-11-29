//! La carta di Smith disegnata su tela: griglia delle impedenze (e, a richiesta, delle
//! ammettenze), il carico, il percorso di ogni elemento della rete, la traccia nella banda
//! e la lettura dei valori sotto il mouse. Un clic sposta il carico.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Theme};

use electron_core::units::format_si;
use electron_rf::twoport::StabilityCircle;
use electron_rf::{network::Kind, smith, Complex};

use crate::export::Surface;
use crate::theme;
use crate::Message;

/// Colori dei percorsi, sullo schermo scuro.
pub const SERIES_COLOR: Color = Color::from_rgb(0.357, 0.616, 1.0);
pub const SHUNT_COLOR: Color = Color::from_rgb(0.753, 0.518, 0.988);
pub const LINE_COLOR: Color = Color::from_rgb(0.204, 0.827, 0.6);
pub const LOAD_COLOR: Color = Color::from_rgb(0.984, 0.573, 0.235);
pub const INPUT_COLOR: Color = Color::from_rgb(0.29, 0.871, 0.502);
pub const BAND_COLOR: Color = theme::CHANNELS[1];

/// La legenda della carta dell'adattamento.
pub const MATCH_LEGEND: [(Color, &str, bool); 6] = [
    (LOAD_COLOR, "carico", true),
    (INPUT_COLOR, "ingresso", true),
    (SERIES_COLOR, "elemento in serie", false),
    (SHUNT_COLOR, "elemento in parallelo", false),
    (LINE_COLOR, "linea", false),
    (BAND_COLOR, "banda", false),
];

/// Il colore del percorso di un elemento.
pub fn kind_color(k: Kind) -> Color {
    if k.is_line() && !k.is_shunt() {
        LINE_COLOR
    } else if k.is_shunt() {
        SHUNT_COLOR
    } else {
        SERIES_COLOR
    }
}

pub struct SmithChart {
    pub z0: f64,
    /// Γ del carico, se è valido.
    pub load: Option<Complex>,
    /// Percorso di ogni elemento, con il suo tipo.
    pub paths: Vec<(Kind, Vec<Complex>)>,
    /// Γ d'ingresso nella banda.
    pub band: Vec<Complex>,
    /// Mostra anche la griglia delle ammettenze.
    pub admittance: bool,
    /// Cerchi da disegnare (guadagno, rumore, stabilità), tagliati al bordo della carta.
    pub circles: Vec<OverlayCircle>,
    /// Punti con un'etichetta.
    pub markers: Vec<Marker>,
    /// Zona instabile da puntinare in rosso.
    pub unstable: Option<StabilityCircle>,
    /// Voci della legenda: colore, testo, punto (vero) o linea.
    pub legend: Vec<(Color, &'static str, bool)>,
    /// Il messaggio per un clic dentro la carta (parte reale e immaginaria di Γ).
    pub on_click: fn(f64, f64) -> Message,
    /// Disegna il cerchio a VSWR costante dell'ingresso.
    pub vswr_circle: bool,
    /// Il suggerimento quando il mouse è fuori dalla carta.
    pub hint: &'static str,
}

/// Un cerchio sovrapposto alla carta.
pub struct OverlayCircle {
    pub center: Complex,
    pub radius: f64,
    pub color: Color,
    pub dashed: bool,
    pub label: String,
}

/// Un punto con etichetta.
pub struct Marker {
    pub at: Complex,
    pub color: Color,
    pub label: String,
}

impl SmithChart {
    pub fn new(z0: f64, on_click: fn(f64, f64) -> Message) -> Self {
        SmithChart {
            z0,
            load: None,
            paths: Vec::new(),
            band: Vec::new(),
            admittance: false,
            circles: Vec::new(),
            markers: Vec::new(),
            unstable: None,
            legend: Vec::new(),
            on_click,
            vswr_circle: false,
            hint: "Passa sopra la carta per leggere i valori.",
        }
    }
}

#[derive(Default)]
pub struct State {
    hover: Option<Point>,
}

/// Valori normalizzati delle linee della griglia.
const R_LINES: [f64; 6] = [0.2, 0.5, 1.0, 2.0, 5.0, 10.0];
const X_LINES: [f64; 6] = [0.2, 0.5, 1.0, 2.0, 5.0, 10.0];

struct Geo {
    c: Point,
    r: f32,
}

impl Geo {
    fn new(bounds: Rectangle) -> Self {
        let r = (bounds.width.min(bounds.height) / 2.0 - 34.0).max(40.0);
        Geo {
            c: Point::new(bounds.width / 2.0, bounds.height / 2.0),
            r,
        }
    }
    fn pt(&self, g: Complex) -> Point {
        Point::new(
            self.c.x + self.r * g.re as f32,
            self.c.y - self.r * g.im as f32,
        )
    }
    fn gamma(&self, p: Point) -> Complex {
        Complex::new(
            ((p.x - self.c.x) / self.r) as f64,
            ((self.c.y - p.y) / self.r) as f64,
        )
    }
}

/// Numero corto per le etichette della griglia.
fn short(v: f64) -> String {
    if v >= 1.0 && v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}").replace('.', ",")
    }
}

/// Un numero complesso scritto come "a + jb" con le unità.
pub fn complex_si(z: Complex, unit: &str) -> String {
    if !z.is_finite() || z.abs() > 1e12 {
        return "∞ (circuito aperto)".into();
    }
    let sign = if z.im < 0.0 { "−" } else { "+" };
    format!(
        "{} {sign} j{}",
        format_si(z.re, unit),
        format_si(z.im.abs(), unit)
    )
}

impl SmithChart {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        state: &State,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let geo = Geo::new(bounds);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.62,
            ..text_color
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.2);
        let grid_strong = Color::from_rgba(0.6, 0.7, 0.8, 0.42);
        let grid_y = Color::from_rgba(0.98, 0.72, 0.35, 0.16);
        let label = |frame: &mut S, s: String, p: Point, c: Color, ax| {
            frame.fill_text(Text {
                content: s,
                position: p,
                color: c,
                size: 10.5.into(),
                font: theme::MONO,
                align_x: ax,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        use iced::widget::text::Alignment as A;

        // Fondo del cerchio, appena più chiaro dello schermo.
        frame.fill(
            &Path::circle(geo.c, geo.r),
            Color::from_rgba(0.6, 0.7, 0.8, 0.035),
        );

        // Griglia delle ammettenze (specchiata rispetto al centro).
        if self.admittance {
            let stroke = Stroke::default().with_color(grid_y).with_width(1.0);
            for &r in &R_LINES {
                let (c, rad) = smith::r_circle(r);
                frame.stroke(&Path::circle(geo.pt(-c), rad as f32 * geo.r), stroke);
            }
            for &x in &X_LINES {
                for sx in [x, -x] {
                    frame.stroke(&x_arc(&geo, sx, true), stroke);
                }
            }
        }

        // Griglia delle impedenze.
        let stroke = Stroke::default().with_color(grid).with_width(1.0);
        for &r in &R_LINES {
            let (c, rad) = smith::r_circle(r);
            frame.stroke(
                &Path::circle(geo.pt(c), rad as f32 * geo.r),
                if r == 1.0 {
                    Stroke::default().with_color(grid_strong).with_width(1.0)
                } else {
                    stroke
                },
            );
            // Etichetta sull'asse reale, a sinistra del cerchio.
            let g = Complex::new((r - 1.0) / (r + 1.0), 0.0);
            label(
                frame,
                short(r),
                Point::new(geo.pt(g).x + 3.0, geo.c.y - 7.0),
                muted,
                A::Left,
            );
        }
        for &x in &X_LINES {
            for sx in [x, -x] {
                frame.stroke(
                    &x_arc(&geo, sx, false),
                    if x == 1.0 {
                        Stroke::default().with_color(grid_strong).with_width(1.0)
                    } else {
                        stroke
                    },
                );
                // Etichetta sul bordo, appena fuori dal cerchio.
                let g = smith::gamma(Complex::new(0.0, sx), 1.0);
                let p = geo.pt(g * 1.07);
                let ax = if g.re > 0.3 {
                    A::Left
                } else if g.re < -0.3 {
                    A::Right
                } else {
                    A::Center
                };
                label(
                    frame,
                    format!("{}j{}", if sx < 0.0 { "−" } else { "+" }, short(x)),
                    p,
                    muted,
                    ax,
                );
            }
        }
        // Asse reale e bordo.
        frame.stroke(
            &Path::line(
                Point::new(geo.c.x - geo.r, geo.c.y),
                Point::new(geo.c.x + geo.r, geo.c.y),
            ),
            Stroke::default().with_color(grid_strong).with_width(1.0),
        );
        frame.stroke(
            &Path::circle(geo.c, geo.r),
            Stroke::default()
                .with_color(Color {
                    a: 0.55,
                    ..text_color
                })
                .with_width(1.4),
        );
        label(
            frame,
            "0".into(),
            Point::new(geo.c.x - geo.r - 6.0, geo.c.y),
            muted,
            A::Right,
        );
        label(
            frame,
            "∞".into(),
            Point::new(geo.c.x + geo.r + 6.0, geo.c.y),
            muted,
            A::Left,
        );
        // Il centro: adattamento perfetto.
        frame.stroke(
            &Path::circle(geo.c, 3.0),
            Stroke::default().with_color(grid_strong).with_width(1.0),
        );

        // Zona instabile: una puntinatura rossa.
        if let Some(st) = self.unstable {
            let dot = Color::from_rgba(0.97, 0.44, 0.44, 0.55);
            let n = 48;
            for i in 0..=n {
                for j in 0..=n {
                    let g = Complex::new(
                        -1.0 + 2.0 * i as f64 / n as f64,
                        -1.0 + 2.0 * j as f64 / n as f64,
                    );
                    if g.abs() < 0.99 && !st.is_stable(g) {
                        frame.fill(&Path::circle(geo.pt(g), 1.3), dot);
                    }
                }
            }
        }

        // Cerchi sovrapposti, solo la parte dentro la carta.
        for c in &self.circles {
            let mut stroke = Stroke::default().with_color(c.color).with_width(1.6);
            if c.dashed {
                stroke.line_dash = canvas::LineDash {
                    segments: &[6.0, 4.0],
                    offset: 0,
                };
            }
            let n = 240;
            let pts: Vec<Complex> = (0..=n)
                .map(|i| {
                    c.center + Complex::polar(c.radius, i as f64 / n as f64 * std::f64::consts::TAU)
                })
                .collect();
            let path = Path::new(|b| {
                let mut pen = false;
                for g in &pts {
                    if g.abs() <= 1.0 {
                        if pen {
                            b.line_to(geo.pt(*g));
                        } else {
                            b.move_to(geo.pt(*g));
                            pen = true;
                        }
                    } else {
                        pen = false;
                    }
                }
            });
            frame.stroke(&path, stroke);
            // Etichetta nel punto del cerchio più vicino al centro della carta, se è
            // dentro.
            if !c.label.is_empty() {
                let toward = if c.center.abs() > 1e-9 {
                    c.center * (1.0 / c.center.abs())
                } else {
                    Complex::new(0.0, 1.0)
                };
                let near = c.center - toward * c.radius;
                let at = if near.abs() < 0.97 {
                    Some(near)
                } else {
                    pts.iter()
                        .copied()
                        .filter(|g| g.abs() < 0.9)
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                };
                if let Some(g) = at {
                    let p = geo.pt(g);
                    label(
                        frame,
                        c.label.clone(),
                        Point::new(p.x + 4.0, p.y - 8.0),
                        c.color,
                        A::Left,
                    );
                }
            }
        }

        // Cerchio a VSWR costante dell'ingresso.
        let input = self
            .paths
            .last()
            .and_then(|(_, p)| p.last().copied())
            .or(self.load)
            .filter(|_| self.vswr_circle);
        if let Some(g) = input {
            let rad = g.abs() as f32 * geo.r;
            if rad > 4.0 {
                frame.stroke(
                    &Path::circle(geo.c, rad),
                    Stroke {
                        line_dash: canvas::LineDash {
                            segments: &[4.0, 4.0],
                            offset: 0,
                        },
                        ..Stroke::default()
                            .with_color(Color {
                                a: 0.35,
                                ..text_color
                            })
                            .with_width(1.0)
                    },
                );
            }
        }

        // Traccia nella banda.
        if self.band.len() > 1 {
            let path = Path::new(|b| {
                for (i, g) in self.band.iter().enumerate() {
                    let p = geo.pt(*g);
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
            });
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(Color {
                        a: 0.9,
                        ..BAND_COLOR
                    })
                    .with_width(3.0)
                    .with_line_cap(canvas::LineCap::Round),
            );
        }

        // Percorsi degli elementi.
        for (kind, pts) in &self.paths {
            if pts.len() < 2 {
                continue;
            }
            let path = Path::new(|b| {
                for (i, g) in pts.iter().enumerate() {
                    let p = geo.pt(*g);
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
            });
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(kind_color(*kind))
                    .with_width(2.4)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_line_join(canvas::LineJoin::Round),
            );
        }
        // Punti intermedi numerati.
        for (i, (kind, pts)) in self.paths.iter().enumerate() {
            let Some(g) = pts.last() else { continue };
            let p = geo.pt(*g);
            let last = i + 1 == self.paths.len();
            frame.fill(
                &Path::circle(p, if last { 6.0 } else { 4.0 }),
                if last { INPUT_COLOR } else { kind_color(*kind) },
            );
            frame.stroke(
                &Path::circle(p, if last { 6.0 } else { 4.0 }),
                Stroke::default()
                    .with_color(theme::SCREEN_BG)
                    .with_width(1.5),
            );
            if !last {
                label(
                    frame,
                    format!("{}", i + 1),
                    Point::new(p.x + 8.0, p.y - 8.0),
                    text_color,
                    A::Left,
                );
            }
        }
        if let Some(g) = self.load {
            let p = geo.pt(g);
            frame.fill(&Path::circle(p, 6.0), LOAD_COLOR);
            frame.stroke(
                &Path::circle(p, 6.0),
                Stroke::default()
                    .with_color(theme::SCREEN_BG)
                    .with_width(1.5),
            );
        }

        for m in &self.markers {
            let p = geo.pt(m.at);
            frame.fill(&Path::circle(p, 5.5), m.color);
            frame.stroke(
                &Path::circle(p, 5.5),
                Stroke::default()
                    .with_color(theme::SCREEN_BG)
                    .with_width(1.5),
            );
            label(
                frame,
                m.label.clone(),
                Point::new(p.x + 9.0, p.y),
                text_color,
                A::Left,
            );
        }

        // Legenda.
        let mut y = 14.0;
        for &(c, s, dot) in &self.legend {
            let x = bounds.width - 14.0;
            if dot {
                frame.fill(&Path::circle(Point::new(x - 4.0, y), 4.0), c);
            } else {
                frame.stroke(
                    &Path::line(Point::new(x - 10.0, y), Point::new(x, y)),
                    Stroke::default().with_color(c).with_width(2.4),
                );
            }
            label(frame, s.into(), Point::new(x - 16.0, y), muted, A::Right);
            y += 16.0;
        }
        if self.admittance {
            frame.stroke(
                &Path::line(
                    Point::new(bounds.width - 24.0, y),
                    Point::new(bounds.width - 14.0, y),
                ),
                Stroke::default()
                    .with_color(Color { a: 0.6, ..grid_y })
                    .with_width(2.0),
            );
            label(
                frame,
                "griglia Y".into(),
                Point::new(bounds.width - 30.0, y),
                muted,
                A::Right,
            );
        }

        // Lettura sotto il mouse.
        let hover = state
            .hover
            .map(|p| (p, geo.gamma(p)))
            .filter(|(_, g)| g.abs() < 1.0);
        match hover {
            Some((p, g)) => {
                frame.stroke(
                    &Path::circle(p, 5.0),
                    Stroke::default().with_color(text_color).with_width(1.2),
                );
                let z = smith::impedance(g, self.z0);
                let zn = z * (1.0 / self.z0);
                let y = z.inv();
                let gabs = g.abs();
                frame.fill_rectangle(
                    Point::new(6.0, 4.0),
                    iced::Size::new(300.0, 88.0),
                    Color {
                        a: 0.78,
                        ..theme::SCREEN_BG
                    },
                );
                let lines = [
                    format!("z  = {:.3}  (normalizzata)", zn),
                    format!("Z  = {}", complex_si(z, "Ω")),
                    format!("Y  = {}", complex_si(y, "S")),
                    format!("Γ  = {:.3} ∠ {:.1}°", gabs, g.arg().to_degrees()),
                    format!(
                        "VSWR {:.2}   RL {:.1} dB",
                        smith::vswr(gabs),
                        smith::return_loss_db(gabs)
                    ),
                ];
                for (i, l) in lines.into_iter().enumerate() {
                    frame.fill_text(Text {
                        content: l,
                        position: Point::new(12.0, 12.0 + i as f32 * 16.0),
                        color: text_color,
                        size: 12.0.into(),
                        font: theme::MONO,
                        ..Text::default()
                    });
                }
            }
            None => {
                frame.fill_text(Text {
                    content: self.hint.into(),
                    position: Point::new(12.0, 12.0),
                    color: muted,
                    size: 12.0.into(),
                    font: theme::MONO,
                    ..Text::default()
                });
            }
        }
    }
}

impl canvas::Program<Message> for SmithChart {
    type State = State;

    fn update(
        &self,
        state: &mut State,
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
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let g = Geo::new(bounds).gamma(p);
                (g.abs() < 0.995)
                    .then(|| Action::publish((self.on_click)(g.re, g.im)).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        _state: &State,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            Some(p) if Geo::new(bounds).gamma(p).abs() < 0.995 => mouse::Interaction::Crosshair,
            _ => mouse::Interaction::default(),
        }
    }

    fn draw(
        &self,
        state: &State,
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

/// L'arco a reattanza costante `x`, dentro il cerchio unitario. Con `mirror` diventa
/// l'arco a suscettanza costante.
fn x_arc(geo: &Geo, x: f64, mirror: bool) -> Path {
    Path::new(|b| {
        for i in 0..=120 {
            // r da 0 a "infinito", più fitto vicino a zero.
            let t = i as f64 / 120.0;
            let r = (t / (1.0 - t + 1e-3)).powf(1.6) * 2.0;
            let mut g = smith::gamma(Complex::new(r, x), 1.0);
            if mirror {
                g = -g;
            }
            let p = geo.pt(g);
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
    })
}

crate::paintable!(SmithChart, State);
