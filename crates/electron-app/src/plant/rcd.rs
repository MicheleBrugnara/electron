//! Differenziale nel sistema TT: corrente di guasto verso terra, tensione di contatto,
//! verifica RA·IΔn ≤ 50 V e tempo di intervento, a confronto con un magnetotermico.

use iced::widget::{checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Element, Length};

use electron_core::units::format_si;
use electron_power::protection::{max_earth_resistance, rcd_max_time, Curve, RcdKind, NEVER};

use super::protections::{band, time_text};
use super::tcc::{log_space, Band, Marker, Tcc};
use super::{check_row, choice_picker, Choice, Kind, DOWN_COLOR, MARK_COLOR, UP_COLOR};
use crate::power::{card, field_row, kv, num, title};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

/// Tensione di fase della rete.
const U0: f64 = 230.0;
/// Tensione di contatto ammessa senza limiti di tempo (ambienti ordinari).
const UL: f64 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Idn(pub f64);

impl std::fmt::Display for Idn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 < 1.0 {
            write!(f, "{} mA", (self.0 * 1000.0).round())
        } else {
            write!(f, "{} A", num(self.0, 0))
        }
    }
}

pub const IDN: [f64; 6] = [0.01, 0.03, 0.1, 0.3, 0.5, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tipo(pub RcdKind);

impl std::fmt::Display for Tipo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            RcdKind::General => "Istantaneo (generale)",
            RcdKind::Selective => "Selettivo, tipo S",
        })
    }
}

/// Un esempio di impianto di terra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Example {
    pub label: &'static str,
    idn: f64,
    kind: RcdKind,
    ra: f64,
    rf: f64,
}

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

