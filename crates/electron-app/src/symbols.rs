//! Disegno dei simboli dei componenti (norma IEC, quella usata in Italia).
//!
//! Ogni simbolo è descritto in unità di griglia nel sistema locale del componente: i due
//! terminali stanno in (−2, 0) e (2, 0). La rotazione e la posizione vengono applicate da
//! [`Placement`].

use iced::widget::canvas::{path, Path, Stroke, Text};

use crate::export::Surface;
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

    fn polygon_open(&self, pts: &[(f32, f32)]) -> Path {
        Path::new(|b| {
            for (i, &(x, y)) in pts.iter().enumerate() {
                if i == 0 {
                    b.move_to(self.point(x, y));
                } else {
                    b.line_to(self.point(x, y));
                }
            }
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
pub fn draw<S: Surface>(frame: &mut S, c: &Component, p: &Placement, color: Color, width: f32) {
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
        ComponentKind::Potentiometer { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -1.2, 0.0), stroke());
            frame.stroke(&p.line(1.2, 0.0, 2.0, 0.0), stroke());
            frame.stroke(
                &p.polygon(&[(-1.2, -0.45), (1.2, -0.45), (1.2, 0.45), (-1.2, 0.45)]),
                stroke(),
            );
            // Il cursore: una freccia che scende sul resistore.
            frame.stroke(&p.line(0.0, -2.0, 0.0, -0.95), stroke());
            frame.fill(
                &p.polygon(&[(0.0, -0.5), (-0.28, -1.0), (0.28, -1.0)]),
                color,
            );
        }
        ComponentKind::Switch { closed } => {
            frame.stroke(&p.line(-2.0, 0.0, -1.0, 0.0), stroke());
            frame.stroke(&p.line(1.0, 0.0, 2.0, 0.0), stroke());
            let r = 0.16 * p.unit;
            frame.fill(&Path::circle(p.point(-1.0, 0.0), r), color);
            frame.stroke(&Path::circle(p.point(1.0, 0.0), r), stroke());
            if *closed {
                frame.stroke(&p.line(-1.0, 0.0, 0.9, -0.12), stroke());
            } else {
                frame.stroke(&p.line(-1.0, 0.0, 0.85, -0.85), stroke());
            }
        }
        ComponentKind::Lamp { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -0.9, 0.0), stroke());
            frame.stroke(&p.line(0.9, 0.0, 2.0, 0.0), stroke());
            frame.stroke(&Path::circle(p.point(0.0, 0.0), 0.9 * p.unit), stroke());
            let d = 0.9 * std::f32::consts::FRAC_1_SQRT_2;
            frame.stroke(&p.line(-d, -d, d, d), stroke());
            frame.stroke(&p.line(-d, d, d, -d), stroke());
        }
        ComponentKind::Battery { .. } => {
            // Due celle: piastra lunga (+) e corta e spessa (−).
            frame.stroke(&p.line(-2.0, 0.0, -0.55, 0.0), stroke());
            frame.stroke(&p.line(0.55, 0.0, 2.0, 0.0), stroke());
            for x in [-0.55, 0.15] {
                frame.stroke(&p.line(x, -0.85, x, 0.85), stroke());
                frame.stroke(
                    &p.line(x + 0.4, -0.42, x + 0.4, 0.42),
                    stroke().with_width(width * 2.0),
                );
            }
            frame.stroke(&p.line(-0.15, 0.0, 0.15, 0.0), stroke());
            // Il segno + accanto al polo positivo.
            frame.stroke(&p.line(-1.25, -0.6, -0.85, -0.6), stroke());
            frame.stroke(&p.line(-1.05, -0.8, -1.05, -0.4), stroke());
        }
        ComponentKind::Ammeter | ComponentKind::Voltmeter => {
            frame.stroke(&p.line(-2.0, 0.0, -1.0, 0.0), stroke());
            frame.stroke(&p.line(1.0, 0.0, 2.0, 0.0), stroke());
            frame.stroke(&Path::circle(p.point(0.0, 0.0), p.unit), stroke());
            let letter = if matches!(c.kind, ComponentKind::Ammeter) {
                "A"
            } else {
                "V"
            };
            big_text(frame, p, 0.0, 0.0, letter, color);
            // Il + sul terminale rosso.
            frame.stroke(&p.line(-1.55, -0.55, -1.15, -0.55), stroke());
            frame.stroke(&p.line(-1.35, -0.75, -1.35, -0.35), stroke());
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
                electron_core::Waveform::Triangle { .. } => {
                    let c0 = p.point(0.0, 0.0);
                    let u = p.unit;
                    let tri = Path::new(|b| {
                        b.move_to(Point::new(c0.x - 0.6 * u, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x - 0.3 * u, c0.y - 0.3 * u));
                        b.line_to(Point::new(c0.x, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x + 0.3 * u, c0.y - 0.3 * u));
                        b.line_to(Point::new(c0.x + 0.6 * u, c0.y + 0.3 * u));
                    });
                    frame.stroke(&tri, stroke());
                }
                electron_core::Waveform::Sawtooth { .. } => {
                    let c0 = p.point(0.0, 0.0);
                    let u = p.unit;
                    let saw = Path::new(|b| {
                        b.move_to(Point::new(c0.x - 0.6 * u, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x, c0.y - 0.3 * u));
                        b.line_to(Point::new(c0.x, c0.y + 0.3 * u));
                        b.line_to(Point::new(c0.x + 0.6 * u, c0.y - 0.3 * u));
                        b.line_to(Point::new(c0.x + 0.6 * u, c0.y + 0.3 * u));
                    });
                    frame.stroke(&saw, stroke());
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
        ComponentKind::Bjt { model } => {
            frame.stroke(&Path::circle(p.point(0.25, 0.0), 1.45 * p.unit), stroke());
            frame.stroke(&p.line(-2.0, 0.0, -0.5, 0.0), stroke());
            frame.stroke(
                &p.line(-0.5, -0.9, -0.5, 0.9),
                stroke().with_width(width * 1.6),
            );
            frame.stroke(&p.line(-0.5, -0.4, 1.0, -1.2), stroke());
            frame.stroke(&p.line(1.0, -1.2, 1.0, -2.0), stroke());
            frame.stroke(&p.line(-0.5, 0.4, 1.0, 1.2), stroke());
            frame.stroke(&p.line(1.0, 1.2, 1.0, 2.0), stroke());
            // Freccia sull'emettitore: uscente nell'NPN, entrante nel PNP.
            let (dx, dy) = (1.5f32, 0.8f32);
            let len = dx.hypot(dy);
            let (ux, uy) = (dx / len, dy / len);
            let (tip_t, dir) = match model.polarity {
                electron_core::BjtPolarity::Npn => (0.85, 1.0),
                electron_core::BjtPolarity::Pnp => (0.2, -1.0),
            };
            let tip = (-0.5 + tip_t * dx, 0.4 + tip_t * dy);
            let back = (tip.0 - dir * 0.5 * ux, tip.1 - dir * 0.5 * uy);
            let (nx, ny) = (-uy * 0.25, ux * 0.25);
            frame.fill(
                &p.polygon(&[tip, (back.0 + nx, back.1 + ny), (back.0 - nx, back.1 - ny)]),
                color,
            );
            if model.darlington.is_some() {
                // Darlington: la base del secondo transistor interno, sotto la prima.
                frame.stroke(
                    &p.line(-0.05, -0.6, -0.05, 0.6),
                    stroke().with_width(width * 1.6),
                );
                frame.stroke(&p.line(-0.05, -0.1, 0.9, -0.75), stroke());
            }
        }
        ComponentKind::Mosfet { model } => {
            frame.stroke(&Path::circle(p.point(0.25, 0.0), 1.45 * p.unit), stroke());
            frame.stroke(&p.line(-2.0, 0.0, -0.75, 0.0), stroke());
            frame.stroke(&p.line(-0.75, -0.8, -0.75, 0.8), stroke());
            for (y0, y1) in [(-0.95, -0.45), (-0.25, 0.25), (0.45, 0.95)] {
                frame.stroke(
                    &p.line(-0.35, y0, -0.35, y1),
                    stroke().with_width(width * 1.4),
                );
            }
            frame.stroke(&p.line(-0.35, -0.7, 1.0, -0.7), stroke());
            frame.stroke(&p.line(1.0, -0.7, 1.0, -2.0), stroke());
            frame.stroke(&p.line(-0.35, 0.7, 1.0, 0.7), stroke());
            frame.stroke(&p.line(1.0, 0.7, 1.0, 2.0), stroke());
            frame.stroke(&p.line(-0.35, 0.0, 1.0, 0.0), stroke());
            frame.stroke(&p.line(1.0, 0.0, 1.0, 0.7), stroke());
            // Freccia sul substrato: verso il canale nel canale N, verso l'esterno nel P.
            let (tip, back) = match model.channel {
                electron_core::MosChannel::N => (-0.25, 0.3),
                electron_core::MosChannel::P => (0.4, -0.15),
            };
            frame.fill(
                &p.polygon(&[(tip, 0.0), (back, -0.22), (back, 0.22)]),
                color,
            );
        }
        ComponentKind::OpAmp { .. } => {
            frame.stroke(
                &p.polygon(&[(-2.0, -2.0), (-2.0, 2.0), (2.2, 0.0)]),
                stroke(),
            );
            frame.stroke(&p.line(-3.0, -1.0, -2.0, -1.0), stroke());
            frame.stroke(&p.line(-3.0, 1.0, -2.0, 1.0), stroke());
            frame.stroke(&p.line(2.2, 0.0, 3.0, 0.0), stroke());
            // "−" sull'ingresso invertente, "+" su quello non invertente.
            frame.stroke(&p.line(-1.75, -1.0, -1.25, -1.0), stroke());
            frame.stroke(&p.line(-1.75, 1.0, -1.25, 1.0), stroke());
            frame.stroke(&p.line(-1.5, 0.75, -1.5, 1.25), stroke());
        }
        ComponentKind::Diode { .. } => {
            frame.stroke(&p.line(-2.0, 0.0, -0.6, 0.0), stroke());
            frame.stroke(&p.line(0.6, 0.0, 2.0, 0.0), stroke());
            frame.stroke(
                &p.polygon(&[(-0.6, -0.65), (-0.6, 0.65), (0.6, 0.0)]),
                stroke(),
            );
            frame.stroke(&p.line(0.6, -0.65, 0.6, 0.65), stroke());
            match diode_style(&c.kind) {
                DiodeStyle::Zener => {
                    // Barra del catodo con le "ali" piegate.
                    frame.stroke(&p.line(0.6, -0.65, 0.3, -0.85), stroke());
                    frame.stroke(&p.line(0.6, 0.65, 0.9, 0.85), stroke());
                }
                DiodeStyle::Schottky => {
                    // Barra del catodo a "S".
                    frame.stroke(
                        &p.polygon_open(&[(0.3, -0.45), (0.3, -0.65), (0.6, -0.65)]),
                        stroke(),
                    );
                    frame.stroke(
                        &p.polygon_open(&[(0.6, 0.65), (0.9, 0.65), (0.9, 0.45)]),
                        stroke(),
                    );
                }
                DiodeStyle::Led => {
                    // Due frecce che escono: la luce emessa.
                    for dx in [-0.35, 0.25] {
                        let (x0, y0) = (dx, -0.95);
                        let (x1, y1) = (dx + 0.55, -1.5);
                        frame.stroke(&p.line(x0, y0, x1, y1), stroke());
                        frame.fill(
                            &p.polygon(&[
                                (x1 + 0.08, y1 - 0.08),
                                (x1 - 0.28, y1 + 0.02),
                                (x1 - 0.02, y1 + 0.28),
                            ]),
                            color,
                        );
                    }
                }
                DiodeStyle::Normal => {}
            }
        }
        ComponentKind::Regulator { model } => {
            frame.stroke(
                &p.polygon(&[(-2.0, -1.3), (2.0, -1.3), (2.0, 1.3), (-2.0, 1.3)]),
                stroke(),
            );
            frame.stroke(&p.line(-3.0, 0.0, -2.0, 0.0), stroke());
            frame.stroke(&p.line(2.0, 0.0, 3.0, 0.0), stroke());
            frame.stroke(&p.line(0.0, 1.3, 0.0, 2.0), stroke());
            let reference = if model.adjustable { "ADJ" } else { "GND" };
            pin_text(frame, p, -1.35, 0.0, "IN", color);
            pin_text(frame, p, 1.2, 0.0, "OUT", color);
            pin_text(frame, p, 0.0, 0.8, reference, color);
        }
        ComponentKind::GateDriver { model } => {
            frame.stroke(
                &p.polygon(&[(-2.0, -1.5), (-2.0, 1.5), (1.6, 0.0)]),
                stroke(),
            );
            frame.stroke(&p.line(-3.0, 0.0, -2.0, 0.0), stroke());
            if model.inverting {
                frame.stroke(&Path::circle(p.point(1.85, 0.0), 0.25 * p.unit), stroke());
                frame.stroke(&p.line(2.1, 0.0, 3.0, 0.0), stroke());
            } else {
                frame.stroke(&p.line(1.6, 0.0, 3.0, 0.0), stroke());
            }
            // Massa dal lato inferiore del triangolo.
            frame.stroke(&p.line(0.0, 2.0 / 3.0, 0.0, 2.0), stroke());
        }
        ComponentKind::LogicGate { function, .. } => {
            use electron_core::GateFunction as F;
            // Simbolo IEC: rettangolo con la funzione scritta dentro, pallino se negata.
            frame.stroke(
                &p.polygon(&[(-1.5, -1.6), (1.5, -1.6), (1.5, 1.6), (-1.5, 1.6)]),
                stroke(),
            );
            if function.inputs() == 1 {
                frame.stroke(&p.line(-3.0, 0.0, -1.5, 0.0), stroke());
            } else {
                frame.stroke(&p.line(-3.0, -1.0, -1.5, -1.0), stroke());
                frame.stroke(&p.line(-3.0, 1.0, -1.5, 1.0), stroke());
            }
            let negated = matches!(function, F::Not | F::SchmittNot | F::Nand | F::Nor);
            if negated {
                frame.stroke(&Path::circle(p.point(1.8, 0.0), 0.3 * p.unit), stroke());
                frame.stroke(&p.line(2.1, 0.0, 3.0, 0.0), stroke());
            } else {
                frame.stroke(&p.line(1.5, 0.0, 3.0, 0.0), stroke());
            }
            let sign = match function {
                F::And | F::Nand => "&",
                F::Or | F::Nor => "≥1",
                F::Xor => "=1",
                F::Not | F::SchmittNot => "1",
            };
            let y = if *function == F::SchmittNot {
                -0.5
            } else {
                0.0
            };
            big_text(frame, p, 0.0, y, sign, color);
            if *function == F::SchmittNot {
                // Il ciclo d'isteresi.
                let h = [
                    (-0.6, 0.9),
                    (0.2, 0.9),
                    (0.2, 0.3),
                    (0.6, 0.3),
                    (-0.2, 0.3),
                    (-0.2, 0.9),
                ];
                let path = Path::new(|b| {
                    for (i, &(x, y)) in h.iter().enumerate() {
                        if i == 0 {
                            b.move_to(p.point(x, y));
                        } else {
                            b.line_to(p.point(x, y));
                        }
                    }
                });
                frame.stroke(&path, stroke());
            }
        }
        ComponentKind::FlipFlop { .. } => {
            frame.stroke(
                &p.polygon(&[(-1.8, -2.0), (1.8, -2.0), (1.8, 2.0), (-1.8, 2.0)]),
                stroke(),
            );
            frame.stroke(&p.line(-3.0, -1.0, -1.8, -1.0), stroke());
            frame.stroke(&p.line(-3.0, 1.0, -1.8, 1.0), stroke());
            frame.stroke(&p.line(1.8, -1.0, 3.0, -1.0), stroke());
            frame.stroke(&p.line(1.8, 1.0, 3.0, 1.0), stroke());
            // Triangolo del fronte sul clock.
            frame.stroke(
                &Path::new(|b| {
                    b.move_to(p.point(-1.8, 0.65));
                    b.line_to(p.point(-1.3, 1.0));
                    b.line_to(p.point(-1.8, 1.35));
                }),
                stroke(),
            );
            pin_text(frame, p, -1.3, -1.0, "D", color);
            pin_text(frame, p, -0.75, 1.0, "C", color);
            pin_text(frame, p, 1.3, -1.0, "Q", color);
            pin_text(frame, p, 1.3, 1.0, "Q̄", color);
        }
        ComponentKind::Timer { .. } => {
            frame.stroke(
                &p.polygon(&[(-2.8, -3.0), (2.8, -3.0), (2.8, 3.0), (-2.8, 3.0)]),
                stroke(),
            );
            frame.stroke(&p.line(0.0, -4.0, 0.0, -3.0), stroke());
            frame.stroke(&p.line(0.0, 3.0, 0.0, 4.0), stroke());
            for y in [-2.0, 0.0, 2.0] {
                frame.stroke(&p.line(-4.0, y, -2.8, y), stroke());
            }
            frame.stroke(&p.line(2.8, 0.0, 4.0, 0.0), stroke());
            pin_text(frame, p, 0.0, -2.5, "VCC", color);
            pin_text(frame, p, 0.0, 2.5, "GND", color);
            pin_text(frame, p, -2.0, -2.0, "DIS", color);
            pin_text(frame, p, -2.0, 0.0, "THR", color);
            pin_text(frame, p, -1.9, 2.0, "TRIG", color);
            pin_text(frame, p, 2.0, 0.0, "OUT", color);
            big_text(frame, p, 0.2, -0.9, "555", color);
        }
        ComponentKind::LogicOutput { .. } => {
            // Il pin di un circuito integrato: un rettangolo con un impulso digitale.
            frame.stroke(&p.line(-2.0, 0.0, -1.0, 0.0), stroke());
            frame.stroke(&p.line(1.0, 0.0, 2.0, 0.0), stroke());
            frame.stroke(
                &p.polygon(&[(-1.0, -0.8), (1.0, -0.8), (1.0, 0.8), (-1.0, 0.8)]),
                stroke(),
            );
            let c0 = p.point(0.0, 0.0);
            let u = p.unit;
            let pulse = Path::new(|b| {
                b.move_to(Point::new(c0.x - 0.6 * u, c0.y + 0.3 * u));
                b.line_to(Point::new(c0.x - 0.25 * u, c0.y + 0.3 * u));
                b.line_to(Point::new(c0.x - 0.25 * u, c0.y - 0.3 * u));
                b.line_to(Point::new(c0.x + 0.25 * u, c0.y - 0.3 * u));
                b.line_to(Point::new(c0.x + 0.25 * u, c0.y + 0.3 * u));
                b.line_to(Point::new(c0.x + 0.6 * u, c0.y + 0.3 * u));
            });
            frame.stroke(&pulse, stroke());
            // Pallino sul lato del pin d'uscita (terminale 0).
            frame.fill(&Path::circle(p.point(-1.0, 0.0), 0.15 * p.unit), color);
        }
    }
}

