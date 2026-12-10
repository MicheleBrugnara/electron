//! Le icone dell'interfaccia, disegnate a tratto come i simboli dello schema.
//!
//! Ogni icona è descritta su una griglia di 24 × 24 e scalata alla dimensione voluta, con
//! un tratto di 1,6 px: lo stesso stile per tutta l'applicazione.

use iced::widget::canvas::{self, path, Frame, Geometry, Path, Stroke};
use iced::{mouse, Color, Element, Length, Point, Radians, Rectangle, Renderer, Theme};

use crate::theme;

/// Le icone disponibili.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    New,
    Open,
    Save,
    Export,
    Undo,
    Redo,
    Select,
    Wire,
    Probe,
    Rotate,
    Delete,
    Currents,
    Sun,
    Moon,
    Help,
    Search,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    Close,
    Play,
    Book,
    Keyboard,
    Chip,
    Layers,
    Sparkle,
    Info,
    /// Antenna con le onde: l'area RF.
    Antenna,
    /// Carta di Smith stilizzata.
    Smith,
    /// Sinusoide in un cerchio, come il simbolo del generatore alternato: l'elettrotecnica.
    Sine,
    /// Tre fasori a 120°: il trifase.
    ThreePhase,
    /// Due cerchi intrecciati, il simbolo del trasformatore.
    Transformer,
    /// Cerchio con la M: il motore.
    Motor,
    /// Un interruttore modulare con la leva: le protezioni degli impianti.
    Breaker,
    /// Un foglio con il cartiglio in basso a destra: il PDF dello schema.
    Sheet,
    /// Il linguaggio a contatti del PLC: le due rotaie, un contatto e una bobina.
    Ladder,
    /// Un segnale campionato (steli sotto una sinusoide): l'area segnali.
    Wave,
    /// Un pannello fotovoltaico inclinato con il sole: impianti industriali e FV.
    Solar,
    /// La sezione di un coassiale: conduttore, dielettrico e schermo (linee di trasmissione).
    Cable,
    /// Una fibra con la luce che rimbalza nel nucleo (fibra ottica).
    Fiber,
}

/// Il colore di un'icona.
#[derive(Debug, Clone, Copy)]
pub enum Tone {
    /// Testo secondario: icone a riposo.
    Normal,
    /// Testo principale.
    Strong,
    /// Colore d'accento: strumento attivo.
    Accent,
    /// Testo sopra il colore d'accento.
    OnAccent,
    Danger,
    Muted,
    /// Sugli schermi scuri degli strumenti.
    Screen,
}

struct Icon {
    glyph: Glyph,
    tone: Tone,
}

/// Un'icona quadrata di `size` pixel.
pub fn icon<'a, M: 'a>(glyph: Glyph, size: f32, tone: Tone) -> Element<'a, M> {
    canvas(Icon { glyph, tone })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

fn canvas<M>(program: Icon) -> canvas::Canvas<Icon, M> {
    iced::widget::canvas(program)
}

impl<M> canvas::Program<M> for Icon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let color = match self.tone {
            Tone::Normal => t.text_2,
            Tone::Strong => t.text,
            Tone::Accent => t.accent,
            Tone::OnAccent => t.on_accent,
            Tone::Danger => t.danger,
            Tone::Muted => t.text_3,
            Tone::Screen => theme::SCREEN_TEXT,
        };
        let mut frame = Frame::new(renderer, bounds.size());
        let k = bounds.width.min(bounds.height) / 24.0;
        let width = (1.6 * k * 24.0 / 16.0).clamp(1.2, 2.2);
        draw(&mut frame, self.glyph, k, color, width);
        vec![frame.into_geometry()]
    }
}

