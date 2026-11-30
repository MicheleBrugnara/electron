//! Parametri d'antenna: impedenza, VSWR e return loss in banda, diagramma di radiazione,
//! direttività e guadagno, schiera per l'angolo d'arrivo e collegamento di Friis.

use std::f64::consts::PI;

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{button, column, container, pick_list, row, space, text, text_input, Column};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Task, Theme};

use electron_core::units::format_si;
use electron_rf::antenna::{self, Patch, C0};
use electron_rf::{smith, touchstone, Complex};

use electron_rf::equivalent::{self, Topology};

use super::circuit;
use super::smith_chart::complex_si;
use super::{field, number, positive, thin};
use crate::export::Surface;
use crate::{icons, plot, theme, widgets, Message};

const E_COLOR: Color = Color::from_rgb(0.984, 0.573, 0.235);
const H_COLOR: Color = Color::from_rgb(0.22, 0.741, 0.973);
const ARRAY_COLOR: Color = Color::from_rgb(0.29, 0.871, 0.502);

/// Il tipo d'antenna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dipole,
    Monopole,
    Patch,
    File,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Dipole, Kind::Monopole, Kind::Patch, Kind::File];
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Kind::Dipole => "Dipolo",
            Kind::Monopole => "Monopolo su piano di massa",
            Kind::Patch => "Patch in microstriscia",
            Kind::File => "Misura da file .s1p",
        })
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Kind(Kind),
    F0(String),
    BandLo(String),
    BandHi(String),
    Length(String),
    Resonant,
    Diameter(String),
    Er(String),
    Thickness(String),
    Efficiency(String),
    Elements(String),
    Spacing(String),
    Steer(String),
    Arrival(String),
    Ptx(String),
    Distance(String),
    Grx(String),
    Sensitivity(String),
    Open,
    Opened(Option<(String, String)>),
    /// Porta l'impedenza a f0 nella carta di Smith per progettare l'adattamento.
    ToSmith,
}

/// Un file .s1p letto: nome, misure (frequenza, Γ) e impedenza di riferimento.
type Measured = (String, Vec<(f64, Complex)>, f64);

/// Impedenza a f0, f0 e banda, da portare nella carta di Smith.
pub type ForSmith = (Complex, f64, Option<(f64, f64)>);

pub struct AntennaState {
    kind: Kind,
    f0: String,
    band_lo: String,
    band_hi: String,
    /// Lunghezza totale del dipolo (o altezza del monopolo), in mm.
    length: String,
    diameter: String,
    er: String,
    thickness: String,
    efficiency: String,
    elements: String,
    spacing: String,
    steer: String,
    arrival: String,
    ptx: String,
    distance: String,
    grx: String,
    sensitivity: String,
    /// Nome, misure (frequenza, Γ) e impedenza di riferimento del file .s1p.
    file: Option<Measured>,
    error: Option<String>,
}

impl Default for AntennaState {
    fn default() -> Self {
        let mut s = AntennaState {
            kind: Kind::Dipole,
            f0: "2.44G".into(),
            band_lo: "2.4G".into(),
            band_hi: "2.4835G".into(),
            length: String::new(),
            diameter: "1".into(),
            er: "4.4".into(),
            thickness: "1.6".into(),
            efficiency: "90".into(),
            elements: "4".into(),
            spacing: "0.5".into(),
            steer: "0".into(),
            arrival: "30".into(),
            ptx: "0".into(),
            distance: "10".into(),
            grx: "0".into(),
            sensitivity: "-95".into(),
            file: None,
            error: None,
        };
        s.set_resonant();
        s
    }
}

/// Il modello calcolato.
enum Model {
    Wire { l: f64, a: f64, monopole: bool },
    Patch(Patch),
    File(Vec<(f64, Complex)>, f64),
}

/// Un numero con un minimo e un massimo.
fn within(s: &str, lo: f64, hi: f64) -> Option<f64> {
    number(s).filter(|v| *v >= lo && *v <= hi)
}

impl AntennaState {
    fn set_resonant(&mut self) {
        let Some(f) = positive(&self.f0) else { return };
        let a = positive(&self.diameter).unwrap_or(1.0) * 1e-3 / 2.0;
        let l = antenna::resonant_dipole_length(f, a);
        let l = if self.kind == Kind::Monopole {
            l / 2.0
        } else {
            l
        };
        self.length = format!("{:.1}", l * 1e3);
    }