/// Il tipo di simbolo di un diodo, ricavato dal componente di catalogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiodeStyle {
    Normal,
    Zener,
    Schottky,
    Led,
}

pub fn diode_style(kind: &ComponentKind) -> DiodeStyle {
    let ComponentKind::Diode { model } = kind else {
        return DiodeStyle::Normal;
    };
    if model.is_zener() {
        return DiodeStyle::Zener;
    }
    let part = electron_core::catalog::code_of(kind).and_then(|code| {
        electron_core::catalog::diodes()
            .into_iter()
            .find(|p| p.code == code)
    });
    match part {
        Some(p) if p.code.starts_with("LED") => DiodeStyle::Led,
        Some(p) if p.description.contains("Schottky") => DiodeStyle::Schottky,
        _ => DiodeStyle::Normal,
    }
}

/// Il riquadro occupato dal simbolo (terminali compresi), in unità di griglia nel sistema
/// locale: (x minimo, x massimo, y minimo, y massimo).
pub fn extent(kind: &ComponentKind) -> (f32, f32, f32, f32) {
    match kind {
        ComponentKind::Ground => (-1.0, 1.0, 0.0, 1.6),
        ComponentKind::Bjt { .. } | ComponentKind::Mosfet { .. } => (-2.0, 1.7, -2.0, 2.0),
        ComponentKind::OpAmp { .. } => (-3.0, 3.0, -2.0, 2.0),
        ComponentKind::Regulator { .. } => (-3.0, 3.0, -1.3, 2.0),
        ComponentKind::GateDriver { .. } => (-3.0, 3.0, -1.5, 2.0),
        ComponentKind::LogicGate { .. } => (-3.0, 3.0, -1.6, 1.6),
        ComponentKind::FlipFlop { .. } => (-3.0, 3.0, -2.0, 2.0),
        ComponentKind::Timer { .. } => (-4.0, 4.0, -4.0, 4.0),
        ComponentKind::VoltageSource { .. } | ComponentKind::CurrentSource { .. } => {
            (-2.0, 2.0, -1.0, 1.0)
        }
        ComponentKind::Diode { .. } => (-2.0, 2.0, -1.5, 0.9),
        ComponentKind::Potentiometer { .. } => (-2.0, 2.0, -2.0, 0.9),
        ComponentKind::Lamp { .. } | ComponentKind::Ammeter | ComponentKind::Voltmeter => {
            (-2.0, 2.0, -1.0, 1.0)
        }
        _ => (-2.0, 2.0, -0.9, 0.9),
    }
}

