//! Esportazione dei grafici e degli schemi in PNG, SVG e PDF.

pub mod dialog;
pub mod report;
pub mod schematic;
mod surface;

pub use surface::{Recorder, Surface};

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Event, Geometry};
use iced::widget::{button, container, row, text};
use iced::{Element, Length, Rectangle, Renderer, Size, Theme};

use electron_doc as doc;

use crate::icons::{self, Glyph, Tone};
use crate::{theme, Message};

/// Dimensioni con cui si esporta un grafico, in pixel logici: abbastanza larghe per una
/// pagina A4 e con le scritte leggibili.
pub const CHART_SIZE: Size = Size::new(1200.0, 640.0);

/// Il formato del file, ricavato dall'estensione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Svg,
    Pdf,
}

impl Format {
    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("svg") => Format::Svg,
            Some("pdf") => Format::Pdf,
            _ => Format::Png,
        }
    }
}

/// Registra un disegno chiamando `paint` su un [`Recorder`] delle dimensioni date.
pub fn record(size: Size, paint: impl FnOnce(&mut Recorder, Rectangle)) -> doc::Drawing {
    let mut r = Recorder::new(size);
    paint(&mut r, Rectangle::new(iced::Point::ORIGIN, size));
    r.drawing
}

/// I byte del file nel formato richiesto. Il PNG è a doppia risoluzione, il PDF ha una
/// pagina grande quanto il disegno (un pixel = 0,75 punti, come nei browser).
pub fn encode(d: &doc::Drawing, format: Format, title: &str) -> Result<Vec<u8>, String> {
    match format {
        Format::Png => doc::png::to_bytes(d, 2.0, None),
        Format::Svg => Ok(doc::svg::to_string(d, "px").into_bytes()),
        Format::Pdf => Ok(doc::pdf::document(
            std::slice::from_ref(d),
            0.75,
            &doc::pdf::Info {
                title: title.to_string(),
                ..doc::pdf::Info::default()
            },
        )),
    }
}

/// Scrive il disegno nel file; il formato segue l'estensione.
pub fn save(d: &doc::Drawing, path: &Path, title: &str) -> Result<(), String> {
    let bytes = encode(d, Format::from_path(path), title)?;
    std::fs::write(path, bytes).map_err(|e| format!("Impossibile scrivere {}: {e}", path.display()))
}

/// Un grafico che si sa disegnare su una superficie qualsiasi.
pub trait Paint: Send + Sync {
    fn paint_to(&self, r: &mut Recorder, bounds: Rectangle, theme: &Theme);
}

/// Implementa [`Paint`] per un grafico con un metodo `paint` e uno stato con `Default`.
#[macro_export]
macro_rules! paintable {
    ($t:ty, $state:ty) => {
        impl $crate::export::Paint for $t {
            fn paint_to(
                &self,
                r: &mut $crate::export::Recorder,
                bounds: iced::Rectangle,
                theme: &iced::Theme,
            ) {
                let state = <$state>::default();
                self.paint(r, &state, theme, bounds, iced::mouse::Cursor::Unavailable);
            }
        }
    };
}

struct Inner<P> {
    program: P,
    name: String,
    /// Le dimensioni con cui il grafico è stato disegnato l'ultima volta sullo schermo.
    size: Mutex<Size>,
}

/// Un grafico condiviso tra il canvas e il pulsante "Esporta".
pub struct Shared<P>(Arc<Inner<P>>);

impl<P: canvas::Program<Message> + Paint> canvas::Program<Message> for Shared<P> {
    type State = P::State;

