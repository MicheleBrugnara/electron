//! La scheda delle partenze motore: l'elenco, i dati della partenza scelta, la corrente
//! di spunto dei quattro avviamenti e le verifiche.

use iced::widget::{button, checkbox, column, row, space, text, text_input, Column};
use iced::{Alignment, Color, Element, Length};

use electron_industry::drive::{Load, MotorFeeder, Start, MOTORS};
use electron_industry::{current, power, qty};
use electron_power::cable::Method;

use super::{
    chart_box, checks_card, kv, labeled, m, menu, requirements_card, toolbar, Field, IndustryState,
    KwC, LoadC, Msg, PosaC, StartC,
};
use crate::dsp::chart::{Chart, Series};
use crate::power::{card, num, title};
use crate::{icons, theme, widgets, Message};

const COLORS: [Color; 4] = [
    Color::from_rgb(0.97, 0.36, 0.36),
    theme::CHANNELS[0],
    theme::CHANNELS[1],
    Color::from_rgb(0.29, 0.87, 0.5),
];

/// La corrente durante l'avviamento con i quattro metodi; quello scelto in evidenza.
pub(super) fn start_chart(f: &MotorFeeder) -> Chart {
    let mut c = Chart::new((0.0, 100.0), (0.0, 9.0));
    for (k, s) in Start::ALL.iter().enumerate() {
        let g = MotorFeeder {
            start: *s,
            ..f.clone()
        };
        let series = Series::line(s.label(), COLORS[k], g.start_curve(200));
        c.series.push(if *s == f.start {
            series
        } else {
            series.dashed()
        });
    }
    c.x_fmt = |v| format!("{} %", v.round());
    c.y_fmt = |v| format!("{} In", num(v, if v < 10.0 { 1 } else { 0 }));
    c.header = format!(
        "{} · corrente in multipli di In in funzione della velocità · tratto pieno: {}",
        f.name,
        f.start.label().to_lowercase()
    );
    c.y_range = (0.0, f.data().ia_in * 1.15);
    c
}

impl IndustryState {
    pub(super) fn motors_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Partenze"));
        for (i, f) in self.project.motors.iter().enumerate() {
            let active = i == self.motor;
            col = col.push(
                button(
                    row![
                        text(f.name.clone())
                            .size(theme::TEXT_SM)
                            .width(Length::Fill),
                        text(format!(
                            "{} kW",
                            num(f.kw, if f.kw.fract() == 0.0 { 0 } else { 1 })
                        ))
                        .size(theme::TEXT_XS)
                        .font(theme::MONO),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .padding([5, 8])
                .style(theme::list_item(active))
                .on_press(m(Msg::Select(i))),
            );
        }
        col = col.push(
            row![
                widgets::labeled_button(
                    icons::Glyph::Motor,
                    "Aggiungi",
                    icons::Tone::Normal,
                    Some(m(Msg::Add)),
                    theme::secondary,
                ),
                widgets::labeled_button(
                    icons::Glyph::Delete,
                    "Togli",
                    icons::Tone::Normal,
                    (!self.project.motors.is_empty()).then(|| m(Msg::Remove)),
                    theme::ghost,
                ),
            ]
            .spacing(6),
        );
        let Some(f) = self.feeder() else {
            return col
                .push(
                    text("Nessuna partenza motore: aggiungine una.")
                        .size(theme::TEXT_SM)
                        .style(theme::text_muted),
                )
                .into();
        };
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Motore"));
        col = col.push(
            text_input("Nome", &f.name)
                .on_input(|s| m(Msg::MName(s)))
                .padding([4, 8])
                .size(theme::TEXT_SM),
        );
        col = col.push(labeled(
            "Potenza",
            menu(
                MOTORS.iter().map(|x| KwC(x.0)).collect(),
                Some(KwC(f.data().kw)),
                |k| m(Msg::Kw(k)),
            ),
        ));
        col = col.push(menu(
            Load::ALL.iter().map(|l| LoadC(*l)).collect(),
            Some(LoadC(f.load)),
            |l| m(Msg::Load(l)),
        ));
        col = col.push(widgets::section("Avviamento"));
        col = col.push(menu(
            Start::ALL.iter().map(|s| StartC(*s)).collect(),
            Some(StartC(f.start)),
            |s| m(Msg::Start(s)),
        ));
        if f.start == Start::SoftStarter {
            col = col.push(self.field("Limite di corrente", Field::MSoft, "In"));
        }
        col = col.push(
            checkbox(f.correct)
                .label("Condensatori di rifasamento a bordo")
                .on_toggle(|b| m(Msg::Correct(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(widgets::section("Linea"));
        col = col.push(self.field("Lunghezza", Field::MLength, "m"));
        col = col.push(labeled(
            "Posa",
            menu(
                Method::ALL.iter().map(|x| PosaC(*x)).collect(),
                Some(PosaC(f.method)),
                |p| m(Msg::Posa(p)),
            ),
        ));
        col = col.push(self.field("Corto sul quadro", Field::BoardIcc, "kA"));
        col = col.push(
            text("Il corto sul quadro vale per tutte le partenze del progetto.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col.align_x(Alignment::Start).into()
    }

    pub(super) fn motors_center(&self) -> Element<'_, Message> {
        match self.feeder() {
            Some(f) => column![
                toolbar(
                    icons::Glyph::Motor,
                    format!(
                        "{} · {} kW · {}",
                        f.name,
                        num(f.kw, if f.kw.fract() == 0.0 { 0 } else { 1 }),
                        f.start.label().to_lowercase()
                    )
                ),
                chart_box(start_chart(f), "motore-spunto"),
            ]
            .into(),
            None => column![toolbar(icons::Glyph::Motor, "Partenze motore".into())].into(),
        }
    }

    pub(super) fn motors_results(&self) -> Column<'_, Message> {
        let mut col = Column::new();
        let Some(f) = self.feeder() else {
            return col;
        };
        let r = f.report();
        let mut k = column![title(f.name.clone())].spacing(5);
        k = k.push(kv("Corrente nominale", qty(r.i_n, "A")));
        k = k.push(kv(
            "Potenza assorbita",
            power(f.kw * 1e3 / r.data.efficiency),
        ));
        k = k.push(kv(
            "Spunto",
            format!("{} ({} In)", current(r.i_start), num(r.i_start / r.i_n, 1)),
        ));
        k = k.push(kv(
            "Coppia di spunto",
            format!("{} Cn", num(r.torque_start, 2)),
        ));
        k = k.push(kv("Regolazione del termico", qty(r.ir, "A")));
        k = k.push(kv(
            "Linea",
            match r.section {
                Some(s) => format!("{} mm²", num(s, if s.fract() == 0.0 { 0 } else { 1 })),
                None => "nessuna adatta".into(),
            },
        ));
        k = k.push(kv(
            "Caduta marcia / spunto",
            format!("{} / {} %", num(r.drop_run, 1), num(r.drop_start, 1)),
        ));
        k = k.push(kv(
            "cos φ",
            format!("{} → {}", num(r.data.pf, 2), num(r.pf_after, 2)),
        ));
        col = col.push(card(k));
        col = col.push(checks_card("Verifiche", &r.checks));
        col = col.push(requirements_card(&r.requirements));
        col
    }
}
