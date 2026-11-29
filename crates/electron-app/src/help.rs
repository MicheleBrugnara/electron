//! L'aiuto: la finestra di benvenuto con i primi passi e l'elenco delle scorciatoie.

use iced::widget::{
    button, center, checkbox, column, container, mouse_area, opaque, row, space, text, Column,
};
use iced::{Alignment, Element, Length};

use crate::icons::{self, Glyph, Tone};
use crate::widgets::{self, keycap};
use crate::{theme, Message};

/// Una finestra sovrapposta, centrata sopra un velo scuro. Un clic sul velo la chiude.
pub fn modal<'a>(content: Element<'a, Message>, on_close: Message) -> Element<'a, Message> {
    let card = container(content).style(theme::modal);
    let backdrop = mouse_area(center(opaque(card)).style(theme::backdrop)).on_press(on_close);
    opaque(backdrop)
}

fn close_button<'a>() -> Element<'a, Message> {
    button(icons::icon(Glyph::Close, 16.0, Tone::Normal))
        .padding(6)
        .style(theme::icon_button)
        .on_press(Message::ShowOverlay(None))
        .into()
}

/// La finestra di benvenuto: cos'è ElectrON e i quattro passi per cominciare.
pub fn welcome<'a>(show_on_start: bool) -> Element<'a, Message> {
    let step = |n: &'static str, glyph, title: &'static str, body: &'static str| {
        row![
            container(icons::icon(glyph, 20.0, Tone::Accent))
                .padding(9)
                .style(|th: &iced::Theme| {
                    container::Style::default()
                        .background(theme::tokens(th).accent_soft)
                        .border(iced::border::rounded(theme::RADIUS_LG))
                }),
            column![
                row![
                    text(n)
                        .size(theme::TEXT_XS)
                        .font(theme::SANS_SEMIBOLD)
                        .style(theme::text_accent),
                    text(title).size(theme::TEXT_LG).font(theme::SANS_SEMIBOLD),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text(body).size(theme::TEXT_MD).style(theme::text_secondary),
            ]
            .spacing(3),
        ]
        .spacing(14)
    };
    let header = row![
        column![
            row![
                icons::icon(Glyph::Chip, 26.0, Tone::Accent),
                text("Benvenuto in ElectrON")
                    .size(theme::TEXT_XL + 2.0)
                    .font(theme::SANS_SEMIBOLD),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            text(
                "Disegna un circuito con componenti veri, guardalo funzionare e capisci \
                 perché funziona così."
            )
            .size(theme::TEXT_MD)
            .style(theme::text_secondary),
        ]
        .spacing(6),
        space::horizontal(),
        close_button(),
    ];
    let steps = column![
        step(
            "1",
            Glyph::Search,
            "Scegli un componente",
            "Cercalo a sinistra per sigla o per funzione (BC547, Zener, 555) e fai clic sul \
             foglio per posizionarlo. R lo ruota.",
        ),
        step(
            "2",
            Glyph::Wire,
            "Collegalo con i fili",
            "Premi W e fai clic da un terminale all'altro. I fili si colorano con la \
             tensione del nodo: verde se positiva, rossa se negativa.",
        ),
        step(
            "3",
            Glyph::Probe,
            "Misura",
            "Passa con il mouse su un filo o su un componente per leggere tensioni e \
             correnti. Con P metti le sonde dell'oscilloscopio e premi Avvia.",
        ),
        step(
            "4",
            Glyph::Book,
            "Capisci",
            "Ogni componente ha la sua scheda di teoria nel pannello di destra, con le \
             formule e i numeri del tuo circuito.",
        ),
    ]
    .spacing(18);
    let actions = row![
        checkbox(show_on_start)
            .label("Mostra all'avvio")
            .on_toggle(Message::WelcomeOnStart)
            .text_size(theme::TEXT_SM)
            .size(16),
        space::horizontal(),
        widgets::labeled_button(
            Glyph::New,
            "Schema vuoto",
            Tone::Normal,
            Some(Message::New),
            theme::secondary
        ),
        widgets::labeled_button(
            Glyph::Book,
            "Apri un esempio",
            Tone::Normal,
            Some(Message::ShowLeftTab(crate::LeftTab::Examples)),
            theme::secondary
        ),
        button(
            text("Inizia")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD)
        )
        .padding([7, 20])
        .style(theme::primary)
        .on_press(Message::ShowOverlay(None)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let content = column![header, widgets::hrule(), steps, widgets::hrule(), actions]
        .spacing(20)
        .padding(28)
        .width(620);
    modal(content.into(), Message::ShowOverlay(None))
}

/// Le scorciatoie da tastiera, raggruppate.
pub const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Strumenti",
        &[
            ("V", "Seleziona e sposta"),
            ("W", "Disegna un filo"),
            ("P", "Metti o togli una sonda"),
            ("Ctrl F", "Cerca un componente"),
            ("Invio", "Prendi il primo trovato"),
            ("Esc", "Annulla, torna alla selezione"),
        ],
    ),
    (
        "Modifica",
        &[
            ("R", "Ruota di 90°"),
            ("Canc", "Elimina la selezione"),
            ("Doppio clic", "Valori del componente"),
            ("Ctrl Z", "Annulla"),
            ("Ctrl ⇧ Z", "Ripeti"),
        ],
    ),
    (
        "File",
        &[
            ("Ctrl N", "Nuovo schema"),
            ("Ctrl O", "Apri"),
            ("Ctrl S", "Salva"),
        ],
    ),
    (
        "Vista",
        &[
            ("Rotella", "Ingrandisci e riduci"),
            ("Tasto destro", "Trascina il foglio"),
            ("I", "Correnti animate sì/no"),
            ("F1", "Questo elenco"),
        ],
    ),
];

pub fn shortcuts<'a>() -> Element<'a, Message> {
    let group = |title: &'static str, items: &'static [(&'static str, &'static str)]| {
        let mut col = Column::new().spacing(8).push(widgets::section(title));
        for (k, what) in items {
            col = col.push(
                row![
                    container(keycap(k)).width(Length::Fixed(104.0)),
                    text(*what).size(theme::TEXT_MD),
                ]
                .align_y(Alignment::Center),
            );
        }
        col.width(Length::Fill)
    };
    let mut cols = SHORTCUTS.iter().map(|(t, items)| group(t, items));
    let left = column![cols.next().unwrap(), cols.next().unwrap()].spacing(22);
    let right = column![cols.next().unwrap(), cols.next().unwrap()].spacing(22);
    let content = column![
        row![
            icons::icon(Glyph::Keyboard, 22.0, Tone::Accent),
            text("Scorciatoie da tastiera")
                .size(theme::TEXT_XL)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            close_button(),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        widgets::hrule(),
        row![left, right].spacing(32),
    ]
    .spacing(18)
    .padding(28)
    .width(640);
    modal(content.into(), Message::ShowOverlay(None))
}