/// Scritta grande al centro di un simbolo, come la funzione di una porta logica.
fn big_text<S: Surface>(frame: &mut S, p: &Placement, x: f32, y: f32, text: &str, color: Color) {
    frame.fill_text(Text {
        content: text.to_string(),
        position: p.point(x, y),
        color,
        size: (0.85 * p.unit).clamp(6.0, 22.0).into(),
        font: crate::theme::SANS_MEDIUM,
        align_x: iced::widget::text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

/// Piccola scritta dentro un simbolo (non ruota con il componente).
fn pin_text<S: Surface>(frame: &mut S, p: &Placement, x: f32, y: f32, text: &str, color: Color) {
    frame.fill_text(Text {
        content: text.to_string(),
        position: p.point(x, y),
        color,
        size: (0.42 * p.unit).clamp(5.0, 12.0).into(),
        font: crate::theme::SANS,
        align_x: iced::widget::text::Alignment::Center,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

/// Scrive un'etichetta (nome e valore) accanto al componente.
pub fn label<S: Surface>(
    frame: &mut S,
    c: &Component,
    p: &Placement,
    lines: &[String],
    color: Color,
    secondary: Color,
) {
    if matches!(c.kind, ComponentKind::Ground) {
        return;
    }
    let size = (0.62 * p.unit).clamp(9.0, 16.0);
    // Componenti a tre terminali: etichetta in alto a destra, fuori dal simbolo.
    if matches!(
        c.kind,
        ComponentKind::Bjt { .. }
            | ComponentKind::Mosfet { .. }
            | ComponentKind::OpAmp { .. }
            | ComponentKind::Regulator { .. }
            | ComponentKind::GateDriver { .. }
            | ComponentKind::LogicGate { .. }
            | ComponentKind::FlipFlop { .. }
            | ComponentKind::Timer { .. }
    ) {
        let extent = match c.kind {
            ComponentKind::Timer { .. } => 3.4,
            ComponentKind::FlipFlop { .. } => 2.6,
            ComponentKind::OpAmp { .. }
            | ComponentKind::Regulator { .. }
            | ComponentKind::GateDriver { .. }
            | ComponentKind::LogicGate { .. } => 2.2,
            _ => 1.8,
        };
        for (i, line) in lines.iter().enumerate() {
            frame.fill_text(Text {
                content: line.clone(),
                position: Point::new(
                    p.center.x + extent * p.unit,
                    p.center.y - extent * p.unit + i as f32 * size * 1.25,
                ),
                color: if i == 0 { color } else { secondary },
                size: size.into(),
                font: if i == 0 {
                    crate::theme::SANS_SEMIBOLD
                } else {
                    crate::theme::SANS
                },
                align_x: iced::widget::text::Alignment::Left,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        }
        return;
    }
    // Sopra il simbolo se orizzontale, a destra se verticale.
    let vertical = matches!(c.rotation, Rotation::R90 | Rotation::R270);
    // Il cursore del potenziometro esce da un lato: l'etichetta va dall'altro.
    let wiper_side = match (&c.kind, c.rotation) {
        (ComponentKind::Potentiometer { .. }, Rotation::R90) => -1.0,
        (ComponentKind::Potentiometer { .. }, Rotation::R270) => 1.0,
        _ => 0.0,
    };
    for (i, line) in lines.iter().enumerate() {
        let (pos, align) = if vertical && wiper_side < 0.0 {
            (
                Point::new(
                    p.center.x - 1.3 * p.unit,
                    p.center.y + (i as f32 - (lines.len() as f32 - 1.0) / 2.0) * size * 1.25,
                ),
                iced::widget::text::Alignment::Right,
            )
        } else if vertical {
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
            color: if i == 0 { color } else { secondary },
            font: if i == 0 {
                crate::theme::SANS_SEMIBOLD
            } else {
                crate::theme::SANS
            },
            size: size.into(),
            align_x: align,
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        });
    }
}
