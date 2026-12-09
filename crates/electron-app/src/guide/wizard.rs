//! L'ossatura comune delle procedure guidate: la barra dei passi con lo stato di ognuno,
//! i pulsanti avanti e indietro, il riquadro "Perché" con la teoria del passo e l'elenco
//! delle verifiche. Una nuova procedura dà solo i suoi passi, le sue verifiche e i suoi
//! pannelli.

use iced::widget::{button, column, container, row, space, text, Column};
use iced::{Alignment, Color, Element, Length};

use electron_guide::{Check, Status, StepInfo};

use crate::power::{card, title};
use crate::{icons, theme, Message};

/// Il colore di un esito.
pub fn status_color(th: &iced::Theme, s: Status) -> Color {
    let t = theme::tokens(th);
    match s {
        Status::Ok => t.success,
        Status::Warn => t.warning,
        Status::Fail => t.danger,
    }
}

/// Un pallino del colore dell'esito.
pub fn dot<'a>(s: Status) -> Element<'a, Message> {
    container(space().width(8).height(8))
        .style(move |th: &iced::Theme| {
            container::Style::default()
                .background(status_color(th, s))
                .border(iced::border::rounded(4))
        })
        .into()
}

/// La barra dei passi: numero (o esito), titolo e sottotitolo; il passo aperto in evidenza.
pub fn stepper<'a>(
    steps: &[StepInfo],
    current: usize,
    status: &[Status],
    on: impl Fn(usize) -> Message + 'a,
) -> Element<'a, Message> {
    let mut col = Column::new().spacing(2);
    for (i, s) in steps.iter().enumerate() {
        let active = i == current;
        let st = status.get(i).copied().unwrap_or(Status::Ok);
        let badge = container(
            text(format!("{}", i + 1))
                .size(theme::TEXT_XS)
                .font(theme::SANS_SEMIBOLD)
                .style(move |th: &iced::Theme| {
                    let t = theme::tokens(th);
                    iced::widget::text::Style {
                        color: Some(if active { t.on_accent } else { t.text_2 }),
                    }
                }),
        )
        .width(22)
        .height(22)
        .center_x(22)
        .center_y(22)
        .style(move |th: &iced::Theme| {
            let t = theme::tokens(th);
            container::Style::default()
                .background(if active { t.accent } else { t.surface })
                .border(iced::border::rounded(11).width(1.5).color(if active {
                    t.accent
                } else {
                    status_color(th, st)
                }))
        });
        let label = column![
            text(s.title).size(theme::TEXT_SM).font(if active {
                theme::SANS_SEMIBOLD
            } else {
                theme::SANS_MEDIUM
            }),
            text(s.subtitle)
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        ]
        .spacing(0)
        .width(Length::Fill);
        let mark = dot(st);
        col = col.push(
            button(
                row![badge, label, mark]
                    .spacing(10)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .style(theme::list_item(active))
            .on_press(on(i)),
        );
    }
    col.into()
}

/// I pulsanti in fondo: indietro, a che punto si è, avanti.
pub fn nav<'a>(current: usize, len: usize, on: impl Fn(usize) -> Message) -> Element<'a, Message> {
    let back = button(text("‹ Indietro").size(theme::TEXT_SM))
        .padding([5, 12])
        .style(theme::secondary)
        .on_press_maybe((current > 0).then(|| on(current - 1)));
    let next = button(
        text(if current + 1 < len {
            "Avanti ›"
        } else {
            "Fine"
        })
        .size(theme::TEXT_SM)
        .font(theme::SANS_MEDIUM),
    )
    .padding([5, 14])
    .style(theme::primary)
    .on_press_maybe((current + 1 < len).then(|| on(current + 1)));
    row![
        back,
        space::horizontal(),
        text(format!("Passo {} di {len}", current + 1))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        space::horizontal(),
        next
    ]
    .align_y(Alignment::Center)
    .into()
}

/// Il riquadro con la spiegazione del passo: un titolo e dei paragrafi.
pub fn explain<'a>(heading: &str, paragraphs: Vec<String>) -> Element<'a, Message> {
    let mut col = column![row![
        icons::icon(icons::Glyph::Book, 14.0, icons::Tone::Accent),
        text(heading.to_string())
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD)
    ]
    .spacing(6)
    .align_y(Alignment::Center)]
    .spacing(6);
    for p in paragraphs {
        col = col.push(text(p).size(theme::TEXT_SM).style(theme::text_secondary));
    }
    container(col)
        .padding(12)
        .width(Length::Fill)
        .style(|th: &iced::Theme| {
            let t = theme::tokens(th);
            container::Style::default()
                .background(t.accent_soft)
                .border(
                    iced::border::rounded(theme::RADIUS_MD)
                        .width(1)
                        .color(theme::with_alpha(t.accent, 0.35)),
                )
        })
        .into()
}

/// Il verdetto in testa ai risultati: una riga colorata.
pub fn verdict<'a>(s: Status, line: String, sub: String) -> Element<'a, Message> {
    container(
        row![
            dot(s),
            column![
                text(line).size(theme::TEXT_MD).font(theme::SANS_SEMIBOLD),
                text(sub).size(theme::TEXT_XS).style(theme::text_secondary),
            ]
            .spacing(2)
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .style(move |th: &iced::Theme| {
        let c = status_color(th, s);
        container::Style::default()
            .background(theme::with_alpha(c, 0.12))
            .border(
                iced::border::rounded(theme::RADIUS_MD)
                    .width(1)
                    .color(theme::with_alpha(c, 0.5)),
            )
    })
    .into()
}

/// Una verifica: pallino, cosa, valore e limite, fonte e nota.
pub fn check_view<'a>(c: &Check) -> Element<'a, Message> {
    let mut col = column![
        row![
            dot(c.status),
            text(c.what.clone())
                .size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM)
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            space::horizontal().width(14),
            text(if c.limit.is_empty() {
                c.value.clone()
            } else {
                format!("{}  ·  {}", c.value, c.limit)
            })
            .size(theme::TEXT_XS)
            .font(theme::MONO)
            .width(Length::Fill),
        ],
    ]
    .spacing(2);
    if !c.source.is_empty() {
        col = col.push(row![
            space::horizontal().width(14),
            text(c.source)
                .size(theme::TEXT_XS)
                .style(theme::text_accent)
                .width(Length::Fill),
        ]);
    }
    if c.status != Status::Ok && !c.note.is_empty()
        || (c.status == Status::Ok && !c.note.is_empty() && c.what.starts_with("Potenza"))
    {
        col = col.push(row![
            space::horizontal().width(14),
            text(c.note.clone())
                .size(theme::TEXT_XS)
                .style(theme::text_muted)
                .width(Length::Fill),
        ]);
    }
    col.into()
}

/// Le verifiche in una scheda, le non superate per prime.
pub fn checks_card<'a>(heading: &str, checks: &[&Check]) -> Element<'a, Message> {
    let mut sorted: Vec<&Check> = checks.to_vec();
    sorted.sort_by_key(|c| std::cmp::Reverse(c.status));
    let mut k = column![title(heading.to_string())].spacing(10);
    if sorted.is_empty() {
        k = k.push(
            text("Nessuna verifica in questo passo.")
                .size(theme::TEXT_SM)
                .style(theme::text_muted),
        );
    }
    for c in sorted {
        k = k.push(check_view(c));
    }
    card(k)
}
