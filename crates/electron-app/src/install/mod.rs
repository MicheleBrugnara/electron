//! L'area degli schemi: il quadro con i suoi circuiti, lo schema unifilare a fogli e le
//! verifiche di ogni linea.
//!
//! Il modello e il disegno sono nel crate `electron-install`; qui ci sono i campi, il
//! foglio e i risultati.

pub(crate) mod sheet;

use iced::widget::{
    button, canvas, checkbox, column, container, pick_list, row, scrollable, space, text,
    text_input, Column,
};
use iced::{Alignment, Element, Length, Task};

use electron_core::titleblock::TitleBlock;
use electron_doc as doc;
use electron_install::board::{examples, Board, Circuit, LoadKind, Rcd, RcdClass, System};
use electron_install::drawing::Drawing;
use electron_install::pdf::{self, View};
use electron_install::single_line::{cable_text, device_text};
use electron_power::cable::{Insulation, Method, DROP_LIMIT_PCT, SECTIONS};
use electron_power::protection::{Curve, Device, RcdKind};

use crate::plant::{check_row, choice_picker, Choice, Kind};
use crate::power::{card, field_row, kv, num, plain, title, within};
use crate::rf::{positive, thin};
use crate::{icons, theme, widgets, Message};

// ---- Voci dei menu ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example(pub usize);

impl std::fmt::Display for Example {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(examples()[self.0].0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sys(pub System);

impl std::fmt::Display for Sys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            System::Tt => "TT (fornitura in bassa tensione)",
            System::Tn => "TN-S (cabina propria)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Load(pub LoadKind);

impl std::fmt::Display for Load {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.label())
    }
}

/// Le scelte del differenziale.
const RCDS: [Option<Rcd>; 9] = [
    None,
    Some(Rcd {
        idn: 0.03,
        kind: RcdKind::General,
        class: RcdClass::A,
    }),
    Some(Rcd {
        idn: 0.03,
        kind: RcdKind::General,
        class: RcdClass::Ac,
    }),
    Some(Rcd {
        idn: 0.03,
        kind: RcdKind::General,
        class: RcdClass::F,
    }),
    Some(Rcd {
        idn: 0.03,
        kind: RcdKind::General,
        class: RcdClass::B,
    }),
    Some(Rcd {
        idn: 0.3,
        kind: RcdKind::General,
        class: RcdClass::A,
    }),
    Some(Rcd {
        idn: 0.3,
        kind: RcdKind::Selective,
        class: RcdClass::A,
    }),
    Some(Rcd {
        idn: 0.5,
        kind: RcdKind::Selective,
        class: RcdClass::A,
    }),
    Some(Rcd {
        idn: 1.0,
        kind: RcdKind::Selective,
        class: RcdClass::A,
    }),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RcdOpt(pub Option<Rcd>);

impl std::fmt::Display for RcdOpt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            None => f.write_str("Nessun differenziale"),
            Some(r) => write!(f, "Differenziale {}", r.label()),
        }
    }
}