    fn model(&self) -> Option<Model> {
        let f0 = positive(&self.f0)?;
        match self.kind {
            Kind::Dipole | Kind::Monopole => {
                let l = positive(&self.length)? * 1e-3;
                let a = positive(&self.diameter)? * 1e-3 / 2.0;
                let monopole = self.kind == Kind::Monopole;
                let full = if monopole { 2.0 * l } else { l };
                // Il modello vale per fili sottili e lunghezze sotto circa 0,9 λ.
                (full / (C0 / f0) < 0.9 && a < full / 20.0).then_some(Model::Wire {
                    l: full,
                    a,
                    monopole,
                })
            }
            Kind::Patch => Some(Model::Patch(Patch::design(
                f0,
                within(&self.er, 1.0, 20.0)?,
                positive(&self.thickness)? * 1e-3,
                50.0,
            ))),
            Kind::File => self
                .file
                .as_ref()
                .map(|(_, d, z0)| Model::File(d.clone(), *z0)),
        }
    }

    fn band(&self) -> Option<(f64, f64)> {
        let (a, b) = (positive(&self.band_lo)?, positive(&self.band_hi)?);
        (b > a).then_some((a, b))
    }

    /// L'impedenza a `f`.
    fn impedance(model: &Model, f: f64) -> Complex {
        match model {
            Model::Wire { l, a, monopole } => {
                let z = antenna::dipole_impedance(*l, *a, f);
                if *monopole {
                    z * 0.5
                } else {
                    z
                }
            }
            Model::Patch(p) => p.impedance(f),
            Model::File(d, z0) => {
                // Interpolazione lineare di Γ, poi impedenza.
                let g = interp(d, f);
                smith::impedance(g, *z0)
            }
        }
    }

    /// Direttività (rapporto), se il modello ha un diagramma.
    fn directivity(model: &Model, f0: f64) -> Option<f64> {
        match model {
            Model::Wire { l, monopole, .. } => {
                let ll = l / (C0 / f0);
                let d = antenna::directivity_axial(|t| antenna::dipole_field(ll, t));
                Some(if *monopole { 2.0 * d } else { d })
            }
            Model::Patch(p) => Some(p.directivity()),
            Model::File(..) => None,
        }
    }

    /// Lo schema equivalente: il trasmettitore a 50 Ω collegato all'antenna, disegnata
    /// come il circuito RLC che ha la stessa impedenza attorno a `f0`.
    fn diagram(m: &Model, f0: f64) -> circuit::Diagram {
        let z = Self::impedance(m, f0);
        let fit = equivalent::fit(|f| Self::impedance(m, f), f0)
            .unwrap_or_else(|| equivalent::simple(z, f0));
        let what = match m {
            Model::Wire {
                monopole: false, ..
            } => "dipolo",
            Model::Wire { monopole: true, .. } => "monopolo",
            Model::Patch(_) => "patch",
            Model::File(..) => "antenna misurata",
        };
        let r_name = match m {
            Model::Wire { .. } => "Rrad",
            _ => "R",
        };
        let title = match fit.topology {
            Topology::Series => format!("{what} (RLC serie)"),
            Topology::Parallel => format!("{what} (RLC parallelo)"),
            Topology::Simple => format!("{what} a {}", format_si(f0, "Hz")),
        };
        let g = smith::gamma(z, 50.0).abs();
        let mut side = Vec::new();
        match circuit::rlc_summary(&fit) {
            Some(s) => side.push(s),
            None => side.push("Nessuna risonanza vicina: R e X valgono solo qui.".into()),
        }
        side.push(match m {
            Model::Wire { .. } => "Rrad: la potenza che «consuma» è quella irradiata.".to_string(),
            Model::Patch(_) => "R: la radiazione vista dal punto d'alimentazione.".into(),
            Model::File(..) => "R: potenza irradiata più le perdite dell'antenna.".into(),
        });
        side.push(format!("Verso 50 Ω: {}", circuit::match_summary(g)));
        side.push("«Porta sulla carta di Smith» per adattarla.".into());
        circuit::Diagram {
            title: format!("Circuito equivalente attorno a {}", format_si(f0, "Hz")),
            source: ("trasmettitore".into(), "50 Ω".into()),
            parts: Vec::new(),
            load: circuit::rlc(&fit, &title, [r_name, "La", "Ca"]),
            notes: vec![circuit::Note::right(format!("Za {}", complex_si(z, "Ω")))],
            side,
            compact: false,
        }
    }

