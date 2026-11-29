//! Protezioni: le fasce tempo-corrente di una protezione a valle e di una a monte, il
//! tempo di intervento con una corrente scelta e la selettività.

use iced::widget::{checkbox, column, container, row, space, text, Column};
use iced::{Alignment, Element, Length};

use electron_core::units::format_si;
use electron_power::protection::{selectivity_limit, Curve, Device};

use super::tcc::{log_space, Band, Marker, Tcc};
use super::{choice_picker, Choice, Kind, DOWN_COLOR, MARK_COLOR, UP_COLOR};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

#[derive(Debug, Clone)]
pub enum Msg {
    Down(Choice),
    Up(Choice),
    UpOn(bool),
    Test(String),
}

pub struct ProtectionsState {
    down: Choice,
    up: Choice,
    up_on: bool,
    test: String,
}

impl Default for ProtectionsState {
    fn default() -> Self {
        ProtectionsState {
            down: Choice {
                kind: Kind::Breaker(Curve::C),
                rating: 16.0,
            },
            up: Choice {
                kind: Kind::Breaker(Curve::C),
                rating: 40.0,
            },
            up_on: true,
            test: "150".into(),
        }
    }
}

fn m(msg: Msg) -> Message {
    Message::Plant(super::Msg::Protections(msg))
}

/// La fascia di una protezione campionata tra `lo` e `hi`.
pub fn band(d: &Device, label: String, color: iced::Color, lo: f64, hi: f64) -> Band {
    Band {
        label,
        color,
        points: log_space(lo, hi, 400)
            .into_iter()
            .map(|i| (i, d.min_time(i), d.max_time(i)))
            .collect(),
    }
}

/// Tempo in testo: "non interviene", "0,01 s", "12 s".
pub fn time_text(t: f64) -> String {
    if !t.is_finite() {
        "non interviene".into()
    } else if t >= 3600.0 {
        "oltre un'ora".into()
    } else if t >= 1.0 {
        format!("{} s", num(t, if t < 10.0 { 1 } else { 0 }))
    } else {
        format_si(t, "s")
    }
}