fn rcd_options() -> Vec<RcdOpt> {
    RCDS.iter().map(|r| RcdOpt(*r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section(pub f64);

impl std::fmt::Display for Section {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} mm²",
            num(self.0, if self.0.fract() == 0.0 { 0 } else { 1 })
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ins(pub Insulation);

impl std::fmt::Display for Ins {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Insulation::Pvc => "FS17, PVC 70 °C",
            Insulation::Epr => "FG16, EPR 90 °C",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posa(pub Method);

impl std::fmt::Display for Posa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Method::Conduit => "In tubo",
            Method::Wall => "A parete",
            Method::Tray => "Su passerella",
            Method::Buried => "Interrato",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Icu(pub f64);

impl std::fmt::Display for Icu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} kA", num(self.0, 1))
    }
}

const ICU: [f64; 4] = [4.5, 6.0, 10.0, 15.0];

fn to_choice(d: &Device) -> Choice {
    match *d {
        Device::Breaker { rating, curve } => Choice {
            kind: Kind::Breaker(curve),
            rating,
        },
        Device::Fuse { rating } => Choice {
            kind: Kind::Fuse,
            rating,
        },
    }
}

// ---- Stato ----

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    /// Un quadro già fatto, da un progetto dell'area industria e FV.
    Load(Box<Board>),
    ThreePhase(bool),
    System(Sys),
    Icc(String),
    Ra(String),
    Demand(String),
    Main(Choice),
    MainRcd(RcdOpt),
    Icu(Icu),
    Select(usize),
    Add,
    Remove,
    DesignAll,
    Design,
    Sheet(usize),
    View(View),
    Name(String),
    Kind(Load),
    P(String),
    Pf(String),
    CircuitThree(bool),
    Device(Choice),
    Rcd(RcdOpt),
    Section(Section),
    Length(String),
    Insulation(Ins),
    Method(Posa),
    TbTitle(String),
    TbAuthor(String),
    TbCompany(String),
    TbNumber(String),
    TbRevision(String),
    TbDate(String),
    ExportPdf,
    PdfTo(Option<std::path::PathBuf>),
}

/// I testi dei campi numerici, finché non diventano valori validi.
#[derive(Default)]
struct Buffers {
    icc: String,
    ra: String,
    demand: String,
    p: String,
    pf: String,
    length: String,
}

pub struct InstallState {
    board: Board,
    selected: usize,
    sheet: usize,
    buf: Buffers,
    note: Option<String>,
    sheets: Vec<(View, Drawing)>,
    view: View,
    /// I fogli completi (cornice e cartiglio), come escono nel PDF.
    pages: Vec<doc::Drawing>,
    tb: TitleBlock,
    /// L'esito dell'ultima esportazione.
    saved: Option<Result<String, String>>,
}

impl Default for InstallState {
    fn default() -> Self {
        let mut s = InstallState {
            board: examples()[0].1.clone(),
            selected: 0,
            sheet: 0,
            buf: Buffers::default(),
            note: None,
            sheets: Vec::new(),
            view: View::SingleLine,
            pages: Vec::new(),
            tb: TitleBlock {
                date: crate::export::dialog::today(),
                ..TitleBlock::default()
            },
            saved: None,
        };
        s.load(0);
        s
    }
}

fn m(msg: Msg) -> Message {
    Message::Install(msg)
}

/// Sceglie un esempio (per l'ambiente di sviluppo).
pub fn example(n: usize) -> Msg {
    Msg::Example(Example(n % examples().len()))
}

impl InstallState {
    fn load(&mut self, n: usize) {
        self.set_board(examples()[n].1.clone());
    }

    /// Mette nel foglio un quadro arrivato da fuori (per esempio da un progetto tipo).
    fn set_board(&mut self, board: Board) {
        self.board = board;
        self.selected = 0;
        self.sheet = 0;
        self.note = None;
        self.tb.title = self.board.name.clone();
        self.buf.icc = plain(self.board.supply.icc_ka);
        self.buf.ra = plain(self.board.supply.ra);
        self.buf.demand = plain(self.board.demand);
        self.fill_circuit();
        self.redraw();
    }

    fn fill_circuit(&mut self) {
        if let Some(c) = self.board.circuits.get(self.selected) {
            self.buf.p = plain(c.p);
            self.buf.pf = plain(c.pf);
            self.buf.length = plain(c.length);
        }
    }

    fn redraw(&mut self) {
        self.sheets = pdf::drawings(&self.board);
        self.pages = pdf::pages(&self.board, &self.tb);
        self.sheet = self.sheet.min(self.sheets.len().saturating_sub(1));
        // Un circuito in più o in meno sposta i fogli: si resta sulla stessa vista.
        if self.sheets.get(self.sheet).map(|s| s.0) != Some(self.view) {
            self.follow();
        }
    }