    /// L'impedenza alla frequenza di progetto, con la banda, per la carta di Smith.
    pub fn for_smith(&self) -> Option<ForSmith> {
        let f0 = positive(&self.f0)?;
        let m = self.model()?;
        Some((Self::impedance(&m, f0), f0, self.band()))
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Kind(k) => {
                let was_wire = matches!(self.kind, Kind::Dipole | Kind::Monopole);
                self.kind = k;
                if matches!(k, Kind::Dipole | Kind::Monopole) {
                    self.set_resonant();
                    if !was_wire {
                        self.efficiency = "90".into();
                    }
                }
                if k == Kind::Patch {
                    // Su FR4 la patch perde molto nel dielettrico.
                    self.efficiency = "60".into();
                }
            }
            Msg::F0(s) => self.f0 = s,
            Msg::BandLo(s) => self.band_lo = s,
            Msg::BandHi(s) => self.band_hi = s,
            Msg::Length(s) => self.length = s,
            Msg::Resonant => self.set_resonant(),
            Msg::Diameter(s) => self.diameter = s,
            Msg::Er(s) => self.er = s,
            Msg::Thickness(s) => self.thickness = s,
            Msg::Efficiency(s) => self.efficiency = s,
            Msg::Elements(s) => self.elements = s,
            Msg::Spacing(s) => self.spacing = s,
            Msg::Steer(s) => self.steer = s,
            Msg::Arrival(s) => self.arrival = s,
            Msg::Ptx(s) => self.ptx = s,
            Msg::Distance(s) => self.distance = s,
            Msg::Grx(s) => self.grx = s,
            Msg::Sensitivity(s) => self.sensitivity = s,
            Msg::Open => {
                return Task::perform(
                    async {
                        let handle = rfd::AsyncFileDialog::new()
                            .add_filter("Riflessione (Touchstone)", &["s1p", "S1P"])
                            .pick_file()
                            .await?;
                        let path = handle.path().to_path_buf();
                        let text = std::fs::read_to_string(&path).ok()?;
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        Some((name, text))
                    },
                    |r| Message::Rf(super::Msg::Antenna(Msg::Opened(r))),
                );
            }
            Msg::Opened(None) => {}
            Msg::Opened(Some((name, text))) => match touchstone::parse_s1p(&text) {
                Ok((z0, d)) if !d.is_empty() => {
                    let (lo, hi) = (d[0].0, d[d.len() - 1].0);
                    if let Some(f) = positive(&self.f0) {
                        if f < lo || f > hi {
                            self.f0 = field((lo + hi) / 2.0);
                        }
                    }
                    self.file = Some((name, d, z0));
                    self.kind = Kind::File;
                    self.error = None;
                }
                Ok(_) => self.error = Some(format!("{name} non contiene misure.")),
                Err(e) => self.error = Some(format!("Non riesco a leggere {name}: {e}")),
            },
            // La gestisce l'area RF, che conosce anche la carta di Smith.
            Msg::ToSmith => {}
        }
        Task::none()
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let an = |m: Msg| Message::Rf(super::Msg::Antenna(m));
        let field_row = |label: &'static str,
                         value: &str,
                         ok: bool,
                         unit: &'static str,
                         on: fn(String) -> Msg|
         -> Element<'_, Message> {
            row![
                text(label)
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                text_input("", value)
                    .on_input(move |s| Message::Rf(super::Msg::Antenna(on(s))))
                    .style(theme::input(ok))
                    .padding([4, 8])
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(90),
                text(unit)
                    .size(theme::TEXT_SM)
                    .style(theme::text_muted)
                    .width(30),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Antenna"));
        col = col.push(
            pick_list(Kind::ALL, Some(self.kind), move |k| an(Msg::Kind(k)))
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(field_row(
            "Frequenza",
            &self.f0,
            positive(&self.f0).is_some(),
            "Hz",
            Msg::F0,
        ));
        let band_ok = self.band().is_some();
        col = col.push(field_row(
            "Banda da",
            &self.band_lo,
            band_ok,
            "Hz",
            Msg::BandLo,
        ));
        col = col.push(field_row("a", &self.band_hi, band_ok, "Hz", Msg::BandHi));
        let model_ok = self.model().is_some();
        match self.kind {
            Kind::Dipole | Kind::Monopole => {
                col = col.push(field_row(
                    if self.kind == Kind::Dipole {
                        "Lunghezza totale"
                    } else {
                        "Altezza"
                    },
                    &self.length,
                    model_ok,
                    "mm",
                    Msg::Length,
                ));
                col = col.push(field_row(
                    "Diametro del filo",
                    &self.diameter,
                    model_ok,
                    "mm",
                    Msg::Diameter,
                ));
                col = col.push(
                    button(text("Lunghezza risonante").size(theme::TEXT_SM))
                        .padding([4, 10])
                        .style(theme::secondary)
                        .on_press(an(Msg::Resonant)),
                );
                if let Some(f) = positive(&self.f0) {
                    col = col.push(
                        text(format!(
                            "λ a questa frequenza: {:.1} mm. Il risonante è un po' più corto \
                             di λ/2 (o λ/4): così la reattanza si annulla.",
                            C0 / f * 1e3
                        ))
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                    );
                }
            }
            Kind::Patch => {
                col = col.push(field_row(
                    "Permittività εr",
                    &self.er,
                    within(&self.er, 1.0, 20.0).is_some(),
                    "",
                    Msg::Er,
                ));
                col = col.push(field_row(
                    "Spessore",
                    &self.thickness,
                    positive(&self.thickness).is_some(),
                    "mm",
                    Msg::Thickness,
                ));
                col = col.push(
                    text("FR4: εr ≈ 4,4, spesso 1,6 mm. Rogers RO4350B: εr 3,66, meno perdite.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
            }
            Kind::File => {
                col = col.push(
                    text(match &self.file {
                        Some((name, d, _)) => format!("{name}: {} frequenze", d.len()),
                        None => "Apri un file .s1p misurato con un VNA o dato dal costruttore."
                            .to_string(),
                    })
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary),
                );
            }
        }
        col = col.push(widgets::labeled_button(
            icons::Glyph::Open,
            "Apri .s1p…",
            icons::Tone::Normal,
            Some(an(Msg::Open)),
            theme::secondary,
        ));
        if let Some(e) = &self.error {
            col = col.push(text(e).size(theme::TEXT_SM).style(theme::text_danger));
        }
        col = col.push(field_row(
            "Efficienza",
            &self.efficiency,
            within(&self.efficiency, 1.0, 100.0).is_some(),
            "%",
            Msg::Efficiency,
        ));
        col = col.push(
            button(
                row![
                    icons::icon(icons::Glyph::Smith, 14.0, icons::Tone::OnAccent),
                    text("Adattala nella carta di Smith")
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 12])
            .style(theme::primary)
            .on_press_maybe(model_ok.then(|| an(Msg::ToSmith))),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Schiera per l'angolo d'arrivo"));
        col = col.push(field_row(
            "Elementi",
            &self.elements,
            within(&self.elements, 1.0, 16.0).is_some(),
            "",
            Msg::Elements,
        ));
        col = col.push(field_row(
            "Distanza",
            &self.spacing,
            within(&self.spacing, 0.05, 2.0).is_some(),
            "λ",
            Msg::Spacing,
        ));
        col = col.push(field_row(
            "Puntamento",
            &self.steer,
            within(&self.steer, -90.0, 90.0).is_some(),
            "°",
            Msg::Steer,
        ));
        col = col.push(field_row(
            "Segnale da",
            &self.arrival,
            within(&self.arrival, -90.0, 90.0).is_some(),
            "°",
            Msg::Arrival,
        ));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Collegamento (spazio libero)"));
        col = col.push(field_row(
            "Potenza trasmessa",
            &self.ptx,
            number(&self.ptx).is_some(),
            "dBm",
            Msg::Ptx,
        ));
        col = col.push(field_row(
            "Distanza",
            &self.distance,
            positive(&self.distance).is_some(),
            "m",
            Msg::Distance,
        ));
        col = col.push(field_row(
            "Guadagno di chi riceve",
            &self.grx,
            number(&self.grx).is_some(),
            "dBi",
            Msg::Grx,
        ));
        col = col.push(field_row(
            "Sensibilità",
            &self.sensitivity,
            number(&self.sensitivity).is_some(),
            "dBm",
            Msg::Sensitivity,
        ));
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let model = self.model();
        let f0 = positive(&self.f0).unwrap_or(2.44e9);
        let n = within(&self.elements, 1.0, 16.0).map_or(1, |v| v.round() as usize);
        let d = within(&self.spacing, 0.05, 2.0).unwrap_or(0.5);
        let steer = within(&self.steer, -90.0, 90.0).unwrap_or(0.0).to_radians();
        let arrival = within(&self.arrival, -90.0, 90.0).map(f64::to_radians);
        let pattern = Pattern {
            curves: match &model {
                Some(m) => pattern_curves(m, f0, n, d, steer),
                None => Vec::new(),
            },
            arrival: arrival.filter(|_| n > 1),
            hint: match (&model, self.kind) {
                (None, Kind::File) => "Apri un file .s1p per vedere l'impedenza.",
                (None, _) => "Correggi i campi in rosso.",
                (Some(Model::File(..)), _) if n == 1 => {
                    "Un .s1p contiene solo la riflessione: il diagramma non c'è."
                }
                _ => "",
            },
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Antenna, 16.0, icons::Tone::Accent),
            text("Diagramma di radiazione")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Teoria delle antenne",
                icons::Tone::Normal,
                Some(Message::ShowSheet("antenne")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "Hz",
            y_unit: "dB",
            y2_unit: "",
            series: Vec::new(),
            header: String::new(),
            hint: "Scrivi una banda valida per vedere |S11| in frequenza.".into(),
        };
        if let (Some(m), Some((lo, hi))) = (&model, self.band()) {
            let span = (hi - lo).max(f0 * 0.02);
            let (a, b) = match m {
                Model::File(d, _) => (d[0].0, d[d.len() - 1].0),
                _ => ((lo - 2.0 * span).max(f0 * 0.3), hi + 2.0 * span),
            };
            let fs: Vec<f64> = (0..241).map(|i| a + (b - a) * i as f64 / 240.0).collect();
            let gs: Vec<f64> = fs
                .iter()
                .map(|&f| smith::gamma(Self::impedance(m, f), 50.0).abs())
                .collect();
            chart.x = fs;
            chart.series.push(plot::Series {
                label: "|S11|".into(),
                values: gs.iter().map(|g| 20.0 * g.max(1e-6).log10()).collect(),
                color: H_COLOR,
                right_axis: false,
                dashed: false,
            });
            chart.series.push(plot::Series {
                label: "VSWR".into(),
                values: gs.iter().map(|g| smith::vswr(*g).min(10.0)).collect(),
                color: E_COLOR,
                right_axis: true,
                dashed: true,
            });
            chart.header = "Rispetto a 50 Ω, senza rete di adattamento".into();
        }
        let mut col = column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                pattern,
                "diagramma-di-radiazione",
                Length::Fill,
                Length::Fill
            ))
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 12.0
            })
            .height(Length::Fill),
        ];
        if let Some(m) = &model {
            col = col.push(widgets::hrule());
            col = col.push(
                container(crate::export::chart(
                    Self::diagram(m, f0),
                    "antenna-circuito-equivalente",
                    Length::Fill,
                    circuit::HEIGHT,
                ))
                .padding([6, 12])
                .style(theme::panel),
            );
        }
        col.push(widgets::hrule())
            .push(
                container(crate::export::chart(
                    chart,
                    "antenna-adattamento",
                    Length::Fill,
                    190,
                ))
                .padding([8, 12])
                .style(theme::panel),
            )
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
        let kv = |k: String, v: String| -> Element<'static, Message> {
            row![
                text(k)
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                text(v).size(theme::TEXT_SM).font(theme::MONO),
            ]
            .spacing(8)
            .into()
        };
        let title = |s: String| text(s).size(theme::TEXT_MD).font(theme::SANS_SEMIBOLD);
        let (Some(m), Some(f0)) = (self.model(), positive(&self.f0)) else {
            col = col.push(
                text(match self.kind {
                    Kind::File => "Apri un file .s1p.",
                    _ => {
                        "Correggi i campi in rosso. Il modello del dipolo vale per fili \
                         sottili e lunghezze sotto 0,9 λ."
                    }
                })
                .size(theme::TEXT_SM)
                .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };

        // Impedenza.
        let z = Self::impedance(&m, f0);
        let g = smith::gamma(z, 50.0).abs();
        let mut card = column![
            title(format!("Ingresso a {}", format_si(f0, "Hz"))),
            kv("Impedenza".into(), complex_si(z, "Ω")),
            kv("VSWR su 50 Ω".into(), format!("{:.2}", smith::vswr(g))),
            kv(
                "Return loss".into(),
                format!("{:.1} dB", smith::return_loss_db(g))
            ),
        ]
        .spacing(5);
        if let Some((lo, hi)) = self.band() {
            let worst = (0..61)
                .map(|i| {
                    let f = lo + (hi - lo) * i as f64 / 60.0;
                    smith::gamma(Self::impedance(&m, f), 50.0).abs()
                })
                .fold(0.0, f64::max);
            card = card.push(kv(
                "VSWR peggiore in banda".into(),
                format!("{:.2}", smith::vswr(worst)),
            ));
        }
        // Banda per VSWR < 2 attorno a f0.
        let vswr2 = |f: f64| smith::vswr(smith::gamma(Self::impedance(&m, f), 50.0).abs()) < 2.0;
        if vswr2(f0) {
            let edge = |dir: f64| {
                let mut f = f0;
                for _ in 0..2000 {
                    let next = f * (1.0 + dir * 0.0005);
                    if !vswr2(next) {
                        return Some(f);
                    }
                    f = next;
                }
                None
            };
            if let (Some(a), Some(b)) = (edge(-1.0), edge(1.0)) {
                card = card.push(kv(
                    "Banda con VSWR < 2".into(),
                    format!("{} ({:.1} %)", format_si(b - a, "Hz"), (b - a) / f0 * 100.0),
                ));
            }
        }
        match &m {
            Model::Wire { l, monopole, .. } => {
                let shown = if *monopole { l / 2.0 } else { *l };
                card = card.push(kv(
                    "Lunghezza elettrica".into(),
                    format!("{:.3} λ", shown / (C0 / f0)),
                ));
            }
            Model::Patch(p) => {
                card = card.push(kv("Larghezza W".into(), format!("{:.1} mm", p.w * 1e3)));
                card = card.push(kv("Lunghezza L".into(), format!("{:.1} mm", p.l * 1e3)));
                card = card.push(kv(
                    "Resistenza al bordo".into(),
                    format!("{:.0} Ω", p.r_edge),
                ));
                card = card.push(kv(
                    "Inserto per 50 Ω".into(),
                    format!("{:.1} mm", p.inset * 1e3),
                ));
                card = card.push(kv("εr efficace".into(), format!("{:.2}", p.eps_eff)));
            }
            Model::File(..) => {}
        }
        col = col.push(
            container(card)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card),
        );

        // Guadagno.
        let eff = within(&self.efficiency, 1.0, 100.0).unwrap_or(100.0) / 100.0;
        let dir = Self::directivity(&m, f0);
        let gain_dbi = dir.map(|d| 10.0 * (d * eff).log10());
        if let Some(d) = dir {
            let gd = 10.0 * (d * eff).log10();
            let lambda = C0 / f0;
            let ae = lambda * lambda / (4.0 * PI) * d * eff;
            let card = column![
                title("Direttività e guadagno".into()),
                kv("Direttività".into(), format!("{:.2} dBi", 10.0 * d.log10())),
                kv("Efficienza".into(), format!("{:.0} %", eff * 100.0)),
                kv("Guadagno".into(), format!("{gd:.2} dBi")),
                kv("Area efficace".into(), format!("{:.1} cm²", ae * 1e4)),
                text(
                    "dBi: rispetto a un'antenna isotropa ideale. Il guadagno è la \
                     direttività meno le perdite."
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            ]
            .spacing(5);
            col = col.push(
                container(card)
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }

        // Schiera e AoA.
        let n = within(&self.elements, 1.0, 16.0).map_or(1, |v| v.round() as usize);
        let d = within(&self.spacing, 0.05, 2.0);
        let arrival = within(&self.arrival, -90.0, 90.0);
        if let (true, Some(d), Some(th)) = (n > 1, d, arrival) {
            let ph = antenna::aoa_phase(d, th.to_radians()).to_degrees();
            let per_deg = antenna::aoa_phase(d, 1f64.to_radians()).to_degrees();
            let lambda = C0 / f0;
            let mut card = column![
                title("Angolo d'arrivo".into()),
                kv(
                    "Distanza tra le antenne".into(),
                    format!("{:.1} mm", d * lambda * 1e3)
                ),
                kv(format!("Sfasamento a {th:.0}°"), format!("{ph:.1}°")),
                kv(
                    "Sensibilità vicino a 0°".into(),
                    format!("{per_deg:.2}° di fase per grado")
                ),
                kv(
                    "Apertura della schiera".into(),
                    format!("{:.1} mm", (n - 1) as f64 * d * lambda * 1e3)
                ),
            ]
            .spacing(5);
            card = card.push(
                text(if d > 0.5 {
                    "Con più di λ/2 tra le antenne la fase si ripete: angoli diversi danno lo \
                     stesso sfasamento (ambiguità, e lobi di reticolo nel diagramma)."
                } else {
                    "Con λ/2 o meno ogni angolo tra −90° e 90° ha uno sfasamento diverso: \
                     nessuna ambiguità."
                })
                .size(theme::TEXT_XS)
                .style(if d > 0.5 {
                    theme::text_danger
                } else {
                    theme::text_muted
                }),
            );
            col = col.push(
                container(card)
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }

        // Collegamento.
        if let (Some(ptx), Some(dist), Some(grx), Some(sens)) = (
            number(&self.ptx),
            positive(&self.distance),
            number(&self.grx),
            number(&self.sensitivity),
        ) {
            let gtx = gain_dbi.unwrap_or(0.0);
            let prx = antenna::friis_dbm(ptx, gtx, grx, f0, dist);
            let margin = prx - sens;
            // Portata massima nello spazio libero: dove il margine si annulla.
            let range = dist * 10f64.powf(margin / 20.0);
            let card = column![
                title("Collegamento".into()),
                kv(
                    "Attenuazione nello spazio".into(),
                    format!("{:.1} dB", antenna::free_space_loss_db(f0, dist))
                ),
                kv("Potenza ricevuta".into(), format!("{prx:.1} dBm")),
                kv("Margine".into(), format!("{margin:.1} dB")),
                kv("Portata (spazio libero)".into(), format_si(range, "m")),
                text(
                    "In casa muri e persone tolgono facilmente 10–30 dB: la portata vera è \
                     molto più corta. Ogni 6 dB in più raddoppiano la distanza."
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            ]
            .spacing(5);
            col = col.push(
                container(card)
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::card),
            );
        }
        thin(iced::widget::scrollable(col)).into()
    }
}

/// Γ interpolato da un file .s1p.
fn interp(d: &[(f64, Complex)], f: f64) -> Complex {
    if f <= d[0].0 {
        return d[0].1;
    }
    if f >= d[d.len() - 1].0 {
        return d[d.len() - 1].1;
    }
    let i = d.iter().position(|(x, _)| *x > f).unwrap_or(d.len() - 1);
    let (a, b) = (d[i - 1], d[i]);
    let t = (f - a.0) / (b.0 - a.0);
    a.1 + (b.1 - a.1) * t
}

/// Una curva del diagramma polare: campo normalizzato in funzione dell'angolo dall'alto.
struct Curve {
    label: &'static str,
    color: Color,
    /// (angolo in radianti dall'alto, in senso orario; campo normalizzato 0..1).
    points: Vec<(f64, f64)>,
}

fn pattern_curves(m: &Model, f0: f64, n: usize, d: f64, steer: f64) -> Vec<Curve> {
    let sample = |f: &dyn Fn(f64) -> f64| -> Vec<(f64, f64)> {
        let pts: Vec<(f64, f64)> = (0..=720)
            .map(|i| {
                let a = i as f64 / 720.0 * 2.0 * PI;
                (a, f(a))
            })
            .collect();
        let max = pts.iter().map(|p| p.1).fold(1e-12, f64::max);
        pts.into_iter().map(|(a, v)| (a, v / max)).collect()
    };
    let mut out = Vec::new();
    match m {
        Model::Wire { l, monopole, .. } => {
            let ll = l / (C0 / f0);
            // Filo verticale: θ dall'asse, cioè dall'alto.
            out.push(Curve {
                label: "piano E (verticale)",
                color: E_COLOR,
                points: sample(&|a| {
                    // Il monopolo irradia solo sopra il piano di massa.
                    let below = a > PI / 2.0 && a < 3.0 * PI / 2.0;
                    if *monopole && below {
                        0.0
                    } else {
                        antenna::dipole_field(ll, a).abs()
                    }
                }),
            });
            out.push(Curve {
                label: "piano H (orizzontale)",
                color: H_COLOR,
                points: sample(&|_| 1.0),
            });
        }
        Model::Patch(p) => {
            let half = |a: f64, e: bool| {
                // θ dalla normale (in alto); dietro il piano di massa non irradia.
                let t = if a > PI { a - 2.0 * PI } else { a };
                if t.abs() >= PI / 2.0 {
                    0.0
                } else {
                    p.field(t, e)
                }
            };
            out.push(Curve {
                label: "piano E",
                color: E_COLOR,
                points: sample(&|a| half(a, true)),
            });
            out.push(Curve {
                label: "piano H",
                color: H_COLOR,
                points: sample(&|a| half(a, false)),
            });
        }
        Model::File(..) => {}
    }
    if n > 1 {
        // La schiera nel piano orizzontale: elemento × fattore di schiera. Per un filo
        // verticale l'elemento è omnidirezionale; per la patch si usa il piano H.
        let element = |t: f64| match m {
            Model::Patch(p) => {
                if t.abs() >= PI / 2.0 {
                    0.0
                } else {
                    p.field(t, false)
                }
            }
            _ => 1.0,
        };
        out.push(Curve {
            label: "schiera (orizzontale)",
            color: ARRAY_COLOR,
            points: sample(&|a| {
                let t = if a > PI { a - 2.0 * PI } else { a };
                element(t) * antenna::array_factor(n, d, steer, t)
            }),
        });
    }
    out
}

struct Pattern {
    curves: Vec<Curve>,
    arrival: Option<f64>,
    hint: &'static str,
}

impl Pattern {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        _state: &(),
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        use iced::widget::text::Alignment as A;
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme::SCREEN_BG);
        let text_color = theme::SCREEN_TEXT;
        let muted = Color {
            a: 0.62,
            ..text_color
        };
        let grid = Color::from_rgba(0.6, 0.7, 0.8, 0.2);
        let c = Point::new(bounds.width / 2.0, bounds.height / 2.0 + 6.0);
        let r = (bounds.width.min(bounds.height) / 2.0 - 34.0).max(40.0);
        let label = |frame: &mut S, s: String, p: Point, col: Color, ax| {
            frame.fill_text(Text {
                content: s,
                position: p,
                color: col,
                size: 10.5.into(),
                font: theme::MONO,
                align_x: ax,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        // Anelli a 0, −10, −20, −30 dB.
        const RANGE: f64 = 30.0;
        let rad = |v: f64| {
            let db = 20.0 * v.max(1e-9).log10();
            ((db + RANGE) / RANGE).clamp(0.0, 1.0) as f32 * r
        };
        for k in 0..=3 {
            let rr = r * (1.0 - k as f32 / 3.0);
            if rr <= 0.0 {
                continue;
            }
            frame.stroke(
                &Path::circle(c, rr),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            label(
                frame,
                format!("{} dB", -10 * k),
                Point::new(c.x + 0.5 * rr + 4.0, c.y + 0.866 * rr - 2.0),
                muted,
                A::Left,
            );
        }
        for k in 0..12 {
            let a = k as f32 * PI as f32 / 6.0;
            let p = Point::new(c.x + r * a.sin(), c.y - r * a.cos());
            frame.stroke(
                &Path::line(c, p),
                Stroke::default().with_color(grid).with_width(1.0),
            );
            let deg = k * 30;
            let shown = if deg > 180 { deg - 360 } else { deg };
            label(
                frame,
                format!("{shown}°"),
                Point::new(c.x + (r + 16.0) * a.sin(), c.y - (r + 14.0) * a.cos()),
                muted,
                A::Center,
            );
        }
        if self.curves.is_empty() {
            frame.fill_text(Text {
                content: self.hint.into(),
                position: Point::new(12.0, 12.0),
                color: muted,
                size: 12.0.into(),
                font: theme::MONO,
                ..Text::default()
            });
            return;
        }
        for curve in &self.curves {
            let path = Path::new(|b| {
                for (i, (a, v)) in curve.points.iter().enumerate() {
                    let rr = rad(*v);
                    let p = Point::new(c.x + rr * (*a as f32).sin(), c.y - rr * (*a as f32).cos());
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
            });
            frame.fill(
                &path,
                Color {
                    a: 0.08,
                    ..curve.color
                },
            );
            frame.stroke(
                &path,
                Stroke::default()
                    .with_color(curve.color)
                    .with_width(2.2)
                    .with_line_join(canvas::LineJoin::Round),
            );
        }
        if let Some(t) = self.arrival {
            let a = t as f32;
            let tip = Point::new(c.x + r * 0.92 * a.sin(), c.y - r * 0.92 * a.cos());
            let tail = Point::new(c.x + (r + 4.0) * a.sin(), c.y - (r + 4.0) * a.cos());
            let stroke = Stroke::default()
                .with_color(theme::CHANNELS[0])
                .with_width(2.0);
            frame.stroke(&Path::line(tail, c), stroke);
            frame.fill(&Path::circle(tip, 4.0), theme::CHANNELS[0]);
            label(
                frame,
                "segnale".into(),
                Point::new(tip.x + 8.0, tip.y),
                theme::CHANNELS[0],
                A::Left,
            );
        }
        let mut y = 14.0;
        for curve in &self.curves {
            let x = bounds.width - 14.0;
            frame.stroke(
                &Path::line(Point::new(x - 12.0, y), Point::new(x, y)),
                Stroke::default().with_color(curve.color).with_width(2.4),
            );
            label(
                frame,
                curve.label.into(),
                Point::new(x - 18.0, y),
                muted,
                A::Right,
            );
            y += 16.0;
        }
        frame.fill_text(Text {
            content: "0° in alto: l'asse del filo, o la normale alla patch.\n\
                      La schiera è vista dall'alto: 0° è davanti."
                .into(),
            position: Point::new(12.0, 10.0),
            color: muted,
            size: 11.0.into(),
            font: theme::MONO,
            ..Text::default()
        });
    }
}

impl canvas::Program<Message> for Pattern {
    type State = ();

    fn draw(
        &self,
        state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        self.paint(&mut frame, state, theme, bounds, cursor);
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn il_dipolo_di_partenza_e_risonante() {
        let s = AntennaState::default();
        let (z, f0, _) = s.for_smith().unwrap();
        assert_eq!(f0, 2.44e9);
        // Lunghezza arrotondata a 0,1 mm: la reattanza resta piccola.
        assert!(z.im.abs() < 3.0, "{z}");
        // Con un filo da 1 mm (non sottilissimo) la resistenza è un po' sotto i 73 Ω.
        assert!(z.re > 55.0 && z.re < 73.0, "{z}");
    }
}

crate::paintable!(Pattern, ());
