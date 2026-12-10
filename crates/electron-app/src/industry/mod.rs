//! L'area degli impianti industriali e fotovoltaici: progetti tipo a norma, impianto
//! fotovoltaico, cabina MT/BT e partenze motore, con la relazione tecnica in PDF e il
//! quadro da aprire nell'area degli schemi.
//!
//! I calcoli sono nel crate `electron-industry`; qui ci sono i campi, i grafici e le
//! verifiche.

mod cabin;
mod motors;
mod pv;

use std::collections::HashMap;

use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, space, text, text_input,
    Column,
};
use iced::{Alignment, Element, Length, Task};

use electron_core::titleblock::TitleBlock;
use electron_industry::drive::{Load, MotorFeeder, Start};
use electron_industry::project::{templates, Project, Section};
use electron_industry::pv::{DcLaying, Grid, Orientation, PvDesign, INVERTERS, MODULES, SITES};
use electron_industry::substation::{Kind, Substation};
use electron_industry::{Check, Requirement, Status};
use electron_power::cable::Method;

use crate::dsp::chart::Chart;
use crate::power::{card, num, plain, title};
use crate::rf::{number, segmented, thin};
use crate::{icons, theme, widgets, Message};

/// Lo strumento dell'area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Project,
    Pv,
    Cabin,
    Motors,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Project, Tool::Pv, Tool::Cabin, Tool::Motors];

    pub fn title(&self) -> &'static str {
        match self {
            Tool::Project => "Industria e FV · progetti tipo a norma",
            Tool::Pv => "Industria e FV · impianto fotovoltaico",
            Tool::Cabin => "Industria e FV · cabina MT/BT",
            Tool::Motors => "Industria e FV · partenze motore",
        }
    }

    pub fn hint(&self) -> &'static str {
        match self {
            Tool::Project => {
                "Scegli un progetto tipo e cambialo nelle altre schede · \"Relazione PDF\" \
                 raccoglie tutte le verifiche · \"Apri negli schemi\" disegna il quadro"
            }
            Tool::Pv => {
                "Cambia moduli in serie e stringhe: la stringa deve restare nella finestra MPPT \
                 dal gelo d'inverno al sole d'agosto"
            }
            Tool::Cabin => {
                "Il trasformatore si sceglie da solo dal carico · prova un 2000 kVA per \
                 vedere la selettività con la protezione generale"
            }
            Tool::Motors => {
                "Scegli una partenza dall'elenco · confronta gli avviamenti sul grafico della \
                 corrente di spunto"
            }
        }
    }
}

/// I campi numerici dell'area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    PvInverters,
    PvSeries,
    PvStrings,
    PvMppts,
    PvDcLength,
    PvAcLength,
    PvTarget,
    MvIcc,
    LoadKw,
    Demand,
    Pf,
    PfTarget,
    Margin,
    Ie,
    Tf,
    Re,
    Hours,
    MLength,
    MSoft,
    BoardIcc,
}

impl Field {
    /// Il campo ammesso e se il valore è intero.
    fn range(&self) -> (f64, f64, bool) {
        match self {
            Field::PvInverters => (1.0, 50.0, true),
            Field::PvSeries => (1.0, 40.0, true),
            Field::PvStrings => (1.0, 8.0, true),
            Field::PvMppts => (1.0, 12.0, true),
            Field::PvDcLength | Field::PvAcLength => (1.0, 500.0, false),
            Field::PvTarget => (1000.0, 2.0e6, false),
            Field::MvIcc => (2.0, 31.5, false),
            Field::LoadKw => (20.0, 5000.0, false),
            Field::Demand => (0.2, 1.0, false),
            Field::Pf => (0.5, 1.0, false),
            Field::PfTarget => (0.8, 1.0, false),
            Field::Margin => (0.0, 1.0, false),
            Field::Ie => (5.0, 1000.0, false),
            Field::Tf => (0.05, 60.0, false),
            Field::Re => (0.05, 50.0, false),
            Field::Hours => (100.0, 8760.0, false),
            Field::MLength => (1.0, 500.0, false),
            Field::MSoft => (2.0, 6.0, false),
            Field::BoardIcc => (1.0, 50.0, false),
        }
    }
}

// ---- Voci dei menu ----

macro_rules! choice {
    ($name:ident, $inner:ty, $fmt:expr) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct $name(pub $inner);
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                #[allow(clippy::redundant_closure_call)]
                f.write_str(&($fmt)(self.0))
            }
        }
    };
}

