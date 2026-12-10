//! L'area "Progetta": le procedure guidate, dalle specifiche al sistema.
//!
//! Ogni procedura ha i suoi passi (barra a sinistra), i disegni al centro e a destra i
//! risultati con le verifiche e la spiegazione del passo. L'ossatura comune è in
//! [`wizard`]; i calcoli nel crate `electron-guide`.

pub mod drawings;
mod map;
pub mod wireless;
pub mod wizard;

use iced::widget::{column, container, pick_list};
use iced::{Element, Length};

use crate::{theme, widgets, Message};

/// Le procedure disponibili.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Procedure {
    Wireless,
}

impl Procedure {
    pub const ALL: [Procedure; 1] = [Procedure::Wireless];

    pub fn label(&self) -> &'static str {
        match self {
            Procedure::Wireless => "Collegamento wireless",
        }
    }
}

impl std::fmt::Display for Procedure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Procedure(Procedure),
    Wireless(wireless::Msg),
}

/// Le schede di teoria dell'area.
pub const SHEETS: &[&str] = &["collegamento-radio", "modulazioni", "antenne", "lna"];

#[derive(Default)]
pub struct GuideState {
    procedure: Option<Procedure>,
    wireless: wireless::WirelessState,
}

/// Per le schermate: il passo `n`.
pub fn step(n: usize) -> Msg {
    Msg::Wireless(wireless::Msg::Step(n))
}

/// Per le schermate: il piano di Shannon al posto della BER.
pub fn shannon() -> Msg {
    Msg::Wireless(wireless::Msg::View(wireless::ModView::Shannon))
}

/// Per le schermate: la costellazione.
pub fn constellation() -> Msg {
    Msg::Wireless(wireless::Msg::View(wireless::ModView::Constellation))
}

/// Per le schermate: la nuvola al limite richiesto.
pub fn cloud_at_limit() -> Msg {
    Msg::Wireless(wireless::Msg::CloudAtLimit(true))
}

/// Per le schermate: mappa, profilo del terreno o curve d'attenuazione al passo Canale.
pub fn chan_view(v: wireless::ChanView) -> Msg {
    Msg::Wireless(wireless::Msg::ChanView(v))
}

/// Per le schermate: la mappa (o lo schizzo) al primo passo.
pub fn where_map(on: bool) -> Msg {
    Msg::Wireless(wireless::Msg::WhereMap(on))
}

/// Per le schermate: un profilo GPX o KML letto dal disco.
pub fn profile_file(path: &str) -> Msg {
    let r = std::fs::read_to_string(path)
        .map(|t| {
            let name = std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (name, t)
        })
        .map_err(|e| e.to_string());
    Msg::Wireless(wireless::Msg::ProfileLoaded(r))
}

/// Per le schermate: l'esempio `n`.
pub fn scenario(n: usize) -> Msg {
    let k = electron_guide::wireless::scenarios().len();
    Msg::Wireless(wireless::Msg::Scenario(wireless::ScenarioC(n % k)))
}

impl GuideState {
    fn procedure(&self) -> Procedure {
        self.procedure.unwrap_or(Procedure::Wireless)
    }

    pub fn update(&mut self, msg: Msg) -> iced::Task<Message> {
        match msg {
            Msg::Procedure(p) => {
                self.procedure = Some(p);
                iced::Task::none()
            }
            Msg::Wireless(m) => self.wireless.update(m),
        }
    }

    /// La scheda di teoria del passo aperto.
    pub fn sheet(&self) -> &'static str {
        match self.procedure() {
            Procedure::Wireless => self.wireless.sheet(),
        }
    }

    pub fn title(&self) -> &'static str {
        match self.procedure() {
            Procedure::Wireless => "Progetta · collegamento wireless dalle specifiche",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self.procedure() {
            Procedure::Wireless => match self.wireless.step() {
                0 => "Parti da un esempio, scegli standard e bit rate, poi posa A e B sulla mappa · i passi si colorano con l'esito delle verifiche",
                1 => "Cambia ambiente e altezze: guarda come si sposta la curva scelta rispetto alla linea dell'attenuazione ammessa",
                2 => "Il punto verde è il collegamento nel caso peggiore: deve stare a destra di quello richiesto",
                3 => "Fissa una parte dal menu e la procedura riadatta il resto · \"Tutto automatico\" torna alla scelta più semplice",
                4 => "Il salto arancione è il percorso: il margine è la distanza tra il segnale all'antenna B e la sensibilità più l'evanescenza",
                _ => "Lo schema completo con i livelli · esporta il disegno con il pulsante in alto a destra",
            },
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let picker = pick_list(Procedure::ALL.to_vec(), Some(self.procedure()), |p| {
            Message::Guide(Msg::Procedure(p))
        })
        .width(Length::Fill)
        .padding([5, 8])
        .text_size(theme::TEXT_SM);
        let body = match self.procedure() {
            Procedure::Wireless => self.wireless.view_left(),
        };
        container(
            column![widgets::section("Procedura guidata"), picker, body]
                .spacing(8)
                .padding(iced::Padding {
                    top: 10.0,
                    right: 10.0,
                    bottom: 10.0,
                    left: 12.0,
                }),
        )
        .width(330)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        match self.procedure() {
            Procedure::Wireless => self.wireless.view_center(),
        }
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        match self.procedure() {
            Procedure::Wireless => self.wireless.view_results(),
        }
    }
}