/// Disegna l'icona `g` in un riquadro di 24·k pixel.
pub fn draw(frame: &mut Frame, g: Glyph, k: f32, color: Color, width: f32) {
    let p = |x: f32, y: f32| Point::new(x * k, y * k);
    let stroke = Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_cap(canvas::LineCap::Round)
        .with_line_join(canvas::LineJoin::Round);
    let poly = |pts: &[(f32, f32)], close: bool| {
        Path::new(|b| {
            for (i, &(x, y)) in pts.iter().enumerate() {
                if i == 0 {
                    b.move_to(p(x, y));
                } else {
                    b.line_to(p(x, y));
                }
            }
            if close {
                b.close();
            }
        })
    };
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| {
        Path::new(|b| {
            b.arc(path::Arc {
                center: p(cx, cy),
                radius: r * k,
                start_angle: Radians(a0.to_radians()),
                end_angle: Radians(a1.to_radians()),
            })
        })
    };
    let s = |path: Path, f: &mut Frame| f.stroke(&path, stroke);
    match g {
        Glyph::Ladder => {
            s(poly(&[(3.0, 4.0), (3.0, 20.0)], false), frame);
            s(poly(&[(21.0, 4.0), (21.0, 20.0)], false), frame);
            s(poly(&[(3.0, 12.0), (7.0, 12.0)], false), frame);
            s(poly(&[(7.0, 9.0), (7.0, 15.0)], false), frame);
            s(poly(&[(10.0, 9.0), (10.0, 15.0)], false), frame);
            s(poly(&[(10.0, 12.0), (13.0, 12.0)], false), frame);
            s(
                poly(
                    &[(14.5, 9.0), (13.5, 10.5), (13.5, 13.5), (14.5, 15.0)],
                    false,
                ),
                frame,
            );
            s(
                poly(
                    &[(16.5, 9.0), (17.5, 10.5), (17.5, 13.5), (16.5, 15.0)],
                    false,
                ),
                frame,
            );
            s(poly(&[(17.5, 12.0), (21.0, 12.0)], false), frame);
        }
        Glyph::Sheet => {
            s(
                poly(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0)], true),
                frame,
            );
            s(
                poly(&[(12.0, 19.0), (12.0, 15.0), (21.0, 15.0)], false),
                frame,
            );
            s(
                poly(
                    &[(6.0, 9.0), (10.0, 9.0), (10.0, 12.0), (15.0, 12.0)],
                    false,
                ),
                frame,
            );
        }
        Glyph::New => {
            s(
                poly(
                    &[
                        (14.0, 3.0),
                        (6.0, 3.0),
                        (6.0, 21.0),
                        (18.0, 21.0),
                        (18.0, 7.0),
                    ],
                    false,
                ),
                frame,
            );
            s(
                poly(&[(14.0, 3.0), (14.0, 7.0), (18.0, 7.0), (14.0, 3.0)], false),
                frame,
            );
            s(poly(&[(12.0, 11.0), (12.0, 17.0)], false), frame);
            s(poly(&[(9.0, 14.0), (15.0, 14.0)], false), frame);
        }
        Glyph::Open => {
            s(
                poly(
                    &[
                        (3.0, 19.0),
                        (3.0, 5.0),
                        (9.0, 5.0),
                        (11.0, 7.5),
                        (19.0, 7.5),
                        (19.0, 10.0),
                    ],
                    false,
                ),
                frame,
            );
            s(
                poly(
                    &[(3.0, 19.0), (6.5, 11.0), (21.5, 11.0), (18.0, 19.0)],
                    true,
                ),
                frame,
            );
        }
        Glyph::Save => {
            s(
                poly(
                    &[
                        (4.0, 4.0),
                        (16.5, 4.0),
                        (20.0, 7.5),
                        (20.0, 20.0),
                        (4.0, 20.0),
                    ],
                    true,
                ),
                frame,
            );
            s(
                poly(&[(8.0, 4.0), (8.0, 9.0), (15.0, 9.0), (15.0, 4.0)], false),
                frame,
            );
            s(
                poly(
                    &[(7.5, 20.0), (7.5, 14.0), (16.5, 14.0), (16.5, 20.0)],
                    false,
                ),
                frame,
            );
        }
        Glyph::Export => {
            s(
                poly(
                    &[
                        (9.0, 5.0),
                        (5.0, 5.0),
                        (5.0, 19.0),
                        (19.0, 19.0),
                        (19.0, 15.0),
                    ],
                    false,
                ),
                frame,
            );
            s(poly(&[(11.0, 13.0), (20.0, 4.0)], false), frame);
            s(
                poly(&[(14.0, 4.0), (20.0, 4.0), (20.0, 10.0)], false),
                frame,
            );
        }
        Glyph::Undo | Glyph::Redo => {
            let m = |x: f32| if g == Glyph::Undo { x } else { 24.0 - x };
            s(
                poly(&[(m(8.0), 5.0), (m(4.0), 9.0), (m(8.0), 13.0)], false),
                frame,
            );
            let curve = Path::new(|b| {
                b.move_to(p(m(4.0), 9.0));
                b.line_to(p(m(14.5), 9.0));
                b.bezier_curve_to(p(m(18.5), 9.0), p(m(20.5), 12.0), p(m(20.5), 14.5));
                b.bezier_curve_to(p(m(20.5), 17.0), p(m(18.5), 19.5), p(m(14.5), 19.5));
                b.line_to(p(m(10.0), 19.5));
            });
            s(curve, frame);
        }
        Glyph::Select => {
            let arrow = poly(
                &[
                    (6.0, 3.5),
                    (6.0, 19.0),
                    (10.0, 15.2),
                    (12.8, 21.0),
                    (15.4, 19.8),
                    (12.7, 14.2),
                    (18.0, 14.2),
                ],
                true,
            );
            frame.fill(&arrow, Color { a: 0.18, ..color });
            s(arrow, frame);
        }
        Glyph::Wire => {
            s(
                poly(
                    &[(5.0, 19.0), (5.0, 12.0), (19.0, 12.0), (19.0, 5.0)],
                    false,
                ),
                frame,
            );
            frame.fill(&Path::circle(p(5.0, 19.0), 2.2 * k), color);
            frame.fill(&Path::circle(p(19.0, 5.0), 2.2 * k), color);
        }
        Glyph::Probe => {
            // Il puntale di una sonda: corpo inclinato e punta.
            s(poly(&[(3.5, 20.5), (8.0, 16.0)], false), frame);
            s(
                poly(&[(8.0, 13.0), (11.0, 16.0), (20.0, 7.0), (17.0, 4.0)], true),
                frame,
            );
            s(poly(&[(14.0, 10.0), (16.5, 12.5)], false), frame);
            frame.fill(&Path::circle(p(3.5, 20.5), 1.6 * k), color);
        }
        Glyph::Rotate => {
            s(arc(12.0, 12.0, 7.5, -60.0, 220.0), frame);
            s(poly(&[(16.0, 2.5), (16.0, 6.6), (20.0, 6.6)], false), frame);
        }
        Glyph::Delete => {
            s(poly(&[(4.0, 6.5), (20.0, 6.5)], false), frame);
            s(
                poly(&[(9.0, 6.5), (9.0, 3.5), (15.0, 3.5), (15.0, 6.5)], false),
                frame,
            );
            s(
                poly(&[(6.0, 6.5), (7.0, 20.5), (17.0, 20.5), (18.0, 6.5)], false),
                frame,
            );
            s(poly(&[(10.0, 10.5), (10.0, 16.5)], false), frame);
            s(poly(&[(14.0, 10.5), (14.0, 16.5)], false), frame);
        }
        Glyph::Currents => {
            // Un filo con i puntini della corrente e la freccia del verso.
            s(poly(&[(3.0, 12.0), (21.0, 12.0)], false), frame);
            for x in [5.5, 10.5, 15.5] {
                frame.fill(&Path::circle(p(x, 12.0), 1.9 * k), color);
            }
            s(
                poly(&[(17.0, 7.0), (21.0, 12.0), (17.0, 17.0)], false),
                frame,
            );
        }
        Glyph::Sun => {
            s(Path::circle(p(12.0, 12.0), 4.0 * k), frame);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (c, sn) = (a.cos(), a.sin());
                s(
                    poly(
                        &[
                            (12.0 + 7.0 * c, 12.0 + 7.0 * sn),
                            (12.0 + 9.5 * c, 12.0 + 9.5 * sn),
                        ],
                        false,
                    ),
                    frame,
                );
            }
        }
        Glyph::Moon => {
            let moon = Path::new(|b| {
                b.move_to(p(19.5, 14.5));
                b.bezier_curve_to(p(15.0, 16.5), p(8.0, 12.5), p(10.5, 4.0));
                b.bezier_curve_to(p(5.5, 5.5), p(3.5, 11.0), p(5.5, 15.5));
                b.bezier_curve_to(p(8.0, 20.5), p(16.0, 21.5), p(19.5, 14.5));
            });
            s(moon, frame);
        }
        Glyph::Help => {
            s(Path::circle(p(12.0, 12.0), 9.0 * k), frame);
            let q = Path::new(|b| {
                b.move_to(p(9.3, 9.5));
                b.bezier_curve_to(p(9.3, 6.0), p(14.8, 6.0), p(14.8, 9.3));
                b.bezier_curve_to(p(14.8, 11.6), p(12.0, 11.8), p(12.0, 14.0));
            });
            s(q, frame);
            frame.fill(&Path::circle(p(12.0, 17.2), 1.2 * k), color);
        }
        Glyph::Search => {
            s(Path::circle(p(10.5, 10.5), 6.5 * k), frame);
            s(poly(&[(15.5, 15.5), (20.5, 20.5)], false), frame);
        }
        Glyph::ChevronRight => s(poly(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], false), frame),
        Glyph::ChevronDown => s(poly(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)], false), frame),
        Glyph::ChevronUp => s(
            poly(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)], false),
            frame,
        ),
        Glyph::Close => {
            s(poly(&[(6.0, 6.0), (18.0, 18.0)], false), frame);
            s(poly(&[(18.0, 6.0), (6.0, 18.0)], false), frame);
        }
        Glyph::Play => {
            let tri = poly(&[(7.0, 4.5), (19.0, 12.0), (7.0, 19.5)], true);
            frame.fill(&tri, color);
            s(tri, frame);
        }
        Glyph::Book => {
            s(poly(&[(12.0, 6.0), (12.0, 20.0)], false), frame);
            s(
                poly(
                    &[
                        (12.0, 6.0),
                        (8.0, 4.5),
                        (3.0, 4.5),
                        (3.0, 18.5),
                        (8.0, 18.5),
                        (12.0, 20.0),
                    ],
                    false,
                ),
                frame,
            );
            s(
                poly(
                    &[
                        (12.0, 6.0),
                        (16.0, 4.5),
                        (21.0, 4.5),
                        (21.0, 18.5),
                        (16.0, 18.5),
                        (12.0, 20.0),
                    ],
                    false,
                ),
                frame,
            );
        }
        Glyph::Keyboard => {
            s(
                Path::rounded_rectangle(
                    p(2.5, 6.0),
                    iced::Size::new(19.0 * k, 12.0 * k),
                    (2.0 * k).into(),
                ),
                frame,
            );
            for (x, y) in [(6.0, 10.0), (10.0, 10.0), (14.0, 10.0), (18.0, 10.0)] {
                frame.fill(&Path::circle(p(x, y), 1.0 * k), color);
            }
            s(poly(&[(7.5, 14.5), (16.5, 14.5)], false), frame);
        }
        Glyph::Chip => {
            s(
                Path::rounded_rectangle(
                    p(6.0, 6.0),
                    iced::Size::new(12.0 * k, 12.0 * k),
                    (1.5 * k).into(),
                ),
                frame,
            );
            for v in [9.5, 14.5] {
                s(poly(&[(v, 2.5), (v, 6.0)], false), frame);
                s(poly(&[(v, 18.0), (v, 21.5)], false), frame);
                s(poly(&[(2.5, v), (6.0, v)], false), frame);
                s(poly(&[(18.0, v), (21.5, v)], false), frame);
            }
        }
        Glyph::Layers => {
            s(
                poly(&[(12.0, 3.5), (21.0, 8.0), (12.0, 12.5), (3.0, 8.0)], true),
                frame,
            );
            s(
                poly(&[(3.0, 12.0), (12.0, 16.5), (21.0, 12.0)], false),
                frame,
            );
            s(
                poly(&[(3.0, 16.0), (12.0, 20.5), (21.0, 16.0)], false),
                frame,
            );
        }
        Glyph::Sparkle => {
            let star = Path::new(|b| {
                b.move_to(p(12.0, 3.0));
                b.quadratic_curve_to(p(13.0, 11.0), p(21.0, 12.0));
                b.quadratic_curve_to(p(13.0, 13.0), p(12.0, 21.0));
                b.quadratic_curve_to(p(11.0, 13.0), p(3.0, 12.0));
                b.quadratic_curve_to(p(11.0, 11.0), p(12.0, 3.0));
            });
            frame.fill(&star, Color { a: 0.18, ..color });
            s(star, frame);
        }
        Glyph::Antenna => {
            s(poly(&[(12.0, 10.0), (12.0, 21.0)], false), frame);
            s(poly(&[(8.0, 21.0), (16.0, 21.0)], false), frame);
            frame.fill(&Path::circle(p(12.0, 9.0), 1.6 * k), color);
            s(arc(12.0, 9.0, 4.5, 140.0, 220.0), frame);
            s(arc(12.0, 9.0, 4.5, -40.0, 40.0), frame);
            s(arc(12.0, 9.0, 8.0, 145.0, 215.0), frame);
            s(arc(12.0, 9.0, 8.0, -35.0, 35.0), frame);
        }
        Glyph::Smith => {
            s(Path::circle(p(12.0, 12.0), 9.0 * k), frame);
            s(Path::circle(p(15.0, 12.0), 6.0 * k), frame);
            s(poly(&[(3.0, 12.0), (21.0, 12.0)], false), frame);
            s(arc(21.0, 3.0, 9.0, 90.0, 180.0), frame);
            s(arc(21.0, 21.0, 9.0, 180.0, 270.0), frame);
        }
        Glyph::Sine => {
            s(Path::circle(p(12.0, 12.0), 9.0 * k), frame);
            let wave: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let x = 6.0 + 12.0 * i as f32 / 24.0;
                    let y = 12.0 - 3.6 * (std::f32::consts::TAU * i as f32 / 24.0).sin();
                    (x, y)
                })
                .collect();
            s(poly(&wave, false), frame);
        }
        Glyph::ThreePhase => {
            for a in [90.0f32, 210.0, 330.0] {
                let (x, y) = (
                    12.0 + 8.5 * a.to_radians().cos(),
                    13.0 - 8.5 * a.to_radians().sin(),
                );
                s(poly(&[(12.0, 13.0), (x, y)], false), frame);
                frame.fill(&Path::circle(p(x, y), 1.5 * k), color);
            }
        }
        Glyph::Transformer => {
            s(Path::circle(p(9.0, 12.0), 6.0 * k), frame);
            s(Path::circle(p(15.0, 12.0), 6.0 * k), frame);
        }
        Glyph::Motor => {
            s(Path::circle(p(12.0, 12.0), 9.0 * k), frame);
            s(
                poly(
                    &[
                        (8.0, 16.0),
                        (8.0, 8.0),
                        (12.0, 13.0),
                        (16.0, 8.0),
                        (16.0, 16.0),
                    ],
                    false,
                ),
                frame,
            );
        }
        Glyph::Breaker => {
            s(
                poly(&[(7.0, 4.0), (17.0, 4.0), (17.0, 20.0), (7.0, 20.0)], true),
                frame,
            );
            s(
                poly(
                    &[(10.0, 8.0), (14.0, 8.0), (14.0, 13.0), (10.0, 13.0)],
                    true,
                ),
                frame,
            );
            s(poly(&[(12.0, 1.5), (12.0, 4.0)], false), frame);
            s(poly(&[(12.0, 20.0), (12.0, 22.5)], false), frame);
            s(poly(&[(10.0, 16.5), (14.0, 16.5)], false), frame);
        }
        Glyph::Solar => {
            // Il pannello in prospettiva, con la griglia delle celle.
            s(
                poly(
                    &[(4.0, 20.0), (8.0, 11.0), (21.0, 11.0), (17.0, 20.0)],
                    true,
                ),
                frame,
            );
            s(poly(&[(6.0, 15.5), (19.0, 15.5)], false), frame);
            s(poly(&[(10.5, 20.0), (14.5, 11.0)], false), frame);
            // Il sole in alto a sinistra.
            s(Path::circle(p(6.0, 5.0), 2.2 * k), frame);
            s(poly(&[(10.0, 5.0), (11.5, 5.0)], false), frame);
            s(poly(&[(6.0, 9.0), (6.0, 9.5)], false), frame);
            s(poly(&[(9.0, 2.0), (10.0, 1.0)], false), frame);
        }
        Glyph::Wave => {
            let wave: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let x = 3.0 + 18.0 * i as f32 / 24.0;
                    (
                        x,
                        12.0 - 6.0 * (std::f32::consts::TAU * i as f32 / 24.0).sin(),
                    )
                })
                .collect();
            s(poly(&wave, false), frame);
            for i in [0, 3, 6, 9, 12, 15, 18, 21, 24] {
                let x = 3.0 + 18.0 * i as f32 / 24.0;
                let y = 12.0 - 6.0 * (std::f32::consts::TAU * i as f32 / 24.0).sin();
                frame.fill(&Path::circle(p(x, y), 1.3 * k), color);
            }
            s(poly(&[(2.0, 20.5), (22.0, 20.5)], false), frame);
        }
        Glyph::Cable => {
            s(Path::circle(p(12.0, 12.0), 9.0 * k), frame);
            s(Path::circle(p(12.0, 12.0), 5.5 * k), frame);
            frame.fill(&Path::circle(p(12.0, 12.0), 2.0 * k), color);
        }
        Glyph::Fiber => {
            s(poly(&[(2.0, 7.0), (22.0, 7.0)], false), frame);
            s(poly(&[(2.0, 17.0), (22.0, 17.0)], false), frame);
            s(
                poly(
                    &[
                        (2.0, 12.0),
                        (6.0, 8.5),
                        (11.0, 15.5),
                        (16.0, 8.5),
                        (21.0, 15.5),
                    ],
                    false,
                ),
                frame,
            );
        }
        Glyph::Info => {
            s(Path::circle(p(12.0, 12.0), 9.0 * k), frame);
            s(poly(&[(12.0, 11.0), (12.0, 17.0)], false), frame);
            frame.fill(&Path::circle(p(12.0, 7.8), 1.2 * k), color);
        }
    }
}