choice!(TemplateC, usize, |i: usize| templates()[i].name.clone());
choice!(ModuleC, usize, |i: usize| MODULES[i].name.to_string());
choice!(InverterC, usize, |i: usize| INVERTERS[i].name.to_string());
choice!(SiteC, usize, |i: usize| SITES[i].name.to_string());
choice!(OrientC, Orientation, |o: Orientation| o.label().to_string());
choice!(LayC, DcLaying, |l: DcLaying| l.label().to_string());
choice!(DcSecC, f64, |s: f64| format!(
    "{} mm²",
    num(s, if s.fract() == 0.0 { 0 } else { 1 })
));
choice!(KvC, f64, |v: f64| format!("{} kV", num(v, 0)));
choice!(KindC, Kind, |k: Kind| k.label().to_string());
choice!(SnC, Option<f64>, |s: Option<f64>| match s {
    None => "Automatico".to_string(),
    Some(v) => format!("{} kVA", num(v, 0)),
});
choice!(KwC, f64, |v: f64| format!(
    "{} kW",
    format!("{v}").replace('.', ",")
));
choice!(StartC, Start, |s: Start| s.label().to_string());
choice!(LoadC, Load, |l: Load| l.label().to_string());
choice!(PosaC, Method, |m: Method| match m {
    Method::Conduit => "In tubo".to_string(),
    Method::Wall => "A parete".to_string(),
    Method::Tray => "Su passerella".to_string(),
    Method::Buried => "Interrato".to_string(),
});

#[derive(Debug, Clone)]
pub enum Msg {
    Tool(Tool),
    Template(TemplateC),
    Num(Field, String),
    // Progetto
    UsePv(bool),
    UseCabin(bool),
    Name(String),
    Place(String),
    TbAuthor(String),
    TbCompany(String),
    TbNumber(String),
    TbRevision(String),
    TbDate(String),
    ExportPdf,
    PdfTo(Option<std::path::PathBuf>),
    OpenBoard,
    // Fotovoltaico
    Module(ModuleC),
    Inverter(InverterC),
    Site(SiteC),
    Orient(OrientC),
    Laying(LayC),
    DcSection(DcSecC),
    NoDc(bool),
    AutoSize,
    // Cabina
    Kv(KvC),
    Kind(KindC),
    Sn(SnC),
    // Motori
    Select(usize),
    Add,
    Remove,
    MName(String),
    Kw(KwC),
    Start(StartC),
    Load(LoadC),
    Posa(PosaC),
    Correct(bool),
}

pub struct IndustryState {
    tool: Tool,
    template: usize,
    project: Project,
    motor: usize,
    buf: HashMap<Field, String>,
    tb: TitleBlock,
    /// L'esito dell'ultima esportazione.
    saved: Option<Result<String, String>>,
    /// Il progetto FV e la cabina da rimettere quando si riaccendono.
    last_pv: PvDesign,
    last_cabin: Substation,
}

impl Default for IndustryState {
    fn default() -> Self {
        let mut s = IndustryState {
            tool: Tool::Project,
            template: 0,
            project: templates()[0].clone(),
            motor: 0,
            buf: HashMap::new(),
            tb: TitleBlock {
                date: crate::export::dialog::today(),
                ..TitleBlock::default()
            },
            saved: None,
            last_pv: electron_industry::pv::examples()[0].1,
            last_cabin: Substation::default(),
        };
        s.load(0);
        s
    }
}

pub(crate) fn m(msg: Msg) -> Message {
    Message::Industry(msg)
}

/// Per le schermate: lo strumento `n` (0 progetto, 1 FV, 2 cabina, 3 motori).
pub fn tool(n: usize) -> Msg {
    Msg::Tool(Tool::ALL[n % 4])
}

/// Il progetto tipo `n`.
pub fn template(n: usize) -> Msg {
    Msg::Template(TemplateC(n % templates().len()))
}

impl IndustryState {
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Il quadro del progetto, come lo apre "Apri il quadro negli schemi".
    pub fn board(&self) -> electron_install::board::Board {
        self.project.board()
    }

    fn load(&mut self, n: usize) {
        self.template = n;
        self.project = templates()[n].clone();
        self.motor = 0;
        self.tb.title = self.project.name.clone();
        if let Some(p) = self.project.pv {
            self.last_pv = p;
        }
        if let Some(c) = self.project.substation {
            self.last_cabin = c;
        }
        self.fill();
    }

