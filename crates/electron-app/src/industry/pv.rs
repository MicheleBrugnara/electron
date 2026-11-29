//! La scheda dell'impianto fotovoltaico: campi, curve della stringa e verifiche.

use iced::widget::{checkbox, column, row, space, text, Column};
use iced::{Color, Element, Length};

use electron_industry::pv::{
    DcLaying, Orientation, PvDesign, DC_SECTIONS, INVERTERS, MODULES, SITES, SPI_SETTINGS,
};
use electron_industry::{power, qty};

use super::{
    chart_box, checks_card, kv, labeled, m, menu, requirements_card, toolbar, DcSecC, Field,
    IndustryState, InverterC, LayC, ModuleC, Msg, OrientC, SiteC,
};
use crate::dsp::chart::{Chart, Marker, Region, Series};
use crate::power::{card, num, title};
use crate::{icons, theme, widgets, Message};

const COLD: Color = theme::CHANNELS[1];
const STC: Color = theme::CHANNELS[0];
const HOT: Color = Color::from_rgb(0.984, 0.573, 0.235);
const LIMIT: Color = Color::from_rgb(0.97, 0.36, 0.36);

fn window(c: &mut Chart, p: &PvDesign) {
    c.regions.push(Region {
        x: (p.inverter.mppt_min, p.inverter.mppt_max),
        y: (f64::NEG_INFINITY, f64::INFINITY),
        color: Color::from_rgba(0.29, 0.87, 0.5, 0.10),
    });
    c.markers.push(Marker {
        x: p.inverter.v_dc_max.min(p.module.v_sys),
        label: format!("max {} V", num(p.inverter.v_dc_max.min(p.module.v_sys), 0)),
        color: LIMIT,
    });
}

fn curves(p: &PvDesign, power: bool) -> Vec<Series> {
    let v = p.values();
    [
        (v.t_cell_min, COLD, "inverno"),
        (25.0, STC, "STC"),
        (v.t_cell_max, HOT, "estate"),
    ]
    .into_iter()
    .map(|(t, color, name)| {
        let pts: Vec<(f64, f64)> = p
            .iv_mppt(t, 240)
            .into_iter()
            .map(|(vv, i)| (vv, if power { vv * i / 1000.0 } else { i }))
            .collect();
        Series::line(format!("{name}, cella {} °C", num(t, 0)), color, pts)
    })
    .collect()
}

fn x_max(p: &PvDesign) -> f64 {
    (p.values()
        .voc_max
        .max(p.inverter.v_dc_max.min(p.module.v_sys))
        * 1.08)
        .max(100.0)
}

/// Le curve potenza-tensione di un ingresso MPPT con la finestra dell'inverter.
pub(super) fn power_chart(p: &PvDesign) -> Chart {
    let mut c = Chart::new((0.0, x_max(p)), (0.0, 1.0));
    c.series = curves(p, true);
    window(&mut c, p);
    c.x_fmt = |v| format!("{} V", v.round());
    c.y_fmt = |v| format!("{} kW", num(v, if v.abs() < 10.0 { 1 } else { 0 }));
    c.header = format!(
        "Potenza di un MPPT ({} × {} moduli) · in verde la finestra MPPT {}–{} V · il \
         massimo deve starci dentro in ogni stagione",
        p.strings_per_mppt,
        p.series,
        num(p.inverter.mppt_min, 0),
        num(p.inverter.mppt_max, 0)
    );
    let mut c = c.fit_y();
    c.y_range.0 = 0.0;
    c
}

fn current_chart(p: &PvDesign) -> Chart {
    let mut c = Chart::new((0.0, x_max(p)), (0.0, 1.0));
    c.series = curves(p, false);
    window(&mut c, p);
    c.markers.push(Marker {
        x: p.values().voc_max,
        label: format!("Voc {} V", num(p.values().voc_max, 0)),
        color: COLD,
    });
    c.x_fmt = |v| format!("{} V", v.round());
    c.y_fmt = |v| format!("{} A", num(v, if v.abs() < 10.0 { 1 } else { 0 }));
    c.header = format!(
        "Corrente-tensione · a vuoto d'inverno {} V, sotto il limite di {} V",
        num(p.values().voc_max, 0),
        num(p.inverter.v_dc_max.min(p.module.v_sys), 0)
    );
    let mut c = c.fit_y();
    c.y_range.0 = 0.0;
    c
}