pub const EXAMPLES: [Example; 4] = [
    Example {
        label: "Casa con un buon dispersore, 30 mA",
        idn: 0.03,
        kind: RcdKind::General,
        ra: 40.0,
        rf: 0.0,
    },
    Example {
        label: "Terreno roccioso, RA 600 Ω",
        idn: 0.03,
        kind: RcdKind::General,
        ra: 600.0,
        rf: 0.0,
    },
    Example {
        label: "Generale selettivo da 300 mA",
        idn: 0.3,
        kind: RcdKind::Selective,
        ra: 120.0,
        rf: 0.0,
    },
    Example {
        label: "Guasto non franco, 1 kΩ sull'involucro",
        idn: 0.03,
        kind: RcdKind::General,
        ra: 40.0,
        rf: 1000.0,
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    Idn(Idn),
    Kind(Tipo),
    Ra(String),
    Rn(String),
    Rf(String),
    BreakerOn(bool),
    Breaker(Choice),
}

pub struct RcdState {
    idn: f64,
    kind: RcdKind,
    ra: String,
    rn: String,
    rf: String,
    breaker_on: bool,
    breaker: Choice,
}

impl Default for RcdState {
    fn default() -> Self {
        let mut s = RcdState {
            idn: 0.03,
            kind: RcdKind::General,
            ra: String::new(),
            rn: "2".into(),
            rf: String::new(),
            breaker_on: true,
            breaker: Choice {
                kind: Kind::Breaker(Curve::C),
                rating: 16.0,
            },
        };
        s.apply(&EXAMPLES[0]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Plant(super::Msg::Rcd(msg))
}

/// Un numero maggiore o uguale a zero.
fn non_negative(s: &str) -> Option<f64> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// Esempio scelto con l'ambiente di sviluppo.
pub fn example(n: usize) -> Msg {
    Msg::Example(EXAMPLES[n % EXAMPLES.len()])
}

/// Tempo minimo di non intervento (il bordo inferiore della fascia).
fn rcd_min_time(kind: RcdKind, idn: f64, i: f64) -> f64 {
    let x = i / idn;
    if x < 0.5 {
        return NEVER;
    }
    match kind {
        RcdKind::General => 0.01,
        RcdKind::Selective if x >= 5.0 => 0.05,
        RcdKind::Selective if x >= 2.0 => 0.06,
        RcdKind::Selective => 0.13,
    }
}

fn rcd_band(kind: RcdKind, idn: f64, label: String, lo: f64, hi: f64) -> Band {
    Band {
        label,
        color: UP_COLOR,
        points: log_space(lo, hi, 500)
            .into_iter()
            .map(|i| {
                (
                    i,
                    rcd_min_time(kind, idn, i),
                    rcd_max_time(kind, idn, i).unwrap_or(NEVER),
                )
            })
            .collect(),
    }
}

impl RcdState {
    fn apply(&mut self, e: &Example) {
        self.idn = e.idn;
        self.kind = e.kind;
        self.ra = format!("{}", e.ra);
        self.rf = format!("{}", e.rf);
    }

    fn values(&self) -> Option<(f64, f64, f64)> {
        Some((
            positive(&self.ra)?,
            non_negative(&self.rn)?,
            non_negative(&self.rf)?,
        ))
    }

    fn label(&self) -> String {
        format!(
            "ID {}{}",
            Idn(self.idn),
            if self.kind == RcdKind::Selective {
                " S"
            } else {
                ""
            }
        )
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Example(e) => self.apply(&e),
            Msg::Idn(i) => self.idn = i.0,
            Msg::Kind(k) => self.kind = k.0,
            Msg::Ra(s) => self.ra = s,
            Msg::Rn(s) => self.rn = s,
            Msg::Rf(s) => self.rf = s,
            Msg::BreakerOn(b) => self.breaker_on = b,
            Msg::Breaker(c) => self.breaker = c,
        }
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Differenziale"));
        col = col.push(
            pick_list(EXAMPLES, None::<Example>, |e| m(Msg::Example(e)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            row![
                text("Soglia IΔn")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                pick_list(IDN.map(Idn), Some(Idn(self.idn)), |i| m(Msg::Idn(i)))
                    .width(110)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
            ]
            .align_y(Alignment::Center),
        );
        col = col.push(
            pick_list(
                [Tipo(RcdKind::General), Tipo(RcdKind::Selective)],
                Some(Tipo(self.kind)),
                |k| m(Msg::Kind(k)),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(
            text("30 mA protegge anche le persone dal contatto diretto; il selettivo sta a monte di altri differenziali.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Sistema TT"));
        col = col.push(field_row(
            "Terra dell'impianto RA",
            &self.ra,
            positive(&self.ra).is_some(),
            "Ω",
            |s| m(Msg::Ra(s)),
        ));
        col = col.push(field_row(
            "Terra della cabina RN",
            &self.rn,
            non_negative(&self.rn).is_some(),
            "Ω",
            |s| m(Msg::Rn(s)),
        ));
        col = col.push(field_row(
            "Resistenza del guasto",
            &self.rf,
            non_negative(&self.rf).is_some(),
            "Ω",
            |s| m(Msg::Rf(s)),
        ));
        col = col.push(
            text("RA comprende il dispersore e il conduttore di protezione; 0 Ω di guasto vuol dire contatto franco della fase con la massa.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Confronto"));
        col = col.push(
            checkbox(self.breaker_on)
                .label("Mostra il magnetotermico della linea")
                .on_toggle(|b| m(Msg::BreakerOn(b)))
                .text_size(theme::TEXT_SM),
        );
        if self.breaker_on {
            col = col.push(choice_picker(self.breaker, |c| m(Msg::Breaker(c))));
        }
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let (lo, hi) = (self.idn * 0.2, 2000.0);
        let mut chart = Tcc {
            bands: vec![rcd_band(self.kind, self.idn, self.label(), lo, hi)],
            curves: Vec::new(),
            markers: Vec::new(),
            i_range: (lo, hi),
            t_range: (0.002, 10_000.0),
            header: "Il differenziale vede la corrente che va a terra, non il sovraccarico".into(),
            unit: "A",
        };
        if self.breaker_on {
            let d = self.breaker.device();
            chart.bands.push(band(
                &d,
                self.breaker.short(),
                DOWN_COLOR,
                d.rating() * 0.8,
                hi,
            ));
        }
        chart.markers.push(Marker {
            i: self.idn,
            label: format!("IΔn {}", Idn(self.idn)),
            color: UP_COLOR,
        });
        if let Some((ra, rn, rf)) = self.values() {
            let ig = U0 / (ra + rn + rf);
            chart.markers.push(Marker {
                i: ig,
                label: format!("guasto {}", format_si(ig, "A")),
                color: MARK_COLOR,
            });
        }
        let toolbar = row![
            icons::icon(icons::Glyph::Breaker, 16.0, icons::Tone::Accent),
            text("Guasto verso terra")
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
                "differenziale",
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
        let Some((ra, rn, rf)) = self.values() else {
            col = col.push(
                text("Alcuni campi non sono validi: correggi quelli in rosso.")
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let ig = U0 / (ra + rn + rf);
        let ut = ra * ig;
        let ra_max = max_earth_resistance(self.idn);
        let coord = ra * self.idn <= UL;
        let trip = rcd_max_time(self.kind, self.idn, ig);

        let mut k = column![title("Guasto a terra".into())].spacing(5);
        k = k.push(kv("Corrente di guasto", format_si(ig, "A")));
        k = k.push(kv("Tensione sulla massa", format_si(ut, "V")));
        k = k.push(kv(
            "Rapporto con la soglia",
            format!(
                "{} × IΔn",
                num(ig / self.idn, if ig / self.idn < 10.0 { 1 } else { 0 })
            ),
        ));
        k = k.push(
            text("Ig = U0 / (RA + RN + Rguasto): la corrente torna alla cabina attraverso il terreno.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(card(k));

        let mut k = column![title(self.label())].spacing(8);
        k = k.push(check_row(
            coord,
            "RA · IΔn ≤ 50 V".into(),
            format!(
                "{} Ω × {} = {}; con questa soglia RA può arrivare a {}",
                num(ra, if ra < 10.0 { 1 } else { 0 }),
                Idn(self.idn),
                format_si(ra * self.idn, "V"),
                format_si(ra_max, "Ω")
            ),
        ));
        k = k.push(check_row(
            trip.is_some(),
            match trip {
                Some(t) => format!("Interviene entro {}", time_text(t)),
                None => "Non interviene".into(),
            },
            if trip.is_some() {
                "Tempo massimo garantito dalla norma (CEI EN 61008 e 61009).".into()
            } else {
                "La corrente di guasto è sotto la soglia: la massa resta in tensione, ma sotto 50 V se RA · IΔn ≤ 50 V.".into()
            },
        ));
        k = k.push(
            text(if coord {
                "Le masse non possono restare a una tensione pericolosa: l'impianto è protetto."
            } else {
                "La terra è troppo alta per questa soglia: migliora il dispersore o usa un differenziale più sensibile."
            })
            .size(theme::TEXT_SM)
            .style(if coord {
                theme::text_accent
            } else {
                theme::text_danger
            }),
        );
        col = col.push(card(k));

        if self.breaker_on {
            let d = self.breaker.device();
            let t = d.max_time(ig);
            let k = column![
                title(format!("Solo il {}?", self.breaker.short())),
                kv(
                    "Intervento con il guasto",
                    if t.is_finite() {
                        format!("entro {}", time_text(t))
                    } else {
                        "non interviene".into()
                    }
                ),
                kv(
                    "Serve per lo sgancio rapido",
                    format_si(d.instant_current(), "A")
                ),
                text(
                    "Nel sistema TT la corrente di guasto è di pochi ampere: il magnetotermico \
                     non la vede, per questo il differenziale è obbligatorio."
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
            ]
            .spacing(5);
            col = col.push(card(k));
        }
        thin(iced::widget::scrollable(col)).into()
    }
}