    /// Riscrive i campi dai valori del progetto.
    fn fill(&mut self) {
        let fields = [
            Field::PvInverters,
            Field::PvSeries,
            Field::PvStrings,
            Field::PvMppts,
            Field::PvDcLength,
            Field::PvAcLength,
            Field::PvTarget,
            Field::MvIcc,
            Field::LoadKw,
            Field::Demand,
            Field::Pf,
            Field::PfTarget,
            Field::Margin,
            Field::Ie,
            Field::Tf,
            Field::Re,
            Field::Hours,
            Field::MLength,
            Field::MSoft,
            Field::BoardIcc,
        ];
        for f in fields {
            if let Some(v) = self.get(f) {
                self.buf.insert(f, plain(v));
            }
        }
    }

    fn pv(&self) -> PvDesign {
        self.project.pv.unwrap_or(self.last_pv)
    }

    fn cabin(&self) -> Substation {
        self.project.substation.unwrap_or(self.last_cabin)
    }

    fn feeder(&self) -> Option<&MotorFeeder> {
        self.project.motors.get(self.motor)
    }

    fn get(&self, f: Field) -> Option<f64> {
        let p = self.pv();
        let c = self.cabin();
        let mot = self.feeder();
        Some(match f {
            Field::PvInverters => p.inverters as f64,
            Field::PvSeries => p.series as f64,
            Field::PvStrings => p.strings_per_mppt as f64,
            Field::PvMppts => p.mppts_used as f64,
            Field::PvDcLength => p.dc_length,
            Field::PvAcLength => p.ac_length,
            Field::PvTarget => (p.p_dc() / 1000.0).round() * 1000.0,
            Field::MvIcc => c.icc_mv_ka,
            Field::LoadKw => c.load_kw,
            Field::Demand => c.demand,
            Field::Pf => c.pf,
            Field::PfTarget => c.pf_target,
            Field::Margin => c.margin,
            Field::Ie => c.ie,
            Field::Tf => c.tf,
            Field::Re => c.re,
            Field::Hours => c.hours,
            Field::MLength => mot?.length,
            Field::MSoft => mot?.soft_limit,
            Field::BoardIcc => self.project.board_icc_ka,
        })
    }

    fn set(&mut self, f: Field, v: f64) {
        let n = v.round() as u32;
        let mut p = self.pv();
        let mut c = self.cabin();
        match f {
            Field::PvInverters => p.inverters = n,
            Field::PvSeries => p.series = n,
            Field::PvStrings => p.strings_per_mppt = n,
            Field::PvMppts => p.mppts_used = n,
            Field::PvDcLength => p.dc_length = v,
            Field::PvAcLength => p.ac_length = v,
            Field::PvTarget => {}
            Field::MvIcc => c.icc_mv_ka = v,
            Field::LoadKw => c.load_kw = v,
            Field::Demand => c.demand = v,
            Field::Pf => c.pf = v,
            Field::PfTarget => c.pf_target = v,
            Field::Margin => c.margin = v,
            Field::Ie => c.ie = v,
            Field::Tf => c.tf = v,
            Field::Re => c.re = v,
            Field::Hours => c.hours = v,
            Field::MLength => {
                if let Some(mf) = self.project.motors.get_mut(self.motor) {
                    mf.length = v;
                }
            }
            Field::MSoft => {
                if let Some(mf) = self.project.motors.get_mut(self.motor) {
                    mf.soft_limit = v;
                }
            }
            Field::BoardIcc => {
                self.project.board_icc_ka = v;
                self.project.sync_icc();
            }
        }
        self.put_pv(p);
        self.put_cabin(c);
    }

    fn put_pv(&mut self, p: PvDesign) {
        self.last_pv = p;
        if self.project.pv.is_some() {
            self.project.pv = Some(p);
        }
    }

    fn put_cabin(&mut self, c: Substation) {
        self.last_cabin = c;
        if self.project.substation.is_some() {
            self.project.substation = Some(c);
        }
    }

