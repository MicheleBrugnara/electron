//! La scheda della cabina MT/BT: carico, trasformatore, rete e terra, con il rendimento e
//! la corrente di inserzione.

use iced::widget::{checkbox, column, space, text, Column};
use iced::{Color, Element};

use electron_industry::substation::{Kind, Substation, PG_I2, PG_I3, PG_T2, PG_T3, SIZES};
use electron_industry::{current, power, qty};

use super::{
    chart_box, checks_card, kv, labeled, m, menu, requirements_card, toolbar, Field, IndustryState,
    KindC, KvC, Msg, SnC,
};
use crate::dsp::chart::{Chart, Marker, Region, Series};
use crate::power::{card, num, title};
use crate::{icons, theme, widgets, Message};

const TRIP: Color = Color::from_rgba(0.97, 0.36, 0.36, 0.16);

/// Il rendimento del trasformatore al variare del carico.
pub(super) fn efficiency_chart(s: &Substation) -> Chart {
    let r = s.report();
    let pts = |pf: f64| -> Vec<(f64, f64)> {
        (2..=125)
            .map(|k| {
                let x = k as f64 / 100.0;
                (x * 100.0, s.efficiency(x, pf) * 100.0)
            })
            .collect()
    };
    let mut c = Chart::new((0.0, 125.0), (96.0, 100.0));
    c.series
        .push(Series::line("cos φ 1", theme::CHANNELS[0], pts(1.0)));
    c.series.push(Series::line(
        format!("cos φ {}", num(s.pf_target, 2)),
        theme::CHANNELS[1],
        pts(s.pf_target),
    ));
    let best = (r.p0 / r.pk).sqrt() * 100.0;
    c.markers.push(Marker {
        x: r.load_factor * 100.0,
        label: format!("progetto {} %", num(r.load_factor * 100.0, 0)),
        color: Color::from_rgb(0.984, 0.573, 0.235),
    });
    c.markers.push(Marker {
        x: best,
        label: format!("massimo {} %", num(best, 0)),
        color: Color::from_rgb(0.29, 0.87, 0.5),
    });
    c.x_fmt = |v| format!("{} %", v.round());
    c.y_fmt = |v| format!("{} %", num(v, 1));
    c.header = format!(
        "Rendimento di un {} kVA {} · massimo dove le perdite nel rame uguagliano quelle a \
         vuoto (P0 {} W, Pk {} W)",
        num(r.sn_kva, 0),
        s.kind.label().to_lowercase(),
        num(r.p0, 0),
        num(r.pk, 0)
    );
    let mut c = c.fit_y();
    c.y_range.1 = c.y_range.1.min(100.0);
    c
}

/// La corrente di inserzione che si smorza, con le zone in cui scatta la PG.
pub(super) fn inrush_chart(s: &Substation) -> Chart {
    let pts: Vec<(f64, f64)> = (0..=300)
        .map(|k| {
            let t = k as f64 / 300.0;
            (t, s.inrush(t))
        })
        .collect();
    let peak = s.inrush(0.0);
    let mut c = Chart::new((0.0, 1.0), (0.0, (peak.max(PG_I3) * 1.15).max(10.0)));
    c.regions.push(Region {
        x: (PG_T3, f64::INFINITY),
        y: (PG_I3, f64::INFINITY),
        color: TRIP,
    });
    c.regions.push(Region {
        x: (PG_T2, f64::INFINITY),
        y: (PG_I2, f64::INFINITY),
        color: TRIP,
    });
    c.series.push(Series::line(
        "corrente di inserzione (valore efficace)",
        theme::CHANNELS[0],
        pts,
    ));
    c.markers.push(Marker {
        x: PG_T3,
        label: format!("I>>> {} A", num(PG_I3, 0)),
        color: Color::from_rgb(0.97, 0.36, 0.36),
    });
    c.markers.push(Marker {
        x: PG_T2,
        label: format!("I>> {} A", num(PG_I2, 0)),
        color: Color::from_rgb(0.97, 0.36, 0.36),
    });
    c.x_fmt = |v| format!("{} s", num(v, 1));
    c.y_fmt = |v| format!("{} A", v.round());
    c.header = format!(
        "Inserzione del trasformatore vista in MT (stima) · nelle zone rosse la protezione \
         generale scatterebbe · picco {}",
        current(peak)
    );
    c
}

