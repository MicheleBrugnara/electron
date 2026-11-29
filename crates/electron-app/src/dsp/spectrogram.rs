//! Lo spettrogramma: il tempo in orizzontale, la frequenza in verticale, l'ampiezza a
//! colori.

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::widget::text::Alignment as A;
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

use electron_dsp::spectrum::Stft;

use super::chart::nice_step;
use super::zplane::heat_color;
use super::{hz, num_short};
use crate::{theme, Message};

pub struct Spectrogram {
    pub stft: Stft,
    pub fs: f64,
    /// La durata totale del segnale, in secondi.
    pub duration: f64,
    /// La gamma dinamica mostrata, in dB sotto il massimo.
    pub range_db: f64,
    pub header: String,
}

#[derive(Default)]
pub struct SpecState {
    hover: Option<Point>,
}

impl canvas::Program<Message> for Spectrogram {
    type State = SpecState;

    fn update(
        &self,
        state: &mut SpecState,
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
        state: &SpecState,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.7,
            ..text_color
        };
        let label = |f: &mut Frame, s: String, p: Point, c: Color, ax: A| {
            f.fill_text(Text {
                content: s,
                position: p,
                color: c,
                size: 11.0.into(),
                font: theme::MONO,
                align_x: ax,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        let plot = Rectangle {
            x: 62.0,
            y: 28.0,
            width: (bounds.width - 62.0 - 54.0).max(10.0),
            height: (bounds.height - 28.0 - 24.0).max(10.0),
        };
        let frames = &self.stft.frames;
        let nbins = frames.first().map_or(0, |f| f.len());
        let fny = self.fs / 2.0;
        let top = frames
            .iter()
            .flat_map(|f| f.iter())
            .fold(f64::MIN, |m, v| m.max(*v));
        if !frames.is_empty() && nbins > 1 {
            // Al più una cella ogni 2 pixel: si prende il massimo dei bin raccolti.
            let cols = frames.len().min((plot.width / 2.0) as usize).max(1);
            let rows = nbins.min((plot.height / 2.0) as usize).max(1);
            let cw = plot.width / cols as f32;
            let rh = plot.height / rows as f32;
            let t_of = |c: f64| c / self.fs;
            for ci in 0..cols {
                // I tratti che cadono in questa colonna (per istante centrale).
                let t0 = self.duration * ci as f64 / cols as f64;
                let t1 = self.duration * (ci + 1) as f64 / cols as f64;
                let idx: Vec<usize> = (0..frames.len())
                    .filter(|k| {
                        let t = t_of(self.stft.centers[*k]);
                        t >= t0 && t < t1
                    })
                    .collect();
                let idx = if idx.is_empty() {
                    // Colonna senza tratti: il più vicino.
                    let tm = 0.5 * (t0 + t1);
                    match (0..frames.len()).min_by(|a, b| {
                        (t_of(self.stft.centers[*a]) - tm)
                            .abs()
                            .total_cmp(&(t_of(self.stft.centers[*b]) - tm).abs())
                    }) {
                        Some(k) => vec![k],
                        None => continue,
                    }
                } else {
                    idx
                };
                for ri in 0..rows {
                    let b0 = ri * nbins / rows;
                    let b1 = ((ri + 1) * nbins / rows).max(b0 + 1);
                    let mut v = f64::MIN;
                    for k in &idx {
                        for &x in &frames[*k][b0..b1.min(nbins)] {
                            v = v.max(x);
                        }
                    }
                    let t = ((v - (top - self.range_db)) / self.range_db) as f32;
                    frame.fill_rectangle(
                        Point::new(
                            plot.x + ci as f32 * cw,
                            plot.y + plot.height - (ri + 1) as f32 * rh,
                        ),
                        Size::new(cw + 0.5, rh + 0.5),
                        heat_color(t),
                    );
                }
            }
        }
        // Assi.
        let grid = Color::from_rgba(0.85, 0.9, 1.0, 0.18);
        let xs = nice_step(self.duration, (plot.width / 90.0).max(2.0) as f64);
        let mut v = 0.0;
        while v <= self.duration + xs * 1e-6 {
            let x = plot.x + (v / self.duration) as f32 * plot.width;
            frame.stroke(
                &Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            label(
                &mut frame,
                format!("{} s", num_short(v)),
                Point::new(x, plot.y + plot.height + 12.0),
                muted,
                A::Center,
            );
            v += xs;
        }
        let ys = nice_step(fny, (plot.height / 40.0).max(2.0) as f64);
        let mut v = 0.0;
        while v <= fny + ys * 1e-6 {
            let y = plot.y + plot.height - (v / fny) as f32 * plot.height;
            frame.stroke(
                &Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            label(
                &mut frame,
                hz(v),
                Point::new(plot.x - 6.0, y),
                muted,
                A::Right,
            );
            v += ys;
        }
        // La scala dei colori.
        let bx = plot.x + plot.width + 14.0;
        let steps = 40;
        for k in 0..steps {
            let t = k as f32 / (steps - 1) as f32;
            let h = plot.height / steps as f32;
            frame.fill_rectangle(
                Point::new(bx, plot.y + plot.height - (k + 1) as f32 * h),
                Size::new(10.0, h + 0.5),
                heat_color(t),
            );
        }
        label(
            &mut frame,
            format!("{}", top.round()),
            Point::new(bx + 14.0, plot.y + 4.0),
            muted,
            A::Left,
        );
        label(
            &mut frame,
            format!("{}", (top - self.range_db).round()),
            Point::new(bx + 14.0, plot.y + plot.height - 4.0),
            muted,
            A::Left,
        );
        frame.fill_text(Text {
            content: super::fit(&self.header, bounds.width - 20.0),
            position: Point::new(10.0, 7.0),
            color: Color {
                a: 0.85,
                ..text_color
            },
            size: 12.0.into(),
            font: theme::MONO,
            ..Text::default()
        });

        if let Some(h) = state.hover {
            if plot.contains(h) && !frames.is_empty() && nbins > 1 {
                let t = (h.x - plot.x) as f64 / plot.width as f64 * self.duration;
                let f = (plot.y + plot.height - h.y) as f64 / plot.height as f64 * fny;
                let k = (0..frames.len())
                    .min_by(|a, b| {
                        (self.stft.centers[*a] / self.fs - t)
                            .abs()
                            .total_cmp(&(self.stft.centers[*b] / self.fs - t).abs())
                    })
                    .unwrap_or(0);
                let b = ((f / self.fs * self.stft.nfft as f64).round() as usize).min(nbins - 1);
                let lines = [
                    format!("t = {} s", num_short(t)),
                    format!("f = {}", hz(f)),
                    format!("{} dB", num_short(frames[k][b])),
                ];
                let w =
                    lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * 7.0 + 16.0;
                let hgt = 16.0 * lines.len() as f32 + 8.0;
                let pos = Point::new(
                    if h.x + 14.0 + w < bounds.width {
                        h.x + 14.0
                    } else {
                        h.x - 14.0 - w
                    },
                    (h.y + 14.0).min(bounds.height - hgt - 4.0),
                );
                frame.fill(
                    &Path::rounded_rectangle(pos, Size::new(w, hgt), 4.0.into()),
                    Color::from_rgba(0.08, 0.1, 0.14, 0.94),
                );
                for (i, l) in lines.into_iter().enumerate() {
                    label(
                        &mut frame,
                        l,
                        Point::new(pos.x + 8.0, pos.y + 12.0 + 16.0 * i as f32),
                        text_color,
                        A::Left,
                    );
                }
            }
        }
        vec![frame.into_geometry()]
    }
}