    fn motor_mut(&mut self) -> Option<&mut MotorFeeder> {
        self.project.motors.get_mut(self.motor)
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Tool(t) => self.tool = t,
            Msg::Template(t) => self.load(t.0),
            Msg::Num(f, s) => {
                let (lo, hi, int) = f.range();
                if let Some(v) = number(&s).filter(|v| *v >= lo && *v <= hi) {
                    if !int || v.fract() == 0.0 {
                        self.set(f, v);
                    }
                }
                self.buf.insert(f, s);
            }
            Msg::UsePv(on) => {
                self.project.pv = on.then_some(self.last_pv);
            }
            Msg::UseCabin(on) => {
                self.project.substation = on.then_some(self.last_cabin);
                if let Some(p) = &mut self.project.pv {
                    p.grid = if on { Grid::Mv } else { Grid::Lv };
                    self.last_pv = *p;
                }
            }
            Msg::Name(s) => {
                self.project.name = s.clone();
                self.tb.title = s;
            }
            Msg::Place(s) => self.project.place = s,
            Msg::TbAuthor(v) => self.tb.author = v,
            Msg::TbCompany(v) => self.tb.company = v,
            Msg::TbNumber(v) => self.tb.drawing_number = v,
            Msg::TbRevision(v) => self.tb.revision = v,
            Msg::TbDate(v) => self.tb.date = v,
            Msg::ExportPdf => {
                let name = if self.project.name.trim().is_empty() {
                    "relazione-tecnica".to_string()
                } else {
                    format!("Relazione - {}", self.project.name.trim())
                };
                return Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter("Documento PDF", &["pdf"])
                            .set_file_name(format!("{name}.pdf"))
                            .save_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    |p| m(Msg::PdfTo(p)),
                );
            }
            Msg::PdfTo(None) => {}
            Msg::PdfTo(Some(mut path)) => {
                if path.extension().is_none() {
                    path.set_extension("pdf");
                }
                let bytes = self.pdf();
                self.saved = Some(match std::fs::write(&path, bytes) {
                    Ok(()) => Ok(format!("Relazione salvata in {}", path.display())),
                    Err(e) => Err(format!("Impossibile scrivere {}: {e}", path.display())),
                });
            }
            Msg::OpenBoard => {
                let board = self.project.board();
                return Task::batch([
                    Task::done(Message::Install(crate::install::Msg::Load(Box::new(board)))),
                    Task::done(Message::ShowWorkspace(crate::Workspace::Install)),
                ]);
            }
            Msg::Module(c) => {
                let mut p = self.pv();
                p.module = MODULES[c.0];
                self.put_pv(p);
            }
            Msg::Inverter(c) => {
                let mut p = self.pv();
                p.inverter = INVERTERS[c.0];
                p.mppts_used = p.mppts_used.min(p.inverter.mppts);
                p.strings_per_mppt = p.strings_per_mppt.min(p.inverter.inputs_per_mppt);
                self.put_pv(p);
                self.fill();
            }
            Msg::Site(c) => {
                let mut p = self.pv();
                p.site = SITES[c.0];
                self.put_pv(p);
            }
            Msg::Orient(c) => {
                let mut p = self.pv();
                p.orientation = c.0;
                self.put_pv(p);
            }
            Msg::Laying(c) => {
                let mut p = self.pv();
                p.dc_laying = c.0;
                self.put_pv(p);
            }
            Msg::DcSection(c) => {
                let mut p = self.pv();
                p.dc_section = c.0;
                self.put_pv(p);
            }
            Msg::NoDc(b) => {
                let mut p = self.pv();
                p.no_dc_leakage = b;
                self.put_pv(p);
            }
            Msg::AutoSize => {
                let target = self
                    .buf
                    .get(&Field::PvTarget)
                    .and_then(|s| number(s))
                    .filter(|v| *v >= 1000.0)
                    .unwrap_or(self.pv().p_dc());
                let p = self.pv().sized_for(target);
                self.put_pv(p);
                self.fill();
                self.buf.insert(Field::PvTarget, plain(target));
            }
            Msg::Kv(c) => {
                let mut x = self.cabin();
                x.mv_kv = c.0;
                self.put_cabin(x);
            }
            Msg::Kind(c) => {
                let mut x = self.cabin();
                x.kind = c.0;
                self.put_cabin(x);
            }
            Msg::Sn(c) => {
                let mut x = self.cabin();
                x.sn_kva = c.0;
                self.put_cabin(x);
            }
            Msg::Select(i) => {
                if i < self.project.motors.len() {
                    self.motor = i;
                    self.tool = Tool::Motors;
                    self.fill();
                }
            }
            Msg::Add => {
                let n = self.project.motors.len() + 1;
                let mut f = electron_industry::drive::examples()[3].clone();
                f.name = format!("Motore {n}");
                f.icc_ka = self.project.board_icc_ka;
                self.project.motors.push(f);
                self.motor = n - 1;
                self.fill();
            }
            Msg::Remove => {
                if !self.project.motors.is_empty() {
                    self.project.motors.remove(self.motor);
                    self.motor = self.motor.min(self.project.motors.len().saturating_sub(1));
                    self.fill();
                }
            }
            Msg::MName(s) => {
                if let Some(f) = self.motor_mut() {
                    f.name = s;
                }
            }
            Msg::Kw(c) => {
                if let Some(f) = self.motor_mut() {
                    f.kw = c.0;
                }
            }
            Msg::Start(c) => {
                if let Some(f) = self.motor_mut() {
                    f.start = c.0;
                    if matches!(c.0, Start::SoftStarter | Start::Inverter) {
                        f.correct = false;
                    }
                }
            }
            Msg::Load(c) => {
                if let Some(f) = self.motor_mut() {
                    f.load = c.0;
                }
            }
            Msg::Posa(c) => {
                if let Some(f) = self.motor_mut() {
                    f.method = c.0;
                }
            }
            Msg::Correct(b) => {
                if let Some(f) = self.motor_mut() {
                    f.correct = b;
                }
            }
        }
        Task::none()
    }

    /// La relazione, con i grafici delle parti.
    fn pdf(&self) -> Vec<u8> {
        use electron_industry::report::Figure;
        let theme = theme::theme(true);
        let size = crate::export::report::FIGURE_SIZE;
        let rec = |c: &Chart| {
            crate::export::record(size, |r, b| {
                crate::export::Paint::paint_to(c, r, b, &theme);
            })
        };
        let mut figures = Vec::new();
        if let Some(p) = &self.project.pv {
            let c = pv::power_chart(p);
            figures.push(Figure {
                section: "Impianto fotovoltaico".into(),
                title: "Curve potenza-tensione di un ingresso MPPT".into(),
                caption: c.header.clone(),
                drawing: rec(&c),
            });
        }
        if let Some(s) = &self.project.substation {
            let c = cabin::efficiency_chart(s);
            figures.push(Figure {
                section: "Cabina di trasformazione MT/BT".into(),
                title: "Rendimento del trasformatore".into(),
                caption: c.header.clone(),
                drawing: rec(&c),
            });
            let c = cabin::inrush_chart(s);
            figures.push(Figure {
                section: "Cabina di trasformazione MT/BT".into(),
                title: "Inserzione del trasformatore e soglie della PG".into(),
                caption: c.header.clone(),
                drawing: rec(&c),
            });
        }
        for f in &self.project.motors {
            let c = motors::start_chart(f);
            figures.push(Figure {
                section: format!("Partenza motore: {}", f.name),
                title: "Corrente durante l'avviamento".into(),
                caption: c.header.clone(),
                drawing: rec(&c),
            });
        }
        electron_industry::report::pdf(&self.project, &self.tb, &figures)
    }

    // ---- Viste ----

    fn field(&self, label: &'static str, f: Field, unit: &'static str) -> Element<'_, Message> {
        let v = self.buf.get(&f).cloned().unwrap_or_default();
        let (lo, hi, int) = f.range();
        let ok = number(&v).is_some_and(|x| x >= lo && x <= hi && (!int || x.fract() == 0.0));
        row![
            text(label)
                .size(theme::TEXT_SM)
                .style(theme::text_secondary)
                .width(Length::Fill),
            text_input("", &v)
                .on_input(move |s| m(Msg::Num(f, s)))
                .style(theme::input(ok))
                .padding([4, 8])
                .size(theme::TEXT_SM)
                .font(theme::MONO)
                .width(90),
            text(unit)
                .size(theme::TEXT_SM)
                .style(theme::text_muted)
                .width(28),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    pub fn view_left(&self) -> Element<'_, Message> {
        let tab = |label: &'static str, t: Tool| -> Element<'static, Message> {
            let active = self.tool == t;
            button(text(label).size(theme::TEXT_SM).font(theme::SANS_MEDIUM))
                .width(Length::Shrink)
                .padding([5, 8])
                .style(theme::tab(active))
                .on_press(m(Msg::Tool(t)))
                .into()
        };
        let tabs = segmented(vec![
            tab("Progetto", Tool::Project),
            tab("FV", Tool::Pv),
            tab("Cabina", Tool::Cabin),
            tab("Motori", Tool::Motors),
        ]);
        let body = match self.tool {
            Tool::Project => self.project_left(),
            Tool::Pv => self.pv_left(),
            Tool::Cabin => self.cabin_left(),
            Tool::Motors => self.motors_left(),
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
            Tool::Project => self.project_center(),
            Tool::Pv => self.pv_center(),
            Tool::Cabin => self.cabin_center(),
            Tool::Motors => self.motors_center(),
        }
    }

    pub fn view_results(&self) -> Element<'_, Message> {
        let col = match self.tool {
            Tool::Project => self.project_results(),
            Tool::Pv => self.pv_results(),
            Tool::Cabin => self.cabin_results(),
            Tool::Motors => self.motors_results(),
        };
        thin(scrollable(col.spacing(theme::SPACE_MD).padding(
            iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            },
        )))
        .into()
    }

    // ---- Progetto ----

    fn project_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Progetto tipo"));
        col = col.push(
            pick_list(
                (0..templates().len()).map(TemplateC).collect::<Vec<_>>(),
                Some(TemplateC(self.template)),
                |t| m(Msg::Template(t)),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(
            text(self.project.description.clone())
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Parti dell'impianto"));
        col = col.push(
            checkbox(self.project.pv.is_some())
                .label("Impianto fotovoltaico")
                .on_toggle(|b| m(Msg::UsePv(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(self.project.substation.is_some())
                .label("Cabina MT/BT propria (CEI 0-16)")
                .on_toggle(|b| m(Msg::UseCabin(b)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            text(format!(
                "{} partenze motore · le aggiungi nella scheda Motori",
                self.project.motors.len()
            ))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(self.field("Corto sul quadro motori", Field::BoardIcc, "kA"));

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Cartiglio della relazione"));
        let input = |label: &'static str, v: &str, on: fn(String) -> Msg| {
            column![
                text(label).size(theme::TEXT_XS).style(theme::text_muted),
                text_input("", v)
                    .on_input(move |s| m(on(s)))
                    .padding([4, 8])
                    .size(theme::TEXT_SM),
            ]
            .spacing(2)
        };
        col = col.push(input("Titolo", &self.project.name, Msg::Name));
        col = col.push(input("Luogo", &self.project.place, Msg::Place));
        col = col.push(input(
            "Committente / azienda",
            &self.tb.company,
            Msg::TbCompany,
        ));
        col = col.push(input("Progettista", &self.tb.author, Msg::TbAuthor));
        col = col.push(
            row![
                input("N. documento", &self.tb.drawing_number, Msg::TbNumber),
                input("Rev.", &self.tb.revision, Msg::TbRevision).width(60),
                input("Data", &self.tb.date, Msg::TbDate).width(100),
            ]
            .spacing(6),
        );
        col.into()
    }

    fn project_center(&self) -> Element<'_, Message> {
        let sections = self.project.sections();
        let toolbar = row![
            icons::icon(icons::Glyph::Solar, 16.0, icons::Tone::Accent),
            text(self.project.name.clone())
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Impianti industriali e FV",
                icons::Tone::Normal,
                Some(Message::ShowSheet("industria-fv")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let mut grid = Column::new().spacing(theme::SPACE_MD);
        for s in &sections {
            grid = grid.push(section_card(s, self.target(s)));
        }
        column![
            container(toolbar).padding([8, 12]),
            thin(scrollable(container(grid).padding(iced::Padding {
                top: 0.0,
                right: 16.0,
                bottom: 16.0,
                left: 12.0
            }))),
        ]
        .into()
    }

    /// La scheda in cui si modifica una parte.
    fn target(&self, s: &Section) -> Option<Msg> {
        if s.title.starts_with("Impianto fotovoltaico") {
            Some(Msg::Tool(Tool::Pv))
        } else if s.title.starts_with("Cabina") {
            Some(Msg::Tool(Tool::Cabin))
        } else if s.title.starts_with("Partenza motore") {
            let name = s.title.trim_start_matches("Partenza motore: ");
            self.project
                .motors
                .iter()
                .position(|f| f.name == name)
                .map(Msg::Select)
        } else {
            None
        }
    }

    fn project_results(&self) -> Column<'_, Message> {
        let (ok, warn, fail) = self.project.tally();
        let mut col = Column::new();
        let verdict = if fail > 0 {
            "Il progetto ha verifiche non superate: guarda le parti in rosso."
        } else if warn > 0 {
            "Tutte le verifiche obbligatorie sono superate; alcune voci vanno valutate."
        } else {
            "Tutte le verifiche sono superate."
        };
        let mut k = column![title("Esito".into())].spacing(6);
        k = k.push(tally_row(Status::Ok, ok, "superate"));
        k = k.push(tally_row(Status::Warn, warn, "da valutare"));
        k = k.push(tally_row(Status::Fail, fail, "non superate"));
        k = k.push(text(verdict).size(theme::TEXT_SM).style(if fail > 0 {
            theme::text_danger
        } else {
            theme::text_accent
        }));
        col = col.push(card(k));

        let mut k = column![title("Documenti".into())].spacing(8);
        k = k.push(
            widgets::labeled_button(
                icons::Glyph::Export,
                "Relazione tecnica PDF",
                icons::Tone::OnAccent,
                Some(m(Msg::ExportPdf)),
                theme::primary,
            )
            .width(Length::Fill),
        );
        k = k.push(
            text("Dati, norme, verifiche con l'esito, apparecchi da prevedere, grafici e gli schemi del quadro su fogli A3 con il cartiglio.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        k = k.push(
            widgets::labeled_button(
                icons::Glyph::Sheet,
                "Apri il quadro negli schemi",
                icons::Tone::Normal,
                Some(m(Msg::OpenBoard)),
                theme::secondary,
            )
            .width(Length::Fill),
        );
        k = k.push(
            text("Il quadro con inverter, motori e servizi, già dimensionato: unifilare, multifilare e fronte quadro.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        if let Some(s) = &self.saved {
            k = k.push(
                text(match s {
                    Ok(t) | Err(t) => t.clone(),
                })
                .size(theme::TEXT_XS)
                .style(if s.is_ok() {
                    theme::text_accent
                } else {
                    theme::text_danger
                }),
            );
        }
        col = col.push(card(k));
        col = col.push(
            text("Calcoli semplificati con dati medi dei cataloghi: adatti allo studio e al progetto di massima. Il progetto esecutivo resta del professionista, con i dati dei costruttori e del distributore.")
                .size(theme::TEXT_XS)
                .style(theme::text_muted),
        );
        col
    }
}

// ---- Pezzi comuni ----

fn dot(s: Status) -> Element<'static, Message> {
    container(space().width(8).height(8))
        .style(move |th: &iced::Theme| {
            let t = theme::tokens(th);
            container::Style::default()
                .background(match s {
                    Status::Ok => t.success,
                    Status::Warn => t.warning,
                    Status::Fail => t.danger,
                })
                .border(iced::border::rounded(4))
        })
        .into()
}

fn tally_row(s: Status, n: usize, label: &str) -> Element<'static, Message> {
    row![
        dot(s),
        text(format!("{n} {label}"))
            .size(theme::TEXT_SM)
            .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// Una verifica: pallino, cosa, valore e limite, norma e nota.
pub(crate) fn check_view(c: &Check) -> Element<'static, Message> {
    let mut col = column![
        row![
            dot(c.status),
            text(c.what.clone())
                .size(theme::TEXT_SM)
                .font(theme::SANS_MEDIUM)
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            space::horizontal().width(14),
            text(format!("{}  ·  limite {}", c.value, c.limit))
                .size(theme::TEXT_XS)
                .font(theme::MONO)
                .width(Length::Fill),
        ],
        row![
            space::horizontal().width(14),
            text(c.norm)
                .size(theme::TEXT_XS)
                .style(theme::text_accent)
                .width(Length::Fill),
        ],
    ]
    .spacing(2);
    if c.status != Status::Ok && !c.note.is_empty() {
        col = col.push(row![
            space::horizontal().width(14),
            text(c.note.clone())
                .size(theme::TEXT_XS)
                .style(theme::text_muted)
                .width(Length::Fill),
        ]);
    }
    col.into()
}

/// Le verifiche in una scheda, le non superate per prime.
pub(crate) fn checks_card(heading: &str, checks: &[Check]) -> Element<'static, Message> {
    let mut sorted: Vec<&Check> = checks.iter().collect();
    sorted.sort_by_key(|c| match c.status {
        Status::Fail => 0,
        Status::Warn => 1,
        Status::Ok => 2,
    });
    let mut k = column![title(heading.to_string())].spacing(10);
    for c in sorted {
        k = k.push(check_view(c));
    }
    card(k)
}

/// Gli apparecchi da prevedere.
pub(crate) fn requirements_card(req: &[Requirement]) -> Element<'static, Message> {
    let mut k = column![title("Da prevedere".into())].spacing(8);
    for r in req {
        k = k.push(
            column![
                text(r.item.clone())
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM),
                text(r.spec.clone()).size(theme::TEXT_XS),
                text(r.norm).size(theme::TEXT_XS).style(theme::text_muted),
            ]
            .spacing(1),
        );
    }
    card(k)
}

/// Una parte del progetto nella panoramica: titolo, esito, dati e verifiche da guardare.
fn section_card(s: &Section, open: Option<Msg>) -> Element<'static, Message> {
    let n = s.checks.len();
    let ok = s.checks.iter().filter(|c| c.status == Status::Ok).count();
    let mut head = row![
        dot(s.status()),
        text(s.title.clone())
            .size(theme::TEXT_MD)
            .font(theme::SANS_SEMIBOLD),
        text(format!("{ok} su {n} verifiche"))
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if let Some(msg) = open {
        head = head.push(
            button(text("Modifica").size(theme::TEXT_XS))
                .padding([3, 8])
                .style(theme::ghost)
                .on_press(m(msg)),
        );
    }
    let mut facts = Column::new().spacing(3);
    for (k, v) in s.facts.iter().take(6) {
        facts = facts.push(
            row![
                text(k.clone())
                    .size(theme::TEXT_XS)
                    .style(theme::text_muted)
                    .width(170),
                text(v.clone()).size(theme::TEXT_XS).width(Length::Fill),
            ]
            .spacing(8),
        );
    }
    let mut col = column![
        head,
        text(s.norms).size(theme::TEXT_XS).style(theme::text_accent),
        facts
    ]
    .spacing(6);
    let bad: Vec<&Check> = s.checks.iter().filter(|c| c.status != Status::Ok).collect();
    for c in bad {
        col = col.push(check_view(c));
    }
    card(col)
}

/// Un menu a tutta larghezza.
fn menu<'a, T>(
    options: Vec<T>,
    selected: Option<T>,
    on: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: Clone + PartialEq + std::fmt::Display + 'a,
{
    pick_list(options, selected, on)
        .width(Length::Fill)
        .padding([5, 8])
        .text_size(theme::TEXT_SM)
        .into()
}

/// Etichetta e menu sulla stessa riga.
fn labeled<'a>(label: &'static str, w: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![
        text(label)
            .size(theme::TEXT_SM)
            .style(theme::text_secondary)
            .width(Length::Fill),
        container(w.into()).width(150),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// La barra sopra i grafici.
fn toolbar<'a>(glyph: icons::Glyph, label: String) -> Element<'a, Message> {
    container(
        row![
            icons::icon(glyph, 16.0, icons::Tone::Accent),
            text(label).size(theme::TEXT_MD).font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Impianti industriali e FV",
                icons::Tone::Normal,
                Some(Message::ShowSheet("industria-fv")),
                theme::ghost,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([8, 12])
    .into()
}

/// Un grafico che riempie lo spazio, con il margine dell'area.
fn chart_box<'a>(c: Chart, name: &'static str) -> Element<'a, Message> {
    container(crate::export::chart(c, name, Length::Fill, Length::Fill))
        .padding(iced::Padding {
            top: 0.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        })
        .height(Length::Fill)
        .into()
}

/// I valori mostrati con due decimali e la virgola.
pub(crate) fn kv(k: &str, v: String) -> Element<'static, Message> {
    crate::power::kv(k, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_relazione_con_i_grafici() {
        for n in 0..templates().len() {
            let mut s = IndustryState::default();
            let _ = s.update(template(n));
            let bytes = s.pdf();
            assert!(bytes.starts_with(b"%PDF"));
            if let Ok(dir) = std::env::var("ELECTRON_TEST_PDF") {
                std::fs::write(format!("{dir}/relazione-{n}.pdf"), &bytes).unwrap();
            }
        }
    }

    #[test]
    fn i_campi_cambiano_il_progetto() {
        let mut s = IndustryState::default();
        let _ = s.update(Msg::Num(Field::PvSeries, "20".into()));
        assert_eq!(s.pv().series, 20);
        // Un valore fuori campo resta nel campo ma non tocca il progetto.
        let _ = s.update(Msg::Num(Field::PvSeries, "200".into()));
        assert_eq!(s.pv().series, 20);
        let _ = s.update(Msg::UsePv(false));
        assert!(s.project.pv.is_none());
        let _ = s.update(Msg::UsePv(true));
        assert_eq!(s.project.pv.map(|p| p.series), Some(20));
    }

    #[test]
    fn aggiungere_e_togliere_motori() {
        let mut s = IndustryState::default();
        let _ = s.update(template(1));
        let n = s.project.motors.len();
        let _ = s.update(Msg::Add);
        assert_eq!(s.project.motors.len(), n + 1);
        assert_eq!(s.motor, n);
        let _ = s.update(Msg::Remove);
        assert_eq!(s.project.motors.len(), n);
    }
}
