//! L'oscilloscopio: mostra fino a due tracce del transitorio su una griglia a divisioni.

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Theme};

use electron_core::units::format_si;

use crate::export::Surface;
use crate::Message;

/// Una traccia da disegnare.
pub struct Trace {
    pub label: String,
    pub values: Vec<f64>,
    pub color: Color,
}

pub struct Scope {
    pub time: Vec<f64>,
    pub traces: Vec<Trace>,
}

const DIV_X: usize = 10;
const DIV_Y: usize = 8;

/// Arrotonda una scala a 1, 2 o 5 per una potenza di dieci, come gli oscilloscopi veri.
pub fn nice_step(raw: f64) -> f64 {
    if raw.is_nan() || raw <= 0.0 || !raw.is_finite() {
        return 1.0;
    }
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    let n = if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    };
    n * p
}

impl Scope {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        _state: &(),
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let bg = crate::theme::SCREEN_BG;
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg);

        let margin_top = 26.0;
        let plot = Rectangle {
            x: 8.0,
            y: margin_top,
            width: bounds.width - 16.0,
            height: bounds.height - margin_top - 8.0,
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.16);
        let axis = Color::from_rgba(0.6, 0.7, 0.8, 0.4);
        for i in 0..=DIV_X {
            let x = plot.x + plot.width * i as f32 / DIV_X as f32;
            let c = if i == DIV_X / 2 { axis } else { grid };
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke::default().with_color(c).with_width(1.0),
            );
        }
        for j in 0..=DIV_Y {
            let y = plot.y + plot.height * j as f32 / DIV_Y as f32;
            let c = if j == DIV_Y / 2 { axis } else { grid };
            frame.stroke(
                &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                Stroke::default().with_color(c).with_width(1.0),
            );
        }

        let text_color = crate::theme::SCREEN_TEXT;
        if self.traces.is_empty() || self.time.len() < 2 {
            frame.fill_text(Text {
                content: "Posiziona le sonde con lo strumento Sonda e avvia il transitorio".into(),
                position: Point::new(plot.x + 8.0, 6.0),
                color: Color {
                    a: 0.7,
                    ..text_color
                },
                size: 13.0.into(),
                ..Text::default()
            });
            return;
        }

        let t0 = self.time[0];
        let t1 = *self.time.last().unwrap();
        // L'asse dei tempi copre esattamente la durata simulata.
        let t_span = (t1 - t0).max(1e-15);
        let t_div = t_span / DIV_X as f64;

        // Scala verticale comune, centrata sul valor medio tra minimo e massimo.
        let (lo, hi) = self
            .traces
            .iter()
            .flat_map(|t| t.values.iter().copied())
            .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let span = (hi - lo).max(1e-12);
        let v_div = nice_step(span * 1.1 / DIV_Y as f64);
        let mid = ((hi + lo) / 2.0 / v_div).round() * v_div;
        let v_lo = mid - v_div * DIV_Y as f64 / 2.0;

        let to_screen = |t: f64, v: f64| {
            Point::new(
                plot.x + ((t - t0) / t_span) as f32 * plot.width,
                plot.y + plot.height - ((v - v_lo) / (v_div * DIV_Y as f64)) as f32 * plot.height,
            )
        };

        for trace in &self.traces {
            let path = Path::new(|b| {
                for (i, (&t, &v)) in self.time.iter().zip(&trace.values).enumerate() {
                    let p = to_screen(t, v);
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
            });
            frame.with_save(|f| {
                f.stroke(
                    &path,
                    Stroke::default().with_color(trace.color).with_width(1.6),
                );
            });
        }

        let mut x = plot.x;
        let header = format!(
            "{}/div   {}/div   centro {}",
            format_si(t_div, "s"),
            format_si(v_div, "V"),
            format_si(mid, "V")
        );
        frame.fill_text(Text {
            content: header,
            position: Point::new(x, 6.0),
            color: Color {
                a: 0.85,
                ..text_color
            },
            size: 13.0.into(),
            font: crate::theme::MONO,
            ..Text::default()
        });
        x = plot.x + plot.width;
        for trace in self.traces.iter().rev() {
            let w = trace.label.chars().count() as f32 * 7.5 + 12.0;
            x -= w;
            frame.fill_text(Text {
                content: trace.label.clone(),
                position: Point::new(x, 6.0),
                color: trace.color,
                size: 13.0.into(),
                font: crate::theme::MONO,
                ..Text::default()
            });
        }
    }
}

impl canvas::Program<Message> for Scope {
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

#[cfg(test)]
mod tests {
    use super::nice_step;

    #[test]
    fn scale_1_2_5() {
        assert_eq!(nice_step(0.13), 0.2);
        assert_eq!(nice_step(3.0), 5.0);
        assert_eq!(nice_step(7.0), 10.0);
        assert!((nice_step(0.0009) - 0.001).abs() < 1e-15);
    }
}

crate::paintable!(Scope, ());
