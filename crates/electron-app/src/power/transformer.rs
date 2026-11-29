//! Trasformatore: dati di targa e prove, circuito equivalente, diagramma di Kapp,
//! caduta di tensione e rendimento al variare del carico.

use iced::mouse::Cursor;
use iced::widget::canvas::{self as cv, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{checkbox, column, container, pick_list, row, space, text, Column};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Theme};

use electron_core::units::format_si;
use electron_power::transformer::{Equivalent, Operation, Rating};
use electron_power::Complex;

use super::phasor::{self, Arrow, PhasorDiagram, Quantity};
use super::{card, field_row, kv, num, plain, title, within};
use crate::export::Surface;
use crate::rf::{number, positive, thin};
use crate::{icons, plot, theme, widgets, Message};

const V_COLOR: Color = theme::CHANNELS[0];
const I_COLOR: Color = theme::CHANNELS[1];
const R_COLOR: Color = phasor::P_COLOR;
const X_COLOR: Color = phasor::Q_COLOR;
const V20_COLOR: Color = phasor::AFTER_COLOR;

/// Un trasformatore tipico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    pub label: &'static str,
    rating: Rating,
}

impl std::fmt::Display for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

/// Valori tipici: i piccoli monofase hanno vcc e perdite relative alte, quelli di
/// distribuzione perdite basse (regolamento europeo Ecodesign).
pub const PRESETS: [Preset; 4] = [
    Preset {
        label: "Da quadro 230/24 V, 100 VA",
        rating: Rating {
            sn: 100.0,
            v1: 230.0,
            v2: 24.0,
            f: 50.0,
            three_phase: false,
            p0: 6.0,
            i0_pct: 12.0,
            pcc: 8.0,
            vcc_pct: 10.0,
        },
    },
    Preset {
        label: "Toroidale 230/24 V, 300 VA",
        rating: Rating {
            sn: 300.0,
            v1: 230.0,
            v2: 24.0,
            f: 50.0,
            three_phase: false,
            p0: 3.0,
            i0_pct: 3.0,
            pcc: 12.0,
            vcc_pct: 5.0,
        },
    },
    Preset {
        label: "Cabina MT/BT in olio, 250 kVA 20 kV/400 V",
        rating: Rating {
            sn: 250e3,
            v1: 20e3,
            v2: 400.0,
            f: 50.0,
            three_phase: true,
            p0: 360.0,
            i0_pct: 0.9,
            pcc: 2750.0,
            vcc_pct: 4.0,
        },
    },
    Preset {
        label: "Cabina MT/BT in resina, 630 kVA 20 kV/400 V",
        rating: Rating {
            sn: 630e3,
            v1: 20e3,
            v2: 400.0,
            f: 50.0,
            three_phase: true,
            p0: 1100.0,
            i0_pct: 1.0,
            pcc: 7600.0,
            vcc_pct: 6.0,
        },
    },
];

#[derive(Debug, Clone)]
pub enum Msg {
    Preset(Preset),
    Sn(String),
    V1(String),
    V2(String),
    F(String),
    ThreePhase(bool),
    P0(String),
    I0(String),
    Pcc(String),
    Vcc(String),
    Load(String),
    Pf(String),
    Lagging(bool),
}

pub struct TransformerState {
    sn: String,
    v1: String,
    v2: String,
    f: String,
    three_phase: bool,
    p0: String,
    i0: String,
    pcc: String,
    vcc: String,
    load: String,
    pf: String,
    lagging: bool,
}

impl Default for TransformerState {
    fn default() -> Self {
        let mut s = TransformerState {
            sn: String::new(),
            v1: String::new(),
            v2: String::new(),
            f: String::new(),
            three_phase: false,
            p0: String::new(),
            i0: String::new(),
            pcc: String::new(),
            vcc: String::new(),
            load: "100".into(),
            pf: "0.8".into(),
            lagging: true,
        };
        s.apply(&PRESETS[2]);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Power(super::Msg::Transformer(msg))
}

impl TransformerState {
    fn apply(&mut self, p: &Preset) {
        let r = &p.rating;
        self.sn = plain(r.sn);
        self.v1 = plain(r.v1);
        self.v2 = plain(r.v2);
        self.f = plain(r.f);
        self.three_phase = r.three_phase;
        self.p0 = plain(r.p0);
        self.i0 = plain(r.i0_pct);
        self.pcc = plain(r.pcc);
        self.vcc = plain(r.vcc_pct);
    }

