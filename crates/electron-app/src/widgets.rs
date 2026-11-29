//! Piccoli widget riutilizzati in tutta l'interfaccia: pulsanti d'icona con suggerimento,
//! tasti delle scorciatoie, intestazioni e anteprime dei simboli.

use iced::widget::canvas::{self, Frame, Geometry};
use iced::widget::{button, container, row, text, tooltip, Row};
use iced::{mouse, Alignment, Element, Length, Point, Rectangle, Renderer, Theme};

use electron_core::{Component, ComponentId, ComponentKind, Point as GridPoint, Rotation};

use crate::icons::{self, Glyph, Tone};
use crate::symbols::{self, Placement};
use crate::theme;

/// Un tasto della tastiera, per mostrare le scorciatoie.
pub fn keycap<'a, M: 'a>(label: &str) -> Element<'a, M> {
    container(
        text(platform_keys(label))
            .size(theme::TEXT_XS)
            .font(theme::SANS_MEDIUM),
    )
    .padding([1, 6])
    .style(theme::keycap)
    .into()
}

/// Su macOS le scorciatoie usano ⌘ al posto di Ctrl.
pub fn platform_keys(label: &str) -> String {
    if cfg!(target_os = "macos") {
        label.replace("Ctrl", "⌘").replace("Canc", "⌫")
    } else {
        label.to_string()
    }
}

/// Il contenuto di un suggerimento: titolo, scorciatoia e (se c'è) una riga di spiegazione.
pub fn tip_body<'a, M: 'a>(
    title: &'a str,
    shortcut: Option<&'a str>,
    detail: Option<&'a str>,
) -> Element<'a, M> {
    let mut head = Row::new()
        .spacing(theme::SPACE_SM)
        .align_y(Alignment::Center)
        .push(text(title).size(theme::TEXT_SM).font(theme::SANS_MEDIUM));
    if let Some(k) = shortcut {
        head = head.push(keycap(k));
    }
    let mut col = iced::widget::Column::new().spacing(2).push(head);
    if let Some(d) = detail {
        col = col.push(
            text(d)
                .size(theme::TEXT_XS)
                .style(theme::text_secondary)
                .width(Length::Shrink),
        );
    }
    container(col)
        .padding([6, 10])
        .max_width(280)
        .style(theme::tooltip)
        .into()
}

/// Avvolge `content` in un suggerimento che compare al passaggio del mouse.
pub fn tip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    title: &'a str,
    shortcut: Option<&'a str>,
    detail: Option<&'a str>,
    position: tooltip::Position,
) -> Element<'a, M> {
    tooltip(content, tip_body(title, shortcut, detail), position)
        .gap(6)
        .delay(std::time::Duration::from_millis(350))
        .into()
}

/// Pulsante d'icona della barra degli strumenti, con suggerimento.
pub fn tool_button<'a, M: Clone + 'a>(
    glyph: Glyph,
    title: &'a str,
    shortcut: Option<&'a str>,
    detail: Option<&'a str>,
    on_press: Option<M>,
    active: bool,
) -> Element<'a, M> {
    let tone = if active {
        Tone::Accent
    } else if on_press.is_none() {
        Tone::Muted
    } else {
        Tone::Normal
    };
    let b = button(icons::icon(glyph, 18.0, tone))
        .padding(7)
        .on_press_maybe(on_press)
        .style(if active {
            theme::icon_button_on
        } else {
            theme::icon_button
        });
    tip(b, title, shortcut, detail, tooltip::Position::Bottom)
}

/// Pulsante con icona e testo.
pub fn labeled_button<'a, M: Clone + 'a>(
    glyph: Glyph,
    label: &'a str,
    tone: Tone,
    on_press: Option<M>,
    style: fn(&Theme, button::Status) -> button::Style,
) -> button::Button<'a, M> {
    button(
        row![
            icons::icon(glyph, 15.0, tone),
            text(label).size(theme::TEXT_MD).font(theme::SANS_MEDIUM)
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 12])
    .on_press_maybe(on_press)
    .style(style)
}

/// Divisore verticale tra gruppi della barra degli strumenti.
pub fn vrule<'a, M: 'a>(height: f32) -> Element<'a, M> {
    container(iced::widget::space())
        .width(1)
        .height(height)
        .style(theme::divider)
        .into()
}

/// Divisore orizzontale a tutta larghezza.
pub fn hrule<'a, M: 'a>() -> Element<'a, M> {
    container(iced::widget::space())
        .width(Length::Fill)
        .height(1)
        .style(theme::divider)
        .into()
}

/// Intestazione di una sezione di un pannello, in maiuscoletto.
pub fn section<'a, M: 'a>(label: &str) -> Element<'a, M> {
    text(label.to_uppercase())
        .size(theme::TEXT_XS)
        .font(theme::SANS_SEMIBOLD)
        .style(theme::text_muted)
        .into()
}

/// Anteprima del simbolo di un componente, per la tavolozza.
struct Thumb {
    kind: ComponentKind,
    active: bool,
}

pub fn thumb<'a, M: 'a>(kind: ComponentKind, active: bool, w: f32, h: f32) -> Element<'a, M> {
    iced::widget::canvas(Thumb { kind, active })
        .width(Length::Fixed(w))
        .height(Length::Fixed(h))
        .into()
}

impl<M> canvas::Program<M> for Thumb {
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
        let mut frame = Frame::new(renderer, bounds.size());
        let c = Component {
            id: ComponentId(u32::MAX),
            name: String::new(),
            kind: self.kind.clone(),
            position: GridPoint::new(0, 0),
            rotation: Rotation::R0,
        };
        let (x0, x1, y0, y1) = symbols::extent(&c.kind);
        let unit = ((bounds.width - 2.0) / (x1 - x0))
            .min((bounds.height - 2.0) / (y1 - y0))
            .min(9.0);
        let center = Point::new(
            bounds.width / 2.0 - (x0 + x1) / 2.0 * unit,
            bounds.height / 2.0 - (y0 + y1) / 2.0 * unit,
        );
        let place = Placement {
            center,
            unit,
            rotation: Rotation::R0,
        };
        let color = if self.active { t.accent } else { t.ink };
        symbols::draw(&mut frame, &c, &place, color, 1.3);
        vec![frame.into_geometry()]
    }
}