impl ProtectionsState {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Down(c) => self.down = c,
            Msg::Up(c) => self.up = c,
            Msg::UpOn(b) => self.up_on = b,
            Msg::Test(s) => self.test = s,
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Protezione a valle"));
        col = col.push(choice_picker(self.down, |c| m(Msg::Down(c))));
        col = col.push(
            text("Quella vicina al carico, per esempio la linea prese.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Protezione a monte"));
        col = col.push(
            checkbox(self.up_on)
                .label("C'è una protezione a monte")
                .on_toggle(|b| m(Msg::UpOn(b)))
                .text_size(theme::TEXT_SM),
        );
        if self.up_on {
            col = col.push(choice_picker(self.up, |c| m(Msg::Up(c))));
            col = col.push(
                text("Il generale del quadro o la protezione della dorsale.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
        }
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Corrente di prova"));
        col = col.push(field_row(
            "Sovraccarico o guasto",
            &self.test,
            positive(&self.test).is_some(),
            "A",
            |s| m(Msg::Test(s)),
        ));
        col = col.push(
            text("Per esempio 1,5 volte la nominale per un sovraccarico, o la corrente di corto in fondo alla linea.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let down = self.down.device();
        let up = self.up.device();
        let test = positive(&self.test);
        let max_rating = if self.up_on {
            up.rating().max(down.rating())
        } else {
            down.rating()
        };
        let lo = down.rating().min(max_rating) * 0.8;
        let hi = (max_rating * 60.0).max(test.unwrap_or(0.0) * 1.5);
        let mut chart = Tcc {
            bands: vec![band(&down, self.down.short(), DOWN_COLOR, lo, hi)],
            curves: Vec::new(),
            markers: Vec::new(),
            i_range: (lo, hi),
            t_range: (0.002, 10_000.0),
            header: "Fasce di intervento: tratteggiato il tempo minimo, pieno il massimo".into(),
            unit: "A",
        };
        if self.up_on {
            chart
                .bands
                .push(band(&up, self.up.short(), UP_COLOR, lo, hi));
        }
        if let Some(i) = test {
            chart.markers.push(Marker {
                i,
                label: format!("prova {}", format_si(i, "A")),
                color: MARK_COLOR,
            });
        }
        let toolbar = row![
            icons::icon(icons::Glyph::Breaker, 16.0, icons::Tone::Accent),
            text("Caratteristica tempo-corrente")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Protezioni e impianti",
                icons::Tone::Normal,
                Some(Message::ShowSheet("impianti")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                chart,
                "curve-intervento",
                Length::Fill,
                Length::Fill
            ))
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0
            })
            .height(Length::Fill),
        ]
        .into()
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        let mut col = Column::new()
            .spacing(theme::SPACE_MD)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            });
        let test = positive(&self.test);
        let describe = |c: &Choice, head: &str| {
            let d = c.device();
            let mut k = column![title(format!("{head}: {}", c.short()))].spacing(5);
            k = k.push(kv("Corrente nominale In", format_si(d.rating(), "A")));
            k = k.push(kv(
                "Non interviene sotto",
                format_si(
                    d.rating()
                        * match c.kind {
                            Kind::Fuse => 1.25,
                            _ => 1.13,
                        },
                    "A",
                ),
            ));
            k = k.push(kv(
                "Interviene entro un'ora da (I2)",
                format_si(d.conventional_trip(), "A"),
            ));
            if let Kind::Breaker(curve) = c.kind {
                let (a, b) = curve.magnetic();
                k = k.push(kv(
                    "Soglia magnetica",
                    format!(
                        "{} – {}",
                        format_si(a * d.rating(), "A"),
                        format_si(b * d.rating(), "A")
                    ),
                ));
            }
            if let Some(i) = test {
                let (lo, hi) = (d.min_time(i), d.max_time(i));
                k = k.push(kv(
                    &format!("Con {}", format_si(i, "A")),
                    if !lo.is_finite() {
                        "non interviene".into()
                    } else if !hi.is_finite() {
                        format!("forse, dopo {}", time_text(lo))
                    } else {
                        format!("{} – {}", time_text(lo), time_text(hi))
                    },
                ));
            }
            k
        };
        col = col.push(card(describe(&self.down, "A valle")));
        if self.up_on {
            col = col.push(card(describe(&self.up, "A monte")));
            let (down, up) = (self.down.device(), self.up.device());
            let limit = selectivity_limit(&up, &down, 100_000.0);
            let mut k = column![title("Selettività".into())].spacing(5);
            let (msg, style): (String, fn(&iced::Theme) -> text::Style) = match limit {
                None => (
                    "Selettività totale fino a 100 kA: per qualunque guasto a valle \
                     interviene solo la protezione a valle."
                        .into(),
                    theme::text_accent,
                ),
                Some(l) if l <= down.rating() * 2.0 => (
                    "Non selettive: con un sovraccarico possono intervenire tutte e due e \
                     si spegne anche quello che sta a monte. La protezione a monte deve \
                     essere più grande."
                        .into(),
                    theme::text_danger,
                ),
                Some(l) => (
                    format!(
                        "Selettività parziale fino a {}: oltre, per esempio con un corto \
                         vicino al quadro, può intervenire anche quella a monte.",
                        format_si(l, "A")
                    ),
                    theme::text_secondary,
                ),
            };
            k = k.push(text(msg).size(theme::TEXT_SM).style(style));
            k = k.push(
                text(
                    "Tra due magnetotermici la selettività è amperometrica: arriva \
                     al più alla soglia magnetica minima di quello a monte. Per averla \
                     totale servono interruttori selettivi o un fusibile a monte grande \
                     abbastanza.",
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            );
            if let Some(i) = test {
                let d_hi = down.max_time(i);
                let u_lo = up.min_time(i);
                if d_hi.is_finite() {
                    k = k.push(kv(
                        &format!("Con {}", format_si(i, "A")),
                        if d_hi < u_lo {
                            "interviene solo la valle".into()
                        } else {
                            "possono intervenire tutte e due".into()
                        },
                    ));
                }
            }
            col = col.push(card(k));
        }
        thin(iced::widget::scrollable(col)).into()
    }
}
