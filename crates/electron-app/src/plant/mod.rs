//! L'area degli impianti: protezioni e selettività, dimensionamento delle linee e
//! differenziali nel sistema TT.
//!
//! I calcoli sono nel crate `electron-power` (moduli `protection` e `cable`).

pub mod line;
mod protections;
mod rcd;
mod tcc;

use iced::widget::{button, column, container, pick_list, row, scrollable, text};
use iced::{Alignment, Color, Element, Length};

use electron_power::protection::{Curve, Device, BREAKER_RATINGS, FUSE_RATINGS};

use crate::rf::{segmented, thin};
use crate::{theme, Message};

/// Lo strumento dell'area impianti.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlantTool {
    #[default]
    Protections,
    Line,
    Rcd,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(PlantTool),
    Protections(protections::Msg),
    Line(line::Msg),
    Rcd(rcd::Msg),
    /// Un esempio dello strumento aperto (per l'ambiente di sviluppo).
    Example(usize),
}

#[derive(Default)]
pub struct PlantState {
    tool: PlantTool,
    protections: protections::ProtectionsState,
    line: line::LineState,
    rcd: rcd::RcdState,
}

impl PlantState {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Protections(m) => self.protections.update(m),
            Msg::Line(m) => self.line.update(m),
            Msg::Rcd(m) => self.rcd.update(m),
            Msg::Example(n) => match self.tool {
                PlantTool::Protections => {}
                PlantTool::Line => self.line.update(line::example(n)),
                PlantTool::Rcd => self.rcd.update(rcd::example(n)),
            },
        }
    }

    pub fn tool(&self) -> PlantTool {
        self.tool
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, t: PlantTool| -> Element<'static, Message> {
            let active = self.tool == t;
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .width(Length::Shrink)
                .padding([5, 8])
                .style(theme::tab(active))
                .on_press(Message::Plant(Msg::Tool(t)))
                .into()
        };
        let tabs = segmented(vec![
            tab("Protezioni", PlantTool::Protections),
            tab("Linee", PlantTool::Line),
            tab("Differenziale", PlantTool::Rcd),
        ]);
        let body = match self.tool {
            PlantTool::Protections => self.protections.view_left(),
            PlantTool::Line => self.line.view_left(),
            PlantTool::Rcd => self.rcd.view_left(),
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
            PlantTool::Protections => self.protections.view_center(),
            PlantTool::Line => self.line.view_center(),
            PlantTool::Rcd => self.rcd.view_center(),
        }
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        match self.tool {
            PlantTool::Protections => self.protections.view_results(),
            PlantTool::Line => self.line.view_results(),
            PlantTool::Rcd => self.rcd.view_results(),
        }
    }
}

/// Per le schermate: lo strumento `n` (0 protezioni, 1 linee, 2 differenziale).
pub fn tool(n: usize) -> Msg {
    Msg::Tool([PlantTool::Protections, PlantTool::Line, PlantTool::Rcd][n % 3])
}

/// Sceglie l'esempio `n` dello strumento aperto.
pub fn example(n: usize) -> Msg {
    Msg::Example(n)
}

// ---- Scelta di una protezione ----

/// Il tipo di protezione nel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Breaker(Curve),
    Fuse,
}

impl Kind {
    pub const ALL: [Kind; 4] = [
        Kind::Breaker(Curve::B),
        Kind::Breaker(Curve::C),
        Kind::Breaker(Curve::D),
        Kind::Fuse,
    ];
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Kind::Breaker(Curve::B) => "Magnetotermico curva B",
            Kind::Breaker(Curve::C) => "Magnetotermico curva C",
            Kind::Breaker(Curve::D) => "Magnetotermico curva D",
            Kind::Fuse => "Fusibile gG",
        })
    }
}

/// Una corrente nominale nel menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating(pub f64);

impl std::fmt::Display for Rating {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} A", self.0)
    }
}

/// Tipo e corrente nominale di una protezione.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub kind: Kind,
    pub rating: f64,
}

impl Choice {
    pub fn device(&self) -> Device {
        match self.kind {
            Kind::Breaker(curve) => Device::Breaker {
                rating: self.rating,
                curve,
            },
            Kind::Fuse => Device::Fuse {
                rating: self.rating,
            },
        }
    }

    pub fn ratings(&self) -> &'static [f64] {
        match self.kind {
            Kind::Breaker(_) => &BREAKER_RATINGS,
            Kind::Fuse => &FUSE_RATINGS,
        }
    }

    /// Cambia tipo tenendo la corrente nominale più vicina disponibile.
    pub fn with_kind(&self, kind: Kind) -> Choice {
        let c = Choice { kind, ..*self };
        let r = c
            .ratings()
            .iter()
            .copied()
            .min_by(|a, b| (a - self.rating).abs().total_cmp(&(b - self.rating).abs()))
            .unwrap_or(self.rating);
        Choice { kind, rating: r }
    }

    /// Nome breve: "C16", "gG 25 A".
    pub fn short(&self) -> String {
        match self.kind {
            Kind::Breaker(Curve::B) => format!("B{}", self.rating),
            Kind::Breaker(Curve::C) => format!("C{}", self.rating),
            Kind::Breaker(Curve::D) => format!("D{}", self.rating),
            Kind::Fuse => format!("gG {} A", self.rating),
        }
    }
}

/// I due menu (tipo e corrente) di una protezione.
pub fn choice_picker<'a>(
    c: Choice,
    on: impl Fn(Choice) -> Message + Clone + 'a,
) -> Element<'a, Message> {
    let on2 = on.clone();
    let ratings: Vec<Rating> = c.ratings().iter().map(|r| Rating(*r)).collect();
    row![
        pick_list(Kind::ALL, Some(c.kind), move |k| on(c.with_kind(k)))
            .width(Length::Fill)
            .padding([4, 8])
            .text_size(theme::TEXT_SM),
        pick_list(ratings, Some(Rating(c.rating)), move |r| on2(Choice {
            rating: r.0,
            ..c
        }))
        .width(84)
        .padding([4, 8])
        .text_size(theme::TEXT_SM),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// Colori delle protezioni sul grafico (a valle, a monte) e degli altri segni.
pub const DOWN_COLOR: Color = theme::CHANNELS[1];
pub const UP_COLOR: Color = Color::from_rgb(0.984, 0.573, 0.235);
pub const CABLE_COLOR: Color = Color::from_rgb(0.957, 0.447, 0.714);
pub const MARK_COLOR: Color = theme::CHANNELS[0];
pub const OK_COLOR: Color = Color::from_rgb(0.290, 0.871, 0.502);

/// Una riga di verifica: segno, testo e dettaglio.
pub fn check_row(ok: bool, what: String, detail: String) -> Element<'static, Message> {
    column![
        row![
            container(iced::widget::space().width(8).height(8)).style(move |th: &iced::Theme| {
                let t = theme::tokens(th);
                container::Style::default()
                    .background(if ok { t.success } else { t.danger })
                    .border(iced::border::rounded(4))
            }),
            text(what)
                .size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM)
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            iced::widget::space::horizontal().width(14),
            text(detail)
                .size(theme::TEXT_XS)
                .style(theme::text_muted)
                .width(Length::Fill),
        ],
    ]
    .spacing(2)
    .into()
}
