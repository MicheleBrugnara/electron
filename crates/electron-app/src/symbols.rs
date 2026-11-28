//! Disegno dei simboli dei componenti (norma IEC, quella usata in Italia).
//!
//! Ogni simbolo è descritto in unità di griglia nel sistema locale del componente: i due
//! terminali stanno in (−2, 0) e (2, 0). La rotazione e la posizione vengono applicate da
//! [`Placement`].

use iced::widget::canvas::{path, Frame, Path, Stroke, Text};
use iced::{Color, Point, Radians};

use electron_core::{Component, ComponentKind, Rotation};

/// Trasforma le coordinate locali di un componente in coordinate dello schermo.
pub struct Placement {
    /// Centro del componente, in pixel.
    pub center: Point,
    /// Pixel per unità di griglia.
    pub unit: f32,
    pub rotation: Rotation,
}

impl Placement {
    pub fn point(&self, x: f32, y: f32) -> Point {
        let (rx, ry) = match self.rotation {
            Rotation::R0 => (x, y),
            Rotation::R90 => (-y, x),
            Rotation::R180 => (-x, -y),
            Rotation::R270 => (y, -x),
        };
        Point::new(
            self.center.x + rx * self.unit,
            self.center.y + ry * self.unit,
        )
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32) -> Path {
        Path::line(self.point(x1, y1), self.point(x2, y2))
    }

    fn polygon(&self, pts: &[(f32, f32)]) -> Path {
        Path::new(|b| {
            for (i, &(x, y)) in pts.iter().enumerate() {
                if i == 0 {
                    b.move_to(self.point(x, y));
                } else {
                    b.line_to(self.point(x, y));
                }
            }
            b.close();
        })
    }

    /// Angolo della rotazione, per gli archi.
    fn angle(&self) -> f32 {
        match self.rotation {
            Rotation::R0 => 0.0,
            Rotation::R90 => std::f32::consts::FRAC_PI_2,
            Rotation::R180 => std::f32::consts::PI,
            Rotation::R270 => -std::f32::consts::FRAC_PI_2,
        }
    }
}