    fn update(
        &self,
        state: &mut P::State,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<canvas::Action<Message>> {
        self.0.program.update(state, event, bounds, cursor)
    }

    fn draw(
        &self,
        state: &P::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        if let Ok(mut s) = self.0.size.lock() {
            *s = bounds.size();
        }
        self.debug_export(&self.0.name, theme);
        self.0.program.draw(state, renderer, theme, bounds, cursor)
    }

    fn mouse_interaction(
        &self,
        state: &P::State,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> iced::mouse::Interaction {
        self.0.program.mouse_interaction(state, bounds, cursor)
    }
}

impl<P: canvas::Program<Message> + Paint> Shared<P> {
    /// Per le prove: con ELECTRON_ESPORTA_GRAFICI=cartella ogni grafico mostrato viene salvato
    /// una volta in PNG, SVG e PDF in quella cartella.
    fn debug_export(&self, name: &str, theme: &Theme) {
        static DONE: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let Ok(dir) = std::env::var("ELECTRON_ESPORTA_GRAFICI") else {
            return;
        };
        let Ok(mut done) = DONE.lock() else { return };
        if done.iter().any(|n| n == name) {
            return;
        }
        done.push(name.to_string());
        let d = self.0.drawing(theme);
        for ext in ["png", "svg", "pdf"] {
            let path = Path::new(&dir).join(format!("{name}.{ext}"));
            if let Err(e) = save(&d, &path, name) {
                eprintln!("{e}");
            }
        }
    }
}

/// Un grafico da esportare: il nome proposto per il file e chi lo disegna.
#[derive(Clone)]
pub struct ChartJob {
    pub name: String,
    source: Arc<dyn Source>,
}

impl std::fmt::Debug for ChartJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ChartJob({})", self.name)
    }
}

trait Source: Send + Sync {
    fn drawing(&self, theme: &Theme) -> doc::Drawing;
}

impl<P: Paint> Source for Inner<P> {
    fn drawing(&self, theme: &Theme) -> doc::Drawing {
        let mut size = self.size.lock().map(|s| *s).unwrap_or(Size::ZERO);
        if size.width < 50.0 || size.height < 50.0 {
            size = CHART_SIZE;
        }
        record(size, |r, b| self.program.paint_to(r, b, theme))
    }
}

impl ChartJob {
    /// Il disegno del grafico con le dimensioni che ha sullo schermo.
    pub fn drawing(&self, theme: &Theme) -> doc::Drawing {
        self.source.drawing(theme)
    }
}

/// Un grafico con il pulsante "Esporta" nell'angolo in alto a destra.
pub fn chart<'a, P>(
    program: P,
    name: &str,
    width: impl Into<Length>,
    height: impl Into<Length>,
) -> Element<'a, Message>
where
    P: canvas::Program<Message> + Paint + 'static,
{
    let inner = Arc::new(Inner {
        program,
        name: name.to_string(),
        size: Mutex::new(Size::ZERO),
    });
    let job = ChartJob {
        name: name.to_string(),
        source: inner.clone(),
    };
    let width = width.into();
    let height = height.into();
    let b = button(
        row![
            icons::icon(Glyph::Export, 13.0, Tone::Screen),
            text("Esporta").size(11).font(theme::SANS_MEDIUM)
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center),
    )
    .padding([3, 7])
    .style(theme::screen_button)
    .on_press(Message::ExportChart(job));
    let tip = crate::widgets::tip(
        b,
        "Esporta il grafico",
        None,
        Some("Salva come immagine PNG, disegno SVG o pagina PDF (scegli l'estensione)."),
        iced::widget::tooltip::Position::Left,
    );
    // Il pulsante compare solo passando sul grafico, per non coprire le legende.
    iced::widget::hover(
        iced::widget::canvas(Shared(inner))
            .width(width)
            .height(height),
        container(tip)
            .width(Length::Fill)
            .align_right(Length::Fill)
            .padding(iced::Padding {
                top: 4.0,
                right: 6.0,
                bottom: 0.0,
                left: 0.0,
            }),
    )
}

/// Apre la finestra per scegliere dove salvare il grafico.
pub fn ask_path(job: ChartJob) -> iced::Task<Message> {
    let name = format!("{}.png", job.name);
    iced::Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .add_filter("Immagine PNG", &["png"])
                .add_filter("Disegno SVG", &["svg"])
                .add_filter("Documento PDF", &["pdf"])
                .set_file_name(name)
                .save_file()
                .await
                .map(|h| h.path().to_path_buf())
        },
        move |p| Message::ChartExportedTo(job.clone(), p),
    )
}

/// Salva il grafico nel file scelto e restituisce il messaggio per la barra di stato.
pub fn save_chart(job: &ChartJob, path: &Path, theme: &Theme) -> String {
    let mut path: PathBuf = path.to_path_buf();
    if path.extension().is_none() {
        path.set_extension("png");
    }
    let d = job.drawing(theme);
    match save(&d, &path, &job.name) {
        Ok(()) => format!("Grafico salvato in {}", path.display()),
        Err(e) => e,
    }
}
