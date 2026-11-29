//! La finestra "Esporta in PDF": i campi del cartiglio, il formato del foglio e i pulsanti.

use iced::widget::{button, column, pick_list, row, space, text, text_input, Column};
use iced::{Alignment, Element, Length};

use electron_core::titleblock::{Orientation, Paper, TitleBlock};

use crate::icons::{self, Glyph, Tone};
use crate::{theme, widgets, Message};

/// Un campo del cartiglio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Subtitle,
    Company,
    Author,
    CheckedBy,
    DrawingNumber,
    Revision,
    Date,
    Notes,
}

/// I messaggi della finestra.
#[derive(Debug, Clone)]
pub enum SheetMsg {
    Edit(Field, String),
    Paper(Paper),
    Orientation(Orientation),
}

/// Applica una modifica al cartiglio.
pub fn update(tb: &mut TitleBlock, msg: SheetMsg) {
    match msg {
        SheetMsg::Edit(f, v) => {
            let slot = match f {
                Field::Title => &mut tb.title,
                Field::Subtitle => &mut tb.subtitle,
                Field::Company => &mut tb.company,
                Field::Author => &mut tb.author,
                Field::CheckedBy => &mut tb.checked_by,
                Field::DrawingNumber => &mut tb.drawing_number,
                Field::Revision => &mut tb.revision,
                Field::Date => &mut tb.date,
                Field::Notes => &mut tb.notes,
            };
            *slot = v;
        }
        SheetMsg::Paper(p) => tb.paper = p,
        SheetMsg::Orientation(o) => tb.orientation = o,
    }
}

/// La data di oggi come gg/mm/aaaa (dall'orologio di sistema, in UTC).
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{d:02}/{m:02}/{y}")
}

/// Giorni dal 1/1/1970 → (anno, mese, giorno), secondo il calendario gregoriano.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn input<'a>(
    label: &'static str,
    value: &str,
    hint: &'static str,
    f: Field,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(theme::TEXT_XS)
            .style(theme::text_secondary),
        text_input(hint, value)
            .on_input(move |s| Message::Sheet(SheetMsg::Edit(f, s)))
            .padding([5, 9])
            .size(theme::TEXT_SM)
            .style(theme::input(true)),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}

/// Il contenuto della finestra (va messo in un `help::modal`).
pub fn view<'a>(tb: &TitleBlock, sheets: usize) -> Element<'a, Message> {
    let header = row![
        icons::icon(Glyph::Sheet, 22.0, Tone::Accent),
        column![
            text("Esporta in PDF")
                .size(theme::TEXT_LG)
                .font(theme::SANS_SEMIBOLD),
            text(
                "Lo schema su fogli con cornice e cartiglio, oppure la documentazione completa \
                 (dati, schema, distinta materiali e grafici delle analisi eseguite)."
            )
            .size(theme::TEXT_SM)
            .style(theme::text_secondary),
        ]
        .spacing(2),
        space::horizontal(),
        button(icons::icon(Glyph::Close, 16.0, Tone::Normal))
            .padding(6)
            .style(theme::icon_button)
            .on_press(Message::ShowOverlay(None)),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let fields = column![
        input("Titolo", &tb.title, "Alimentatore 5 V", Field::Title),
        input(
            "Sottotitolo",
            &tb.subtitle,
            "Schema elettrico",
            Field::Subtitle
        ),
        row![
            input("Ente / azienda", &tb.company, "", Field::Company),
            input("Disegnato da", &tb.author, "", Field::Author),
        ]
        .spacing(10),
        row![
            input("Controllato da", &tb.checked_by, "", Field::CheckedBy),
            input("Data", &tb.date, "gg/mm/aaaa", Field::Date),
        ]
        .spacing(10),
        row![
            input(
                "N. disegno",
                &tb.drawing_number,
                "EL-001",
                Field::DrawingNumber
            ),
            input("Revisione", &tb.revision, "A", Field::Revision),
        ]
        .spacing(10),
        input(
            "Note per la documentazione",
            &tb.notes,
            "A cosa serve il circuito, scelte di progetto, cose da verificare…",
            Field::Notes
        ),
    ]
    .spacing(10);

    let paper = row![
        column![
            text("Formato")
                .size(theme::TEXT_XS)
                .style(theme::text_secondary),
            pick_list(Paper::ALL, Some(tb.paper), |p| Message::Sheet(
                SheetMsg::Paper(p)
            ))
            .text_size(theme::TEXT_SM)
            .width(Length::Fill),
        ]
        .spacing(3)
        .width(Length::Fill),
        column![
            text("Orientamento")
                .size(theme::TEXT_XS)
                .style(theme::text_secondary),
            pick_list(
                [Orientation::Landscape, Orientation::Portrait],
                Some(tb.orientation),
                |o| Message::Sheet(SheetMsg::Orientation(o))
            )
            .text_size(theme::TEXT_SM)
            .width(Length::Fill),
        ]
        .spacing(3)
        .width(Length::Fill),
    ]
    .spacing(10);

    let info = if sheets > 1 {
        format!(
            "Lo schema è grande: viene diviso su {sheets} fogli {}. Con un formato più grande \
             sta in meno fogli.",
            tb.paper
        )
    } else if sheets == 1 {
        format!("Lo schema sta in un foglio {}.", tb.paper)
    } else {
        "Lo schema è vuoto.".to_string()
    };

    let actions = row![
        space::horizontal(),
        button(text("Annulla").size(theme::TEXT_MD))
            .padding([6, 14])
            .style(theme::secondary)
            .on_press(Message::ShowOverlay(None)),
        widgets::labeled_button(
            Glyph::Book,
            "Documentazione…",
            Tone::Normal,
            (sheets > 0).then_some(Message::ExportDocsPdf),
            theme::secondary
        ),
        widgets::labeled_button(
            Glyph::Sheet,
            "Esporta schema…",
            Tone::OnAccent,
            (sheets > 0).then_some(Message::ExportSheetPdf),
            theme::primary
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    Column::new()
        .push(header)
        .push(fields)
        .push(paper)
        .push(text(info).size(theme::TEXT_XS).style(theme::text_muted))
        .push(actions)
        .spacing(16)
        .padding(20)
        .width(520)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_dal_numero_di_giorni() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_786), (2026, 11, 29));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn modifica_dei_campi() {
        let mut tb = TitleBlock::default();
        update(&mut tb, SheetMsg::Edit(Field::Revision, "B".into()));
        update(&mut tb, SheetMsg::Paper(Paper::A3));
        assert_eq!(tb.revision, "B");
        assert_eq!(tb.paper, Paper::A3);
    }
}