/// Disegna il simbolo di un componente.
pub fn draw(frame: &mut Frame, c: &Component, p: &Placement, color: Color, width: f32) {
    let stroke = || Stroke::default().with_color(color).with_width(width);
    match &c.kind {
        ComponentKind::Ground => {
            frame.stroke(&p.line(0.0, 0.0, 0.0, 0.8), stroke());
            frame.stroke(&p.line(-0.9, 0.8, 0.9, 0.8), stroke());
            frame.stroke(&p.line(-0.55, 1.15, 0.55, 1.15), stroke());
            frame.stroke(&p.line(-0.2, 1.5, 0.2, 1.5), stroke());
        }
        ComponentKind::Resistor { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -1.2, 0.0), stroke());
            frame.stroke(&p.line(1.2, 0.0, 2.0, 0.0), stroke());
            frame.stroke(
                &p.polygon(&[(-1.2, -0.45), (1.2, -0.45), (1.2, 0.45), (-1.2, 0.45)]),
                stroke(),
            );
        }
        ComponentKind::Capacitor { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -0.25, 0.0), stroke());
            frame.stroke(&p.line(0.25, 0.0, 2.0, 0.0), stroke());
            frame.stroke(
                &p.line(-0.25, -0.9, -0.25, 0.9),
                stroke().with_width(width * 1.6),
            );
            frame.stroke(
                &p.line(0.25, -0.9, 0.25, 0.9),
                stroke().with_width(width * 1.6),
            );
        }
        ComponentKind::Inductor { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -1.2, 0.0), stroke());
            frame.stroke(&p.line(1.2, 0.0, 2.0, 0.0), stroke());
            let r = 0.3;
            let base = p.angle();
            for i in 0..4 {
                let cx = -1.2 + r + i as f32 * 2.0 * r;
                let arc = Path::new(|b| {
                    b.arc(path::Arc {
                        center: p.point(cx, 0.0),
                        radius: r * p.unit,
                        start_angle: Radians(std::f32::consts::PI + base),
                        end_angle: Radians(2.0 * std::f32::consts::PI + base),
                    })
                });
                frame.stroke(&arc, stroke());
            }
        }
        ComponentKind::VoltageSource { waveform } => {
            frame.stroke(&p.line(-2.0, 0.0, -1.0, 0.0), stroke());
            frame.stroke(&p.line(1.0, 0.0, 2.0, 0.0), stroke());
            frame.stroke(&Path::circle(p.point(0.0, 0.0), p.unit), stroke());
            match waveform {
                electron_core::Waveform::Dc(_) => {
                    // "+" verso il terminale 0, "−" verso il terminale 1.
                    let plus = p.point(-0.5, 0.0);
                    let s = 0.22 * p.unit;
                    frame.stroke(
                        &Path::line(
                            Point::new(plus.x - s, plus.y),
                            Point::new(plus.x + s, plus.y),
                        ),
                        stroke(),
                    );
                    frame.stroke(
                        &Path::line(
                            Point::new(plus.x, plus.y - s),
                            Point::new(plus.x, plus.y + s),
                        ),
                        stroke(),
                    );
                    let minus = p.point(0.5, 0.0);
                    frame.stroke(
                        &Path::line(
                            Point::new(minus.x - s, minus.y),
                            Point::new(minus.x + s, minus.y),
                        ),
                        stroke(),
                    );
                }
                electron_core::Waveform::Sine { .. } => {
                    // Una sinusoide dentro il cerchio (non ruota con il simbolo).
                    let c0 = p.point(0.0, 0.0);
                    let sine = Path::new(|b| {
                        for i in 0..=24 {
                            let t = i as f32 / 24.0;
                            let x = c0.x + (t - 0.5) * 1.2 * p.unit;
                            let y = c0.y - (t * std::f32::consts::TAU).sin() * 0.35 * p.unit;
                            if i == 0 {
                                b.move_to(Point::new(x, y));
                            } else {
                                b.line_to(Point::new(x, y));
                            }
                        }
                    });
                    frame.stroke(&sine, stroke());
                }
                electron_core::Waveform::Square { .. } => {
                    let c0 = p.point(0.0, 0.0);
                    let u = p.unit;
                    let sq = Path::new(|b| {
                        b.move_to(Point::new(c0.x - 0.6 * u, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x - 0.6 * u, c0.y - 0.3 * u));
                        b.line_to(Point::new(c0.x, c0.y - 0.3 * u));
                        b.line_to(Point::new(c0.x, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x + 0.6 * u, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x + 0.6 * u, c0.y - 0.3 * u));
                    });
                    frame.stroke(&sq, stroke());
                }
            }
        }
        ComponentKind::CurrentSource { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -1.0, 0.0), stroke());
            frame.stroke(&p.line(1.0, 0.0, 2.0, 0.0), stroke());
            frame.stroke(&Path::circle(p.point(0.0, 0.0), p.unit), stroke());
            // Freccia verso il terminale 0: la corrente esce da lì.
            frame.stroke(&p.line(0.55, 0.0, -0.4, 0.0), stroke());
            frame.fill(
                &p.polygon(&[(-0.6, 0.0), (-0.25, -0.25), (-0.25, 0.25)]),
                color,
            );
        }
        ComponentKind::Diode { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -0.6, 0.0), stroke());
            frame.stroke(&p.line(0.6, 0.0, 2.0, 0.0), stroke());
            frame.stroke(
                &p.polygon(&[(-0.6, -0.65), (-0.6, 0.65), (0.6, 0.0)]),
                stroke(),
            );
            frame.stroke(&p.line(0.6, -0.65, 0.6, 0.65), stroke());
        }
    }
}

/// Scrive un'etichetta (nome e valore) accanto al componente.
pub fn label(frame: &mut Frame, c: &Component, p: &Placement, lines: &[String], color: Color) {
    if matches!(c.kind, ComponentKind::Ground) {
        return;
    }
    // Sopra il simbolo se orizzontale, a destra se verticale.
    let vertical = matches!(c.rotation, Rotation::R90 | Rotation::R270);
    let size = (0.62 * p.unit).clamp(9.0, 16.0);
    for (i, line) in lines.iter().enumerate() {
        let (pos, align) = if vertical {
            (
                Point::new(
                    p.center.x + 1.3 * p.unit,
                    p.center.y + (i as f32 - (lines.len() as f32 - 1.0) / 2.0) * size * 1.25,
                ),
                iced::widget::text::Alignment::Left,
            )
        } else {
            (
                Point::new(
                    p.center.x,
                    p.center.y - 1.25 * p.unit - (lines.len() - 1 - i) as f32 * size * 1.25,
                ),
                iced::widget::text::Alignment::Center,
            )
        };
        frame.fill_text(Text {
            content: line.clone(),
            position: pos,
            color,
            size: size.into(),
            align_x: align,
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        });
    }
}