impl IndustryState {
    pub(super) fn cabin_left(&self) -> Element<'_, Message> {
        let c = self.cabin();
        let mut col = Column::new().spacing(theme::SPACE_SM);
        if self.project.substation.is_none() {
            col = col.push(
                checkbox(false)
                    .label("Aggiungi la cabina al progetto")
                    .on_toggle(|b| m(Msg::UseCabin(b)))
                    .text_size(theme::TEXT_SM),
            );
        }
        col = col.push(widgets::section("Carico"));
        col = col.push(self.field("Potenza installata", Field::LoadKw, "kW"));
        col = col.push(self.field("Contemporaneità", Field::Demand, ""));
        col = col.push(self.field("Riserva per ampliamenti", Field::Margin, ""));
        col = col.push(self.field("cos φ dei carichi", Field::Pf, ""));
        col = col.push(self.field("cos φ dopo il rifasamento", Field::PfTarget, ""));
        col = col.push(
            text("Riserva come frazione: 0,2 vuol dire il 20 % in più per gli ampliamenti futuri.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Trasformatore"));
        let mut sizes: Vec<SnC> = vec![SnC(None)];
        sizes.extend(SIZES.iter().map(|s| SnC(Some(*s))));
        col = col.push(labeled(
            "Potenza",
            menu(sizes, Some(SnC(c.sn_kva)), |s| m(Msg::Sn(s))),
        ));
        col = col.push(labeled(
            "Isolamento",
            menu(
                Kind::ALL.iter().map(|k| KindC(*k)).collect(),
                Some(KindC(c.kind)),
                |k| m(Msg::Kind(k)),
            ),
        ));
        col = col.push(self.field("Ore a pieno carico all'anno", Field::Hours, "h"));
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Rete del distributore"));
        col = col.push(labeled(
            "Tensione",
            menu(vec![KvC(15.0), KvC(20.0)], Some(KvC(c.mv_kv)), |k| {
                m(Msg::Kv(k))
            }),
        ));
        col = col.push(self.field("Corrente di corto MT", Field::MvIcc, "kA"));
        col = col.push(self.field("Corrente di guasto a terra IE", Field::Ie, "A"));
        col = col.push(self.field("Tempo di eliminazione tF", Field::Tf, "s"));
        col = col.push(self.field("Resistenza di terra RE", Field::Re, "Ω"));
        col = col.push(
            text("IE e tF li comunica il distributore: con il neutro compensato il guasto può durare più di 10 s.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.into()
    }

    pub(super) fn cabin_center(&self) -> Element<'_, Message> {
        let c = self.cabin();
        column![
            toolbar(
                icons::Glyph::Transformer,
                format!(
                    "Trasformatore {} kVA · {} kV / 400 V",
                    num(c.sn(), 0),
                    num(c.mv_kv, 0)
                )
            ),
            chart_box(efficiency_chart(&c), "cabina-rendimento"),
            chart_box(inrush_chart(&c), "cabina-inserzione"),
        ]
        .into()
    }

    pub(super) fn cabin_results(&self) -> Column<'_, Message> {
        let c = self.cabin();
        let r = c.report();
        let mut col = Column::new();
        let mut k = column![title("Trasformatore".into())].spacing(5);
        k = k.push(kv("Potenza di progetto", power(r.p_design)));
        k = k.push(kv(
            "Scelto",
            format!(
                "{} kVA, carico {} %",
                num(r.sn_kva, 0),
                num(r.load_factor * 100.0, 0)
            ),
        ));
        k = k.push(kv(
            "Correnti MT / BT",
            format!("{} / {}", qty(r.i1n, "A"), qty(r.i2n, "A")),
        ));
        k = k.push(kv("Corto sulle sbarre BT", current(r.ik3)));
        k = k.push(kv("Picco del corto", current(r.ip)));
        k = k.push(kv(
            "Rendimento",
            format!("{} %", num(r.efficiency * 100.0, 2)),
        ));
        k = k.push(kv(
            "Perdite in un anno",
            format!("{} kWh", num(r.loss_kwh_year, 0)),
        ));
        k = k.push(kv(
            "Rifasamento",
            format!("{} + {} kvar", num(r.bank_kvar, 0), num(r.fixed_kvar, 1)),
        ));
        k = k.push(kv(
            "Tensione di terra",
            format!("{} (UTp {})", qty(r.ue, "V"), qty(r.utp, "V")),
        ));
        col = col.push(card(k));
        col = col.push(checks_card("Verifiche", &r.checks));
        let mut k = column![title("Protezione generale (PG)".into())].spacing(6);
        for g in &r.pg {
            k = k.push(
                column![
                    text(g.name).size(theme::TEXT_SM).font(theme::SANS_MEDIUM),
                    text(format!("{} · {}", g.current, g.time))
                        .size(theme::TEXT_XS)
                        .font(theme::MONO),
                    text(g.note).size(theme::TEXT_XS).style(theme::text_muted),
                ]
                .spacing(1),
            );
        }
        col = col.push(card(k));
        col = col.push(requirements_card(&r.requirements));
        col
    }
}
