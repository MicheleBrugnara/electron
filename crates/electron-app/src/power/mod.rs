//! L'area di elettrotecnica: monofase e trifase con i fasori, potenze e rifasamento.
//!
//! I calcoli sono nel crate `electron-power`; qui ci sono lo stato dei campi, i messaggi
//! e le viste dei pannelli, con la stessa disposizione dell'area RF.

mod phasor;
mod single;
mod three;

pub use three::EXAMPLES as THREE_PHASE_EXAMPLES;

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use electron_power::{power_factor, Complex};

use crate::rf::{number, segmented, thin};
use crate::{icons, theme, Message};

/// Lo strumento dell'area di elettrotecnica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PowerTool {
    #[default]
    Single,
    Three,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(PowerTool),
    Single(single::Msg),
    Three(three::Msg),
}

/// Messaggi per le schermate: il rifasamento acceso e un esempio trifase.
pub fn correct_single(on: bool) -> Msg {
    Msg::Single(single::Msg::Correct(on))
}

pub fn correct_three(on: bool) -> Msg {
    Msg::Three(three::Msg::Correct(on))
}

pub fn three_example(n: usize) -> Msg {
    Msg::Three(three::Msg::Example(
        THREE_PHASE_EXAMPLES[n % THREE_PHASE_EXAMPLES.len()],
    ))
}

#[derive(Default)]
pub struct PowerState {
    tool: PowerTool,
    single: single::SingleState,
    three: three::ThreeState,
}

impl PowerState {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Single(m) => self.single.update(m),
            Msg::Three(m) => self.three.update(m),
        }
    }

    pub fn tool(&self) -> PowerTool {
        self.tool
    }

    /// Il pannello di sinistra: la scelta dello strumento e i suoi campi.
    pub fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, glyph, t: PowerTool| -> Element<'static, Message> {
            let active = self.tool == t;
            button(
                row![
                    icons::icon(
                        glyph,
                        14.0,
                        if active {
                            icons::Tone::Accent
                        } else {
                            icons::Tone::Normal
                        }
                    ),
                    text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Shrink)
            .padding([5, 7])
            .style(theme::tab(active))
            .on_press(Message::Power(Msg::Tool(t)))
            .into()
        };
        let tabs = segmented(vec![
            tab("Monofase", icons::Glyph::Sine, PowerTool::Single),
            tab("Trifase", icons::Glyph::ThreePhase, PowerTool::Three),
        ]);
        let body = match self.tool {
            PowerTool::Single => self.single.view_left(),
            PowerTool::Three => self.three.view_left(),
        };
        container(
            column![
                container(tabs).padding(iced::Padding {
                    top: 10.0,
                    right: 10.0,
                    bottom: 0.0,
                    left: 10.0
                }),
                thin(scrollable(container(body).padding(iced::Padding {
                    top: 4.0,
                    right: 16.0,
                    bottom: 16.0,
                    left: 14.0,
                }))),
            ]
            .spacing(8),
        )
        .width(330)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        match self.tool {
            PowerTool::Single => self.single.view_center(),
            PowerTool::Three => self.three.view_center(),
        }
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        match self.tool {
            PowerTool::Single => self.single.view_results(),
            PowerTool::Three => self.three.view_results(),
        }
    }
}

// ---- Pezzi comuni delle viste ----

/// Un numero tra `lo` e `hi`.
pub(crate) fn within(s: &str, lo: f64, hi: f64) -> Option<f64> {
    number(s).filter(|v| *v >= lo && *v <= hi)
}

/// Etichetta, campo e unità su una riga.
pub(crate) fn field_row<'a>(
    label: &'static str,
    value: &str,
    ok: bool,
    unit: &'static str,
    on: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(theme::TEXT_SM)
            .style(theme::text_secondary)
            .width(Length::Fill),
        text_input("", value)
            .on_input(on)
            .style(theme::input(ok))
            .padding([4, 8])
            .size(theme::TEXT_SM)
            .font(theme::MONO)
            .width(90),
        text(unit)
            .size(theme::TEXT_SM)
            .style(theme::text_muted)
            .width(24),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// Nome e valore su una riga del pannello dei risultati.
pub(crate) fn kv(k: &str, v: String) -> Element<'static, Message> {
    row![
        text(k.to_string())
            .size(theme::TEXT_SM)
            .style(theme::text_secondary)
            .width(Length::Fill),
        text(v).size(theme::TEXT_SM).font(theme::MONO),
    ]
    .spacing(8)
    .into()
}

pub(crate) fn title(s: String) -> iced::widget::Text<'static> {
    text(s).size(theme::TEXT_MD).font(theme::SANS_SEMIBOLD)
}

pub(crate) fn card<'a>(c: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(c)
        .padding(12)
        .width(Length::Fill)
        .style(theme::card)
        .into()
}

/// Testo nel colore di una fase o di un carico; nel tema chiaro il colore si scurisce,
/// perché i colori pensati per lo schermo scuro su bianco si leggono male.
pub(crate) fn colored(c: iced::Color) -> impl Fn(&iced::Theme) -> text::Style {
    move |th| {
        let k = if th.extended_palette().is_dark {
            1.0
        } else {
            0.62
        };
        text::Style {
            color: Some(iced::Color {
                r: c.r * k,
                g: c.g * k,
                b: c.b * k,
                a: 1.0,
            }),
        }
    }
}

/// Un numero con `d` decimali e la virgola, all'italiana.
pub(crate) fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// Il valore di un campo senza prefissi SI (per cos φ e potenze: 0.78, 1450).
pub(crate) fn plain(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Il fattore di potenza con il verso: "0,85 induttivo".
pub(crate) fn pf_text(s: Complex) -> String {
    let pf = power_factor(s);
    let n = format!("{pf:.3}").replace('.', ",");
    if pf > 0.9995 || s.im.abs() < 1e-9 {
        n
    } else if s.im > 0.0 {
        format!("{n} induttivo")
    } else {
        format!("{n} capacitivo")
    }
}
