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

/// Una mappa tempo-frequenza: lo spettrogramma (STFT) o lo scalogramma (CWT).
pub struct Spectrogram {
    /// Una colonna per istante, una riga per frequenza, in dB.
    pub frames: Vec<Vec<f64>>,
    /// L'istante di ogni colonna, in secondi, crescente.
    pub times: Vec<f64>,
    /// La frequenza di ogni riga, in hertz, crescente.
    pub freqs: Vec<f64>,
    /// L'asse delle frequenze mostrato.
    pub f_range: (f64, f64),
    /// Asse delle frequenze logaritmico (per lo scalogramma).
    pub log_f: bool,
    /// La durata totale del segnale, in secondi.
    pub duration: f64,
    /// La gamma dinamica mostrata, in dB sotto il massimo.
    pub range_db: f64,
    /// Il cono d'influenza: per ogni riga, la mezza durata (s) vicino ai bordi in cui
    /// il valore risente dell'inizio e della fine del segnale.
    pub coi: Option<Vec<f64>>,
    pub header: String,
}

impl Spectrogram {
    /// Dallo spettrogramma della STFT.
    pub fn from_stft(stft: Stft, fs: f64, duration: f64, range_db: f64, header: String) -> Self {
        let nbins = stft.frames.first().map_or(0, |f| f.len());
        Spectrogram {
            times: stft.centers.iter().map(|c| c / fs).collect(),
            freqs: (0..nbins)
                .map(|k| k as f64 * fs / stft.nfft as f64)
                .collect(),
            frames: stft.frames,
            f_range: (0.0, fs / 2.0),
            log_f: false,
            duration,
            range_db,
            coi: None,
            header,
        }
    }

    /// Da 0 a 1 lungo l'asse verticale.
    fn f_to_unit(&self, f: f64) -> f64 {
        let (a, b) = self.f_range;
        if self.log_f {
            (f.max(1e-12).ln() - a.ln()) / (b.ln() - a.ln())
        } else {
            (f - a) / (b - a)
        }
    }

    fn unit_to_f(&self, u: f64) -> f64 {
        let (a, b) = self.f_range;
        if self.log_f {
            (a.ln() + u * (b.ln() - a.ln())).exp()
        } else {
            a + u * (b - a)
        }
    }

    /// L'indice della riga più vicina a `f`.
    fn nearest_row(&self, f: f64) -> usize {
        let i = self.freqs.partition_point(|v| *v < f);
        if i == 0 {
            0
        } else if i >= self.freqs.len() {
            self.freqs.len() - 1
        } else if (self.freqs[i] - f).abs() < (f - self.freqs[i - 1]).abs() {
            i
        } else {
            i - 1
        }
    }

    fn nearest_col(&self, t: f64) -> usize {
        let i = self.times.partition_point(|v| *v < t);
        if i == 0 {
            0
        } else if i >= self.times.len() {
            self.times.len() - 1
        } else if (self.times[i] - t).abs() < (t - self.times[i - 1]).abs() {
            i
        } else {
            i - 1
        }
    }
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
        let frames = &self.frames;
        let nbins = frames.first().map_or(0, |f| f.len());
        let top = frames
            .iter()
            .flat_map(|f| f.iter())
            .fold(f64::MIN, |m, v| m.max(*v));
        let ok = !frames.is_empty() && nbins > 1 && self.freqs.len() == nbins;
        if ok {
            // Al più una cella ogni 2 pixel: si prende il massimo dei valori raccolti.
            let cols = frames.len().min((plot.width / 2.0) as usize).max(1);
            let rows = (plot.height / 2.0) as usize;
            let rows = if self.log_f { rows } else { rows.min(nbins) }.max(1);
            let cw = plot.width / cols as f32;
            let rh = plot.height / rows as f32;
            let row_bins: Vec<(usize, usize)> = (0..rows)
                .map(|ri| {
                    let fa = self.unit_to_f(ri as f64 / rows as f64);
                    let fb = self.unit_to_f((ri + 1) as f64 / rows as f64);
                    let b0 = self.freqs.partition_point(|v| *v < fa);
                    let b1 = self.freqs.partition_point(|v| *v < fb);
                    if b1 > b0 {
                        (b0, b1)
                    } else {
                        let k = self.nearest_row(0.5 * (fa + fb));
                        (k, k + 1)
                    }
                })
                .collect();
            for ci in 0..cols {
                let t0 = self.duration * ci as f64 / cols as f64;
                let t1 = self.duration * (ci + 1) as f64 / cols as f64;
                let k0 = self.times.partition_point(|v| *v < t0);
                let k1 = self.times.partition_point(|v| *v < t1);
                let (k0, k1) = if k1 > k0 {
                    (k0, k1)
                } else {
                    let k = self.nearest_col(0.5 * (t0 + t1));
                    (k, k + 1)
                };
                for (ri, (b0, b1)) in row_bins.iter().enumerate() {
                    let mut v = f64::MIN;
                    for f in &frames[k0..k1] {
                        for &x in &f[*b0..(*b1).min(nbins)] {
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
            // Il cono d'influenza: si velano i bordi.
            if let Some(coi) = &self.coi {
                let veil = Color::from_rgba(0.04, 0.05, 0.08, 0.55);
                for (ri, (b0, _)) in row_bins.iter().enumerate() {
                    let hw = coi.get(*b0).copied().unwrap_or(0.0);
                    let w = ((hw / self.duration) as f32 * plot.width).min(plot.width / 2.0);
                    let y = plot.y + plot.height - (ri + 1) as f32 * rh;
                    frame.fill_rectangle(Point::new(plot.x, y), Size::new(w, rh + 0.5), veil);
                    frame.fill_rectangle(
                        Point::new(plot.x + plot.width - w, y),
                        Size::new(w, rh + 0.5),
                        veil,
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
        let y_of = |f: f64| plot.y + plot.height - self.f_to_unit(f) as f32 * plot.height;
        let mut ticks = Vec::new();
        let (fa, fb) = self.f_range;
        if self.log_f {
            let mut dec = 10f64.powf(fa.log10().floor());
            while dec <= fb {
                for m in [1.0, 2.0, 5.0] {
                    let v = dec * m;
                    if v >= fa * 0.999 && v <= fb * 1.001 {
                        ticks.push(v);
                    }
                }
                dec *= 10.0;
            }
        } else {
            let ys = nice_step(fb - fa, (plot.height / 40.0).max(2.0) as f64);
            let mut v = (fa / ys).ceil() * ys;
            while v <= fb + ys * 1e-6 {
                ticks.push(v);
                v += ys;
            }
        }
        for v in ticks {
            let y = y_of(v);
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
            format!("{}", top.round() + 0.0),
            Point::new(bx + 14.0, plot.y + 4.0),
            muted,
            A::Left,
        );
        label(
            &mut frame,
            format!("{}", (top - self.range_db).round() + 0.0),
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
            if plot.contains(h) && ok {
                let t = (h.x - plot.x) as f64 / plot.width as f64 * self.duration;
                let f = self.unit_to_f((plot.y + plot.height - h.y) as f64 / plot.height as f64);
                let k = self.nearest_col(t);
                let b = self.nearest_row(f);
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