impl IndustryState {
    pub(super) fn pv_left(&self) -> Element<'_, Message> {
        let p = self.pv();
        let mut col = Column::new().spacing(theme::SPACE_SM);
        if self.project.pv.is_none() {
            col = col.push(
                checkbox(false)
                    .label("Aggiungi il fotovoltaico al progetto")
                    .on_toggle(|b| m(Msg::UsePv(b)))
                    .text_size(theme::TEXT_SM),
            );
        }
        col = col.push(widgets::section("Componenti"));
        let mi = MODULES.iter().position(|x| x.name == p.module.name);
        col = col.push(menu(
            (0..MODULES.len()).map(ModuleC).collect(),
            mi.map(ModuleC),
            |c| m(Msg::Module(c)),
        ));
        let ii = INVERTERS.iter().position(|x| x.name == p.inverter.name);
        col = col.push(menu(
            (0..INVERTERS.len()).map(InverterC).collect(),
            ii.map(InverterC),
            |c| m(Msg::Inverter(c)),
        ));
        col = col.push(
            text(format!(
                "Inverter: MPPT {}–{} V, massimo {} V, {} A per MPPT ({} di corto), {} MPPT × {} ingressi",
                num(p.inverter.mppt_min, 0),
                num(p.inverter.mppt_max, 0),
                num(p.inverter.v_dc_max, 0),
                num(p.inverter.i_max, 0),
                num(p.inverter.isc_max, 0),
                p.inverter.mppts,
                p.inverter.inputs_per_mppt
            ))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(self.field("Inverter", Field::PvInverters, ""));
        col = col.push(self.field("MPPT usati per inverter", Field::PvMppts, ""));
        col = col.push(self.field("Stringhe per MPPT", Field::PvStrings, ""));
        col = col.push(self.field("Moduli in serie", Field::PvSeries, ""));
        let (lo, hi) = p.series_range();
        col = col.push(
            text(if lo <= hi {
                format!("Con questo sito vanno bene da {lo} a {hi} moduli in serie.")
            } else {
                "Nessun numero di moduli in serie sta nella finestra: cambia inverter.".into()
            })
            .size(theme::TEXT_XS)
            .style(if lo <= hi {
                theme::text_accent
            } else {
                theme::text_danger
            }),
        );
        col = col.push(self.field("Potenza voluta", Field::PvTarget, "W"));
        col = col.push(
            widgets::labeled_button(
                icons::Glyph::Sparkle,
                "Dimensiona stringhe e inverter",
                icons::Tone::Normal,
                Some(m(Msg::AutoSize)),
                theme::secondary,
            )
            .width(Length::Fill),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Sito"));
        let si = SITES.iter().position(|x| x.name == p.site.name);
        col = col.push(labeled(
            "Località",
            menu((0..SITES.len()).map(SiteC).collect(), si.map(SiteC), |c| {
                m(Msg::Site(c))
            }),
        ));
        col = col.push(menu(
            Orientation::ALL.iter().map(|o| OrientC(*o)).collect(),
            Some(OrientC(p.orientation)),
            |c| m(Msg::Orient(c)),
        ));
        col = col.push(
            text(format!(
                "Aria da {} a {} °C, {} kWh/kWp all'anno con l'orientamento migliore (valori indicativi).",
                num(p.site.t_min, 0),
                num(p.site.t_max, 0),
                num(p.site.yield_kwh_kwp, 0)
            ))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Cavi"));
        col = col.push(self.field("Stringa fino all'inverter", Field::PvDcLength, "m"));
        col = col.push(labeled(
            "Cavo solare",
            menu(
                DC_SECTIONS.iter().map(|s| DcSecC(*s)).collect(),
                Some(DcSecC(p.dc_section)),
                |c| m(Msg::DcSection(c)),
            ),
        ));
        col = col.push(menu(
            DcLaying::ALL.iter().map(|l| LayC(*l)).collect(),
            Some(LayC(p.dc_laying)),
            |c| m(Msg::Laying(c)),
        ));
        col = col.push(self.field("Linea c.a. al quadro", Field::PvAcLength, "m"));
        col = col.push(
            checkbox(p.no_dc_leakage)
                .label("L'inverter esclude correnti di guasto continue")
                .on_toggle(|b| m(Msg::NoDc(b)))
                .text_size(theme::TEXT_SM),
        );
        col.into()
    }

    pub(super) fn pv_center(&self) -> Element<'_, Message> {
        let p = self.pv();
        column![
            toolbar(
                icons::Glyph::Solar,
                format!(
                    "Stringa da {} moduli · {} stringhe · {}",
                    p.series,
                    p.strings(),
                    power(p.p_dc())
                )
            ),
            chart_box(current_chart(&p), "fv-corrente-tensione"),
            chart_box(power_chart(&p), "fv-potenza-tensione"),
        ]
        .into()
    }

    pub(super) fn pv_results(&self) -> Column<'_, Message> {
        let p = self.pv();
        let r = p.report();
        let mut col = Column::new();
        let mut k = column![title("Generatore".into())].spacing(5);
        k = k.push(kv("Potenza di picco", power(r.p_dc)));
        k = k.push(kv("Potenza inverter", power(r.p_ac)));
        k = k.push(kv("Rapporto c.c./c.a.", num(r.dc_ac_ratio, 2)));
        k = k.push(kv(
            "Moduli",
            format!("{} ({})", r.modules, qty(r.area, "m²")),
        ));
        k = k.push(kv(
            "Produzione attesa",
            format!("{} kWh/anno", num(r.energy_kwh, 0)),
        ));
        k = k.push(kv("Voc d'inverno", qty(r.values.voc_max, "V")));
        k = k.push(kv(
            "Vmp estate … inverno",
            format!(
                "{} … {}",
                num(r.values.vmp_min, 0),
                qty(r.values.vmp_max, "V")
            ),
        ));
        k = k.push(kv("Isc per MPPT", qty(r.values.isc_mppt, "A")));
        col = col.push(card(k));
        col = col.push(checks_card("Verifiche", &r.checks));
        col = col.push(requirements_card(&r.requirements));
        if p.grid == electron_industry::pv::Grid::Lv {
            let mut k = column![title("Protezione di interfaccia (CEI 0-21)".into())].spacing(4);
            for (a, b, c) in SPI_SETTINGS {
                k = k.push(
                    row![
                        text(a)
                            .size(theme::TEXT_XS)
                            .style(theme::text_secondary)
                            .width(Length::Fill),
                        text(format!("{b} · {c}"))
                            .size(theme::TEXT_XS)
                            .font(theme::MONO),
                    ]
                    .spacing(6),
                );
            }
            k = k.push(
                text("Valori di riferimento: quelli definitivi sono nel regolamento di esercizio del distributore.")
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted),
            );
            col = col.push(card(k));
        }
        col
    }
}