    /// Porta il foglio sulla vista corrente che mostra il circuito scelto.
    fn follow(&mut self) {
        if let Some(n) = pdf::locate(&self.sheets, self.view, self.selected) {
            self.sheet = n;
        }
    }

    fn circuit(&mut self) -> Option<&mut Circuit> {
        self.board.circuits.get_mut(self.selected)
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Example(e) => {
                self.load(e.0);
                return Task::none();
            }
            Msg::Load(b) => {
                self.set_board(*b);
                return Task::none();
            }
            Msg::ExportPdf => {
                let name = if self.tb.title.trim().is_empty() {
                    "schema-quadro".to_string()
                } else {
                    self.tb.title.trim().to_string()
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
            Msg::PdfTo(None) => return Task::none(),
            Msg::PdfTo(Some(mut path)) => {
                if path.extension().is_none() {
                    path.set_extension("pdf");
                }
                let bytes = pdf::pdf(&self.board, &self.tb);
                self.saved = Some(match std::fs::write(&path, bytes) {
                    Ok(()) => Ok(format!("Schema salvato in {}", path.display())),
                    Err(e) => Err(format!("Impossibile scrivere {}: {e}", path.display())),
                });
                return Task::none();
            }
            Msg::TbTitle(v) => self.tb.title = v,
            Msg::TbAuthor(v) => self.tb.author = v,
            Msg::TbCompany(v) => self.tb.company = v,
            Msg::TbNumber(v) => self.tb.drawing_number = v,
            Msg::TbRevision(v) => self.tb.revision = v,
            Msg::TbDate(v) => self.tb.date = v,
            Msg::ThreePhase(b) => {
                self.board.supply.three_phase = b;
                if !b {
                    for c in &mut self.board.circuits {
                        c.three_phase = false;
                    }
                }
            }
            Msg::System(s) => self.board.supply.system = s.0,
            Msg::Icc(s) => {
                if let Some(v) = within(&s, 0.5, 50.0) {
                    self.board.supply.icc_ka = v;
                }
                self.buf.icc = s;
            }
            Msg::Ra(s) => {
                if let Some(v) = positive(&s) {
                    self.board.supply.ra = v;
                }
                self.buf.ra = s;
            }
            Msg::Demand(s) => {
                if let Some(v) = within(&s, 0.1, 1.0) {
                    self.board.demand = v;
                }
                self.buf.demand = s;
            }
            Msg::Main(c) => self.board.main = c.device(),
            Msg::MainRcd(r) => self.board.main_rcd = r.0,
            Msg::Icu(i) => self.board.icu_ka = i.0,
            Msg::Select(i) => {
                if i < self.board.circuits.len() {
                    self.selected = i;
                    self.follow();
                    self.fill_circuit();
                }
                return Task::none();
            }
            Msg::Sheet(n) => {
                self.sheet = n.min(self.sheets.len().saturating_sub(1));
                self.view = self.sheets[self.sheet].0;
                return Task::none();
            }
            Msg::View(v) => {
                self.view = v;
                self.follow();
                return Task::none();
            }
            Msg::Add => {
                let n = self.board.circuits.len() + 1;
                let mut c = Circuit {
                    name: format!("Circuito {n}"),
                    kind: LoadKind::Sockets,
                    p: 2000.0,
                    pf: 0.95,
                    three_phase: false,
                    device: Device::Breaker {
                        rating: 16.0,
                        curve: Curve::C,
                    },
                    rcd: RCDS[1],
                    section: 2.5,
                    length: 20.0,
                    insulation: Insulation::Pvc,
                    method: Method::Conduit,
                };
                c.design();
                self.board.circuits.push(c);
                self.selected = n - 1;
                self.fill_circuit();
                self.redraw();
                self.follow();
            }
            Msg::Remove => {
                if self.board.circuits.len() > 1 {
                    self.board.circuits.remove(self.selected);
                    self.selected = self.selected.min(self.board.circuits.len() - 1);
                    self.fill_circuit();
                }
            }
            Msg::DesignAll => {
                let mut bad = Vec::new();
                for c in &mut self.board.circuits {
                    if !c.design() {
                        bad.push(c.name.clone());
                    }
                }
                self.note = (!bad.is_empty()).then(|| {
                    format!(
                        "Nessuna sezione fino a 120 mm² va bene per: {}.",
                        bad.join(", ")
                    )
                });
            }
            Msg::Design => {
                let ok = self.circuit().map(|c| c.design()).unwrap_or(true);
                self.note = (!ok).then(|| {
                    "Nessuna sezione fino a 120 mm² va bene: dividi il carico.".to_string()
                });
            }
            Msg::Name(s) => {
                if let Some(c) = self.circuit() {
                    c.name = s;
                }
            }
            Msg::Kind(k) => {
                if let Some(c) = self.circuit() {
                    c.kind = k.0;
                }
            }
            Msg::P(s) => {
                if let (Some(v), Some(c)) =
                    (positive(&s), self.board.circuits.get_mut(self.selected))
                {
                    c.p = v;
                }
                self.buf.p = s;
            }
            Msg::Pf(s) => {
                if let (Some(v), Some(c)) = (
                    within(&s, 0.1, 1.0),
                    self.board.circuits.get_mut(self.selected),
                ) {
                    c.pf = v;
                }
                self.buf.pf = s;
            }
            Msg::Length(s) => {
                if let (Some(v), Some(c)) = (
                    within(&s, 0.5, 2000.0),
                    self.board.circuits.get_mut(self.selected),
                ) {
                    c.length = v;
                }
                self.buf.length = s;
            }
            Msg::CircuitThree(b) => {
                let three = self.board.supply.three_phase;
                if let Some(c) = self.circuit() {
                    c.three_phase = b && three;
                }
            }
            Msg::Device(ch) => {
                if let Some(c) = self.circuit() {
                    c.device = ch.device();
                }
            }
            Msg::Rcd(r) => {
                if let Some(c) = self.circuit() {
                    c.rcd = r.0;
                }
            }
            Msg::Section(s) => {
                if let Some(c) = self.circuit() {
                    c.section = s.0;
                }
            }
            Msg::Insulation(i) => {
                if let Some(c) = self.circuit() {
                    c.insulation = i.0;
                }
            }
            Msg::Method(p) => {
                if let Some(c) = self.circuit() {
                    c.method = p.0;
                }
            }
        }
        self.redraw();
        Task::none()
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let b = &self.board;
        let report = b.report();
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Quadro"));
        col = col.push(
            pick_list(
                (0..examples().len()).map(Example).collect::<Vec<_>>(),
                None::<Example>,
                |e| m(Msg::Example(e)),
            )
            .placeholder("Esempi…")
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(
            checkbox(b.supply.three_phase)
                .label("Fornitura trifase 400 V")
                .on_toggle(|v| m(Msg::ThreePhase(v)))
                .text_size(theme::TEXT_SM),
        );
        col = col.push(
            pick_list(
                [Sys(System::Tt), Sys(System::Tn)],
                Some(Sys(b.supply.system)),
                |s| m(Msg::System(s)),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(field_row(
            "Icc all'origine",
            &self.buf.icc,
            within(&self.buf.icc, 0.5, 50.0).is_some(),
            "kA",
            |s| m(Msg::Icc(s)),
        ));
        if b.supply.system == System::Tt {
            col = col.push(field_row(
                "Resistenza di terra RA",
                &self.buf.ra,
                positive(&self.buf.ra).is_some(),
                "Ω",
                |s| m(Msg::Ra(s)),
            ));
        }
        col = col.push(field_row(
            "Contemporaneità",
            &self.buf.demand,
            within(&self.buf.demand, 0.1, 1.0).is_some(),
            "",
            |s| m(Msg::Demand(s)),
        ));
        col = col.push(
            text("Generale")
                .size(theme::TEXT_SM)
                .style(theme::text_secondary),
        );
        col = col.push(choice_picker(to_choice(&b.main), |c| m(Msg::Main(c))));
        col = col.push(
            row![
                pick_list(rcd_options(), Some(RcdOpt(b.main_rcd)), |r| m(
                    Msg::MainRcd(r)
                ))
                .width(Length::Fill)
                .padding([4, 8])
                .text_size(theme::TEXT_SM),
                pick_list(ICU.map(Icu), Some(Icu(b.icu_ka)), |i| m(Msg::Icu(i)))
                    .width(84)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
            ]
            .spacing(6),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Circuiti"));
        let mut list = Column::new().spacing(2);
        for (i, (c, r)) in b.circuits.iter().zip(&report.circuits).enumerate() {
            let ok = r.ok();
            let dot = container(space().width(7).height(7)).style(move |th: &iced::Theme| {
                let t = theme::tokens(th);
                container::Style::default()
                    .background(if ok { t.success } else { t.danger })
                    .border(iced::border::rounded(4))
            });
            list = list.push(
                button(
                    row![
                        text(format!("{}", i + 1))
                            .size(theme::TEXT_XS)
                            .font(theme::MONO)
                            .style(theme::text_muted)
                            .width(16),
                        text(c.name.clone())
                            .size(theme::TEXT_SM)
                            .width(Length::Fill),
                        text(device_text(&c.device))
                            .size(theme::TEXT_XS)
                            .font(theme::MONO)
                            .style(theme::text_secondary),
                        dot,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([4, 8])
                .style(theme::list_item(i == self.selected))
                .on_press(m(Msg::Select(i))),
            );
        }
        col = col.push(list);
        col = col.push(
            row![
                widgets::labeled_button(
                    icons::Glyph::New,
                    "Aggiungi",
                    icons::Tone::Normal,
                    Some(m(Msg::Add)),
                    theme::secondary,
                ),
                widgets::labeled_button(
                    icons::Glyph::Sparkle,
                    "Dimensiona tutti",
                    icons::Tone::Normal,
                    Some(m(Msg::DesignAll)),
                    theme::secondary,
                ),
            ]
            .spacing(6),
        );
        if let Some(n) = &self.note {
            col = col.push(text(n).size(theme::TEXT_XS).style(theme::text_danger));
        }

        if let Some(c) = b.circuits.get(self.selected) {
            col = col.push(space::vertical().height(6));
            col = col.push(widgets::section(&format!("Circuito {}", self.selected + 1)));
            col = col.push(
                text_input("Nome", &c.name)
                    .on_input(|s| m(Msg::Name(s)))
                    .style(theme::input(true))
                    .padding([4, 8])
                    .size(theme::TEXT_SM),
            );
            col = col.push(
                pick_list(LoadKind::ALL.map(Load), Some(Load(c.kind)), |k| {
                    m(Msg::Kind(k))
                })
                .width(Length::Fill)
                .padding([4, 8])
                .text_size(theme::TEXT_SM),
            );
            col = col.push(field_row(
                "Potenza",
                &self.buf.p,
                positive(&self.buf.p).is_some(),
                "W",
                |s| m(Msg::P(s)),
            ));
            col = col.push(field_row(
                "cos φ",
                &self.buf.pf,
                within(&self.buf.pf, 0.1, 1.0).is_some(),
                "",
                |s| m(Msg::Pf(s)),
            ));
            if b.supply.three_phase {
                col = col.push(
                    checkbox(c.three_phase)
                        .label("Carico trifase")
                        .on_toggle(|v| m(Msg::CircuitThree(v)))
                        .text_size(theme::TEXT_SM),
                );
            }
            col = col.push(choice_picker(to_choice(&c.device), |ch| m(Msg::Device(ch))));
            col = col.push(
                pick_list(rcd_options(), Some(RcdOpt(c.rcd)), |r| m(Msg::Rcd(r)))
                    .width(Length::Fill)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
            );
            col = col.push(
                row![
                    pick_list(SECTIONS.map(Section), Some(Section(c.section)), |s| m(
                        Msg::Section(s)
                    ))
                    .width(Length::Fill)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
                    pick_list(
                        [Ins(Insulation::Pvc), Ins(Insulation::Epr)],
                        Some(Ins(c.insulation)),
                        |i| m(Msg::Insulation(i))
                    )
                    .width(Length::Fill)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
                ]
                .spacing(6),
            );
            col = col.push(
                pick_list(Method::ALL.map(Posa), Some(Posa(c.method)), |p| {
                    m(Msg::Method(p))
                })
                .width(Length::Fill)
                .padding([4, 8])
                .text_size(theme::TEXT_SM),
            );
            col = col.push(field_row(
                "Lunghezza",
                &self.buf.length,
                within(&self.buf.length, 0.5, 2000.0).is_some(),
                "m",
                |s| m(Msg::Length(s)),
            ));
            col = col.push(
                row![
                    widgets::labeled_button(
                        icons::Glyph::Sparkle,
                        "Dimensiona",
                        icons::Tone::OnAccent,
                        Some(m(Msg::Design)),
                        theme::primary,
                    ),
                    space::horizontal(),
                    widgets::labeled_button(
                        icons::Glyph::Delete,
                        "Elimina",
                        icons::Tone::Normal,
                        (b.circuits.len() > 1).then(|| m(Msg::Remove)),
                        theme::ghost,
                    ),
                ]
                .align_y(Alignment::Center),
            );
        }
        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Cartiglio"));
        let tb = &self.tb;
        for (label, value, msg) in [
            ("Titolo", &tb.title, Msg::TbTitle as fn(String) -> Msg),
            ("Disegnato da", &tb.author, Msg::TbAuthor),
            ("Ente o azienda", &tb.company, Msg::TbCompany),
            ("Numero disegno", &tb.drawing_number, Msg::TbNumber),
            ("Revisione", &tb.revision, Msg::TbRevision),
            ("Data", &tb.date, Msg::TbDate),
        ] {
            col = col.push(
                row![
                    text(label)
                        .size(theme::TEXT_SM)
                        .style(theme::text_secondary)
                        .width(110),
                    text_input("", value)
                        .on_input(move |v| m(msg(v)))
                        .style(theme::input(true))
                        .padding([4, 8])
                        .size(theme::TEXT_SM),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        container(thin(scrollable(container(col).padding(iced::Padding {
            top: 10.0,
            right: 16.0,
            bottom: 16.0,
            left: 14.0,
        }))))
        .width(330)
        .height(Length::Fill)
        .style(theme::panel)
        .into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let total = self.sheets.len();
        let nav = |label: &'static str, to: Option<usize>| {
            button(text(label).size(theme::TEXT_MD))
                .padding([2, 10])
                .style(theme::ghost)
                .on_press_maybe(to.map(|n| m(Msg::Sheet(n))))
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Sheet, 16.0, icons::Tone::Accent),
            container(
                iced::widget::Row::from_vec(
                    View::ALL
                        .iter()
                        .map(|v| {
                            button(
                                text(v.label())
                                    .size(theme::TEXT_SM)
                                    .font(theme::SANS_MEDIUM),
                            )
                            .padding([4, 10])
                            .style(theme::tab(self.view == *v))
                            .on_press(m(Msg::View(*v)))
                            .into()
                        })
                        .collect(),
                )
                .spacing(2),
            )
            .padding(3)
            .style(|th: &iced::Theme| {
                container::Style::default()
                    .background(theme::tokens(th).chrome)
                    .border(iced::border::rounded(theme::RADIUS_MD + 2.0))
            }),
            space::horizontal(),
            nav("‹", self.sheet.checked_sub(1)),
            text(format!("Foglio {}/{}", self.sheet + 1, total))
                .size(theme::TEXT_SM)
                .font(theme::MONO)
                .wrapping(iced::widget::text::Wrapping::None),
            nav("›", (self.sheet + 1 < total).then_some(self.sheet + 1)),
            widgets::labeled_button(
                icons::Glyph::Export,
                "PDF",
                icons::Tone::Normal,
                Some(m(Msg::ExportPdf)),
                theme::ghost,
            ),
            widgets::labeled_button(
                icons::Glyph::Book,
                "Teoria",
                icons::Tone::Normal,
                Some(Message::ShowSheet("schemi")),
                theme::ghost,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let body: Element<'_, Message> =
            match (self.pages.get(self.sheet), self.sheets.get(self.sheet)) {
                (Some(page), Some((_, d))) => canvas(sheet::SheetView {
                    page,
                    hotspots: &d.hotspots,
                    selected: Some(self.selected),
                    on_select: |i| m(Msg::Select(i)),
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
                _ => text("").into(),
            };
        column![
            container(toolbar).padding([8, 12]),
            container(body)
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
        let b = &self.board;
        let r = b.report();
        let mut col = Column::new()
            .spacing(theme::SPACE_MD)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            });

        let mut k = column![title(b.name.clone())].spacing(6);
        k = k.push(kv(
            "Potenza installata",
            format!("{} kW", num(r.p_installed / 1000.0, 1)),
        ));
        k = k.push(kv(
            "Con la contemporaneità",
            format!("{} kW", num(r.p_demand / 1000.0, 1)),
        ));
        if b.supply.three_phase {
            let max = r.phase_currents.iter().cloned().fold(1e-9, f64::max);
            for (name, i) in ["L1", "L2", "L3"].iter().zip(r.phase_currents) {
                let frac = (i / max) as f32;
                k = k.push(
                    row![
                        text(*name).size(theme::TEXT_XS).font(theme::MONO).width(22),
                        container(
                            container(space().height(6))
                                .width(Length::FillPortion((frac * 1000.0).max(1.0) as u16))
                                .style(|th: &iced::Theme| {
                                    container::Style::default()
                                        .background(theme::tokens(th).accent)
                                        .border(iced::border::rounded(3))
                                })
                        )
                        .width(Length::Fill),
                        text(format!("{} A", num(i, 1)))
                            .size(theme::TEXT_XS)
                            .font(theme::MONO)
                            .width(56)
                            .align_x(iced::alignment::Horizontal::Right),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
            k = k.push(kv("Squilibrio", format!("{} %", num(r.unbalance_pct, 0))));
        }
        k = k.push(check_row(
            r.main_ok,
            format!("Generale {}", device_text(&b.main)),
            format!(
                "Corrente della fase più carica {} A, nominale {} A",
                num(r.ib_main, 1),
                num(b.main.rating(), 0)
            ),
        ));
        k = k.push(check_row(
            r.icu_ok,
            "Potere di interruzione".into(),
            format!(
                "Icu {} kA con {} kA presunti all'origine",
                num(b.icu_ka, 1),
                num(b.supply.icc_ka, 1)
            ),
        ));
        col = col.push(card(k));

        if let (Some(c), Some(cr)) = (b.circuits.get(self.selected), r.circuits.get(self.selected))
        {
            let ch = &cr.checks;
            let mut k = column![title(format!("{}. {}", self.selected + 1, c.name))].spacing(8);
            k = k.push(
                text(format!(
                    "{} · {} · {} · {} m · fase {}",
                    device_text(&c.device),
                    c.rcd
                        .map(|r| format!("Id {}", r.label()))
                        .unwrap_or("senza Id".into()),
                    cable_text(c),
                    num(c.length, 0),
                    cr.phase.label()
                ))
                .size(theme::TEXT_XS)
                .style(theme::text_secondary),
            );
            k = k.push(check_row(
                ch.coordination,
                "Ib ≤ In ≤ Iz".into(),
                format!(
                    "{} ≤ {} ≤ {} A",
                    num(cr.ib, 1),
                    num(c.device.rating(), 0),
                    num(ch.iz, 1)
                ),
            ));
            k = k.push(check_row(
                ch.overload,
                "Sovraccarico: I2 ≤ 1,45 Iz".into(),
                format!(
                    "{} ≤ {} A",
                    num(c.device.conventional_trip(), 1),
                    num(1.45 * ch.iz, 1)
                ),
            ));
            k = k.push(check_row(
                ch.drop_ok,
                format!("Caduta di tensione {} %", num(ch.drop_pct, 2)),
                format!("Fino al {} %", num(DROP_LIMIT_PCT, 0)),
            ));
            k = k.push(check_row(
                ch.thermal_ok,
                "Corto in fondo alla linea".into(),
                format!(
                    "Icc {} A: il cavo regge {}",
                    num(ch.icc_end, 0),
                    if ch.withstand >= 1.0 {
                        format!("{} s", num(ch.withstand, 1))
                    } else {
                        format!("{} ms", num(ch.withstand * 1000.0, 0))
                    }
                ),
            ));
            k = k.push(check_row(
                cr.earth_ok,
                if b.supply.system == System::Tt {
                    "Contatti indiretti: RA · IΔn ≤ 50 V".into()
                } else {
                    "Contatti indiretti (TN)".into()
                },
                match (b.supply.system, c.rcd.or(b.main_rcd)) {
                    (System::Tt, Some(rc)) => format!(
                        "{} Ω × {} = {} V",
                        num(b.supply.ra, 0),
                        num(rc.idn, 2),
                        num(b.supply.ra * rc.idn, 1)
                    ),
                    (System::Tt, None) => {
                        "Nel sistema TT ogni circuito deve avere un differenziale.".into()
                    }
                    (System::Tn, _) => {
                        "Si verifica con l'impedenza dell'anello di guasto (non calcolata qui)."
                            .into()
                    }
                },
            ));
            k = k.push(match cr.selectivity {
                None => kv("Selettività con il generale", "totale".into()),
                Some(i) => kv(
                    "Selettività con il generale",
                    format!("fino a {} A", num(i, 0)),
                ),
            });
            col = col.push(card(k));
        }

        let bad: Vec<String> = b
            .circuits
            .iter()
            .zip(&r.circuits)
            .enumerate()
            .filter(|(_, (_, cr))| !cr.ok())
            .map(|(i, (c, _))| format!("{}. {}", i + 1, c.name))
            .collect();
        let summary = if bad.is_empty() {
            text("Tutti i circuiti superano le verifiche.")
                .size(theme::TEXT_SM)
                .style(theme::text_accent)
        } else {
            text(format!("Da sistemare: {}.", bad.join(", ")))
                .size(theme::TEXT_SM)
                .style(theme::text_danger)
        };
        if let Some(saved) = &self.saved {
            col = col.push(card(match saved {
                Ok(s) => text(s.clone())
                    .size(theme::TEXT_SM)
                    .style(theme::text_accent),
                Err(e) => text(e.clone())
                    .size(theme::TEXT_SM)
                    .style(theme::text_danger),
            }));
        }
        col = col.push(card(
            column![
                summary,
                text(
                    "Il PDF è identico al foglio: A3 orizzontale con la cornice, le zone di \
                 riferimento e il cartiglio compilato a sinistra."
                )
                .size(theme::TEXT_XS)
                .style(theme::text_muted)
            ]
            .spacing(6),
        ));
        thin(scrollable(col)).into()
    }
}