    fn rating(&self) -> Option<Rating> {
        let r = Rating {
            sn: positive(&self.sn)?,
            v1: positive(&self.v1)?,
            v2: positive(&self.v2)?,
            f: positive(&self.f)?,
            three_phase: self.three_phase,
            p0: number(&self.p0).filter(|v| *v >= 0.0)?,
            i0_pct: within(&self.i0, 0.01, 50.0)?,
            pcc: number(&self.pcc).filter(|v| *v >= 0.0)?,
            vcc_pct: within(&self.vcc, 0.5, 50.0)?,
        };
        // Le perdite non possono superare quello che dicono le correnti delle prove.
        (r.pcc <= r.sn * r.vcc_pct / 100.0 && r.p0 <= r.sn * r.i0_pct / 100.0).then_some(r)
    }

    fn load(&self) -> Option<(f64, f64)> {
        Some((
            within(&self.load, 0.0, 300.0)? / 100.0,
            within(&self.pf, 0.0, 1.0)?,
        ))
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Preset(p) => self.apply(&p),
            Msg::Sn(s) => self.sn = s,
            Msg::V1(s) => self.v1 = s,
            Msg::V2(s) => self.v2 = s,
            Msg::F(s) => self.f = s,
            Msg::ThreePhase(b) => self.three_phase = b,
            Msg::P0(s) => self.p0 = s,
            Msg::I0(s) => self.i0 = s,
            Msg::Pcc(s) => self.pcc = s,
            Msg::Vcc(s) => self.vcc = s,
            Msg::Load(s) => self.load = s,
            Msg::Pf(s) => self.pf = s,
            Msg::Lagging(b) => self.lagging = b,
        }
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Trasformatore"));
        col = col.push(
            pick_list(PRESETS, None::<Preset>, |p| m(Msg::Preset(p)))
                .placeholder("Esempi…")
                .width(Length::Fill)
                .padding([5, 8])
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.three_phase)
                .label("Trifase (tensioni concatenate)")
                .on_toggle(|b| m(Msg::ThreePhase(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(field_row(
            "Potenza nominale",
            &self.sn,
            positive(&self.sn).is_some(),
            "VA",
            |s| m(Msg::Sn(s)),
        ));
        col = col.push(field_row(
            "Tensione primaria",
            &self.v1,
            positive(&self.v1).is_some(),
            "V",
            |s| m(Msg::V1(s)),
        ));
        col = col.push(field_row(
            "Tensione secondaria a vuoto",
            &self.v2,
            positive(&self.v2).is_some(),
            "V",
            |s| m(Msg::V2(s)),
        ));
        col = col.push(field_row(
            "Frequenza",
            &self.f,
            positive(&self.f).is_some(),
            "Hz",
            |s| m(Msg::F(s)),
        ));

        let ok = self.rating().is_some();
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Prova a vuoto"));
        col = col.push(field_row("Perdite P0", &self.p0, ok, "W", |s| {
            m(Msg::P0(s))
        }));
        col = col.push(field_row("Corrente i0", &self.i0, ok, "%", |s| {
            m(Msg::I0(s))
        }));
        col = col.push(
            text("Secondario aperto, primario alla tensione nominale: si misurano le perdite nel ferro.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Prova in corto circuito"));
        col = col.push(field_row("Perdite Pcc", &self.pcc, ok, "W", |s| {
            m(Msg::Pcc(s))
        }));
        col = col.push(field_row("Tensione vcc", &self.vcc, ok, "%", |s| {
            m(Msg::Vcc(s))
        }));
        col = col.push(
            text("Secondario in corto, si alza la tensione primaria finché passa la corrente nominale: si misurano le perdite nel rame.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Carico sul secondario"));
        col = col.push(field_row(
            "Carico",
            &self.load,
            within(&self.load, 0.0, 300.0).is_some(),
            "%",
            |s| m(Msg::Load(s)),
        ));
        col = col.push(field_row(
            "cos φ",
            &self.pf,
            within(&self.pf, 0.0, 1.0).is_some(),
            "",
            |s| m(Msg::Pf(s)),
        ));
        col = col.push(
            checkbox(self.lagging)
                .label("induttivo (corrente in ritardo)")
                .on_toggle(|b| m(Msg::Lagging(b)))
                .text_size(theme::TEXT_SM),
        );
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let r = self.rating();
        let eq = r.map(|r| r.equivalent());
        let op = match (r, self.load()) {
            (Some(r), Some((x, pf))) => Some(r.operate(x, pf, self.lagging)),
            _ => None,
        };
        let circuit = Circuit {
            eq,
            three_phase: self.three_phase,
        };
        let mut d = PhasorDiagram {
            arrows: Vec::new(),
            dots: Vec::new(),
            arcs: Vec::new(),
            note: "Diagramma di Kapp, riportato al secondario (una fase).\nPassa sopra una \
                   punta per leggerla."
                .into(),
            hint: "Correggi i campi in rosso.".into(),
        };
        if let (Some(eq), Some(op)) = (eq, op) {
            let v2 = Complex::new(op.v2, 0.0);
            let ri = op.i2.scale(eq.rcc2);
            let xi = op.i2 * Complex::new(0.0, eq.xcc2);
            // Le cadute sono pochi percento di V2: si ingrandiscono per vederle, come sui
            // libri.
            let dz = (ri + xi).abs();
            let zoom = if dz > 0.0 {
                (0.3 * op.v2 / dz).clamp(1.0, 50.0).floor()
            } else {
                1.0
            };
            d.arrows
                .push(Arrow::new(v2, Quantity::Voltage, V_COLOR, "V2"));
            if op.i2.abs() > 0.0 {
                let (ri, xi) = (ri.scale(zoom), xi.scale(zoom));
                d.arrows.push(
                    Arrow::new(v2 + ri, Quantity::Voltage, R_COLOR, "Rcc·I2")
                        .from(v2)
                        .thin(),
                );
                d.arrows.push(
                    Arrow::new(v2 + ri + xi, Quantity::Voltage, X_COLOR, "jXcc·I2")
                        .from(v2 + ri)
                        .thin(),
                );
                d.arrows
                    .push(Arrow::new(v2 + ri + xi, Quantity::Voltage, V20_COLOR, "V20").dashed());
                d.arrows
                    .push(Arrow::new(op.i2, Quantity::Current, I_COLOR, "I2"));
            } else {
                d.arrows
                    .push(Arrow::new(op.v20, Quantity::Voltage, V20_COLOR, "V20").dashed());
            }
            if zoom > 1.0 {
                d.note = format!(
                    "Diagramma di Kapp riportato al secondario (una fase), con le cadute \
                     ingrandite {zoom:.0} volte.\nLa lettura sotto il mouse dà i valori veri \
                     solo per V2 e I2."
                );
            }
        }

        // Rendimento e caduta al variare del carico, da 0 a 150 %.
        let mut chart = plot::Chart {
            x: Vec::new(),
            x_log: false,
            x_unit: "%",
            y_unit: "%",
            y2_unit: "%",
            series: Vec::new(),
            header: String::new(),
            hint: "Correggi i campi in rosso.".into(),
        };
        if let (Some(r), Some((_, pf))) = (r, self.load()) {
            let xs: Vec<f64> = (2..=150).map(|i| i as f64).collect();
            let ops: Vec<Operation> = xs
                .iter()
                .map(|x| r.operate(x / 100.0, pf, self.lagging))
                .collect();
            chart.x = xs;
            chart.series.push(plot::Series {
                label: "rendimento".into(),
                values: ops.iter().map(|o| o.efficiency * 100.0).collect(),
                color: V20_COLOR,
                right_axis: false,
                dashed: false,
            });
            chart.series.push(plot::Series {
                label: "caduta ΔV".into(),
                values: ops.iter().map(|o| o.drop_pct).collect(),
                color: X_COLOR,
                right_axis: true,
                dashed: true,
            });
            chart.header = format!(
                "In funzione del carico: rendimento massimo al {} %",
                num(r.best_load() * 100.0, 0)
            );
        }

        let toolbar = row![
            icons::icon(icons::Glyph::Transformer, 16.0, icons::Tone::Accent),
            text("Circuito equivalente")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Il trasformatore",
                icons::Tone::Normal,
                Some(Message::ShowSheet("trasformatore")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        column![
            container(toolbar).padding([8, 12]),
            container(crate::export::chart(
                circuit,
                "trasformatore-circuito",
                Length::Fill,
                150
            ))
            .padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 12.0
            }),
            container(crate::export::chart(
                d,
                "trasformatore-fasori",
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
            widgets::hrule(),
            container(crate::export::chart(
                chart,
                "trasformatore-rendimento",
                Length::Fill,
                190
            ))
            .padding([8, 12])
            .style(theme::panel),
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
        let (Some(r), Some((x, pf))) = (self.rating(), self.load()) else {
            col = col.push(
                text(
                    "Alcuni campi non sono validi. Le perdite di una prova non possono \
                     superare la potenza che passa: Pcc ≤ vcc·Sn e P0 ≤ i0·Sn.",
                )
                .size(theme::TEXT_SM)
                .style(theme::text_danger),
            );
            return thin(iced::widget::scrollable(col)).into();
        };
        let eq = r.equivalent();
        let op = r.operate(x, pf, self.lagging);
        let line = |v: f64| if r.three_phase { v * 3f64.sqrt() } else { v };

        let c = column![
            title(format!("Con il carico al {} %", num(x * 100.0, 0))),
            kv("Tensione secondaria", format_si(line(op.v2), "V")),
            kv("Caduta di tensione", format!("{} %", num(op.drop_pct, 2))),
            kv(
                "Caduta con la formula di Kapp",
                format!("{} %", num(r.kapp_drop_pct(x, pf, self.lagging), 2))
            ),
            kv("Corrente secondaria", format_si(op.i2.abs(), "A")),
            kv("Corrente primaria", format_si(op.i1.abs(), "A")),
            kv("Potenza resa", format_si(op.p2, "W")),
            kv("Perdite nel ferro", format_si(op.p_fe, "W")),
            kv("Perdite nel rame", format_si(op.p_cu, "W")),
            kv("Rendimento", format!("{} %", num(op.efficiency * 100.0, 2))),
        ]
        .spacing(5);
        col = col.push(card(c));

        let best = r.best_load();
        let c = column![
            title("Dati caratteristici".into()),
            kv("Rapporto di trasformazione", num(r.v1 / r.v2, 2)),
            kv("Corrente nominale primaria", format_si(eq.i1n, "A")),
            kv("Corrente nominale secondaria", format_si(eq.i2n, "A")),
            kv(
                "Corto ai morsetti del secondario",
                format_si(r.short_circuit_current(), "A")
            ),
            kv(
                "Rendimento massimo al carico",
                format!("{} %", num(best * 100.0, 0))
            ),
            text(format!(
                "Il corto circuito vale In/vcc = {} volte la nominale: è il dato con cui si \
                 sceglie il potere di interruzione degli interruttori a valle.",
                num(100.0 / r.vcc_pct, 0)
            ))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        ]
        .spacing(5);
        col = col.push(card(c));

        let k2 = eq.k * eq.k;
        let c = column![
            title("Circuito equivalente (per fase)".into()),
            kv("Rcc al secondario", format_si(eq.rcc2, "Ω")),
            kv("Xcc al secondario", format_si(eq.xcc2, "Ω")),
            kv("Rcc al primario", format_si(eq.rcc2 * k2, "Ω")),
            kv("Xcc al primario", format_si(eq.xcc2 * k2, "Ω")),
            kv("R0 (ferro)", format_si(eq.r0, "Ω")),
            kv("X0 (magnetizzazione)", format_si(eq.x0, "Ω")),
            text("Per riportare un'impedenza dal secondario al primario si moltiplica per k².")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        ]
        .spacing(5);
        col = col.push(card(c));
        thin(iced::widget::scrollable(col)).into()
    }
}

/// Lo schema del circuito equivalente a L, con i valori.
struct Circuit {
    eq: Option<Equivalent>,
    three_phase: bool,
}

impl Circuit {
    /// Disegna il grafico su una superficie qualsiasi: lo schermo o un'esportazione.
    #[allow(clippy::too_many_lines)]
    pub fn paint<S: Surface>(
        &self,
        frame: &mut S,
        _state: &(),
        th: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) {
        let t = theme::tokens(th);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), t.canvas);
        let ink = t.ink;
        let stroke = Stroke::default()
            .with_color(ink)
            .with_width(1.6)
            .with_line_cap(cv::LineCap::Round)
            .with_line_join(cv::LineJoin::Round);
        let line = |f: &mut S, a: Point, b: Point| f.stroke(&Path::line(a, b), stroke);
        let lab = |f: &mut S, s: String, p: Point, c: Color| {
            f.fill_text(Text {
                content: s,
                position: p,
                color: c,
                size: 11.0.into(),
                font: theme::MONO,
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        };
        // Resistenza orizzontale o verticale (rettangolo IEC) centrata in c.
        let resistor = |f: &mut S, c: Point, vertical: bool| {
            let (w, h) = if vertical { (12.0, 30.0) } else { (30.0, 12.0) };
            f.stroke(
                &Path::rectangle(
                    Point::new(c.x - w / 2.0, c.y - h / 2.0),
                    iced::Size::new(w, h),
                ),
                stroke,
            );
        };
        // Induttanza: quattro semicerchi.
        let inductor = |f: &mut S, c: Point, vertical: bool| {
            let r = 4.0;
            let path = Path::new(|p| {
                for k in 0..4 {
                    let off = -12.0 + r + 2.0 * r * k as f32;
                    let center = if vertical {
                        Point::new(c.x, c.y + off)
                    } else {
                        Point::new(c.x + off, c.y)
                    };
                    let (a0, a1) = if vertical {
                        (-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2)
                    } else {
                        (std::f32::consts::PI, 2.0 * std::f32::consts::PI)
                    };
                    p.arc(cv::path::Arc {
                        center,
                        radius: r,
                        start_angle: iced::Radians(a0),
                        end_angle: iced::Radians(a1),
                    });
                }
            });
            f.stroke(&path, stroke);
        };

        let w = bounds.width;
        let (top, bot) = (34.0f32, bounds.height - 30.0);
        let mid = (top + bot) / 2.0;
        let x = |frac: f32| 30.0 + (w - 60.0) * frac;
        // Morsetti del primario.
        let (xa, xs1, xs2, xt, xr, xx, xb) =
            (x(0.0), x(0.14), x(0.26), x(0.42), x(0.62), x(0.78), x(1.0));
        for (xx_, label) in [(xa, "V1"), (xb, "V2")] {
            frame.stroke(&Path::circle(Point::new(xx_, top), 3.5), stroke);
            frame.stroke(&Path::circle(Point::new(xx_, bot), 3.5), stroke);
            lab(frame, label.into(), Point::new(xx_, mid), t.text_2);
        }
        // Fili in alto e in basso fino al trasformatore ideale.
        line(frame, Point::new(xa + 3.5, top), Point::new(xt - 14.0, top));
        line(frame, Point::new(xa + 3.5, bot), Point::new(xt - 14.0, bot));
        // Ramo trasversale: R0 e X0 in parallelo.
        for (xc, is_r) in [(xs1, true), (xs2, false)] {
            line(frame, Point::new(xc, top), Point::new(xc, mid - 15.0));
            line(frame, Point::new(xc, mid + 15.0), Point::new(xc, bot));
            if is_r {
                resistor(frame, Point::new(xc, mid), true);
            } else {
                line(
                    frame,
                    Point::new(xc, mid - 15.0),
                    Point::new(xc, mid - 12.0),
                );
                line(
                    frame,
                    Point::new(xc, mid + 12.0),
                    Point::new(xc, mid + 15.0),
                );
                inductor(frame, Point::new(xc, mid), true);
            }
        }
        // Trasformatore ideale: due avvolgimenti con il nucleo.
        line(
            frame,
            Point::new(xt - 14.0, top),
            Point::new(xt - 14.0, mid - 12.0),
        );
        line(
            frame,
            Point::new(xt - 14.0, mid + 12.0),
            Point::new(xt - 14.0, bot),
        );
        line(
            frame,
            Point::new(xt + 14.0, top),
            Point::new(xt + 14.0, mid - 12.0),
        );
        line(
            frame,
            Point::new(xt + 14.0, mid + 12.0),
            Point::new(xt + 14.0, bot),
        );
        inductor(frame, Point::new(xt - 14.0, mid), true);
        // L'avvolgimento secondario guarda a sinistra: semicerchi verso il nucleo.
        let r = 4.0;
        let sec = Path::new(|p| {
            for k in 0..4 {
                p.arc(cv::path::Arc {
                    center: Point::new(xt + 14.0, mid - 12.0 + r + 2.0 * r * k as f32),
                    radius: r,
                    start_angle: iced::Radians(std::f32::consts::FRAC_PI_2),
                    end_angle: iced::Radians(3.0 * std::f32::consts::FRAC_PI_2),
                });
            }
        });
        frame.stroke(&sec, stroke);
        for dx in [-3.0, 3.0] {
            line(
                frame,
                Point::new(xt + dx, mid - 16.0),
                Point::new(xt + dx, mid + 16.0),
            );
        }
        // Serie Rcc e Xcc sul secondario.
        line(
            frame,
            Point::new(xt + 14.0, top),
            Point::new(xr - 15.0, top),
        );
        resistor(frame, Point::new(xr, top), false);
        line(
            frame,
            Point::new(xr + 15.0, top),
            Point::new(xx - 12.0, top),
        );
        inductor(frame, Point::new(xx, top), false);
        line(frame, Point::new(xx + 12.0, top), Point::new(xb - 3.5, top));
        line(frame, Point::new(xt + 14.0, bot), Point::new(xb - 3.5, bot));

        let accent = t.accent;
        match &self.eq {
            Some(eq) => {
                lab(
                    frame,
                    format!("R0 {}", format_si(eq.r0, "Ω")),
                    Point::new(xs1, bot + 14.0),
                    accent,
                );
                lab(
                    frame,
                    format!("X0 {}", format_si(eq.x0, "Ω")),
                    Point::new(xs2 + 30.0, bot + 14.0),
                    accent,
                );
                lab(
                    frame,
                    format!("k = {}", num(eq.k, 2)),
                    Point::new(xt, bot + 14.0),
                    accent,
                );
                lab(
                    frame,
                    format!("Rcc {}", format_si(eq.rcc2, "Ω")),
                    Point::new(xr, top - 18.0),
                    accent,
                );
                lab(
                    frame,
                    format!("Xcc {}", format_si(eq.xcc2, "Ω")),
                    Point::new(xx, top - 18.0),
                    accent,
                );
            }
            None => lab(
                frame,
                "Correggi i campi in rosso".into(),
                Point::new(w / 2.0, bot + 14.0),
                t.danger,
            ),
        }
        if self.three_phase {
            frame.fill_text(Text {
                content: "una fase della stella equivalente".into(),
                position: Point::new(8.0, 6.0),
                color: t.text_3,
                size: 10.5.into(),
                font: theme::MONO,
                ..Text::default()
            });
        }
    }
}

impl cv::Program<Message> for Circuit {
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

crate::paintable!(Circuit, ());
