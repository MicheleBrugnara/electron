//! L'area PLC: il programma a contatti di un esercizio, la simulazione del ciclo di
//! scansione con i pulsanti e le lampade del quadro, la modifica dei segmenti e il PDF.
//!
//! Il linguaggio, il simulatore e il disegno sono nel crate `electron-plc`; qui ci sono
//! i pannelli e il foglio.

use std::fmt;

use iced::widget::{
    canvas, checkbox, column, container, mouse_area, pick_list, row, scrollable, space, text,
    text_input, Column,
};
use iced::{Alignment, Element, Length, Task};

use electron_core::titleblock::TitleBlock;
use electron_doc as doc;
use electron_install::drawing::{pt, Hotspot};
use electron_plc::addr::{Addr, INPUTS};
use electron_plc::draw::{self, Hit, Part};
use electron_plc::examples;
use electron_plc::ladder::{Contact, Net, Output, Program, Rung};
use electron_plc::pdf;
use electron_plc::sim::Plc;

use crate::install::sheet;
use crate::power::{card, kv, title};
use crate::rf::thin;
use crate::{icons, theme, widgets, Message};

/// Durata di una scansione simulata, ms.
pub const SCAN_MS: u32 = 10;
/// Ogni quanto si aggiorna lo schermo durante la simulazione, ms.
pub const TICK_MS: u64 = 50;

// ---- Voci dei menu ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Example(pub usize);

impl fmt::Display for Example {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&examples::all()[self.0].name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind(Contact);

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.label())
    }
}

/// Il tipo di uscita, senza indirizzo e preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutKind {
    Coil,
    NegCoil,
    Set,
    Reset,
    Ton,
    Tof,
    Tp,
    Ctu,
    Ctd,
}

impl OutKind {
    const ALL: [OutKind; 9] = [
        OutKind::Coil,
        OutKind::NegCoil,
        OutKind::Set,
        OutKind::Reset,
        OutKind::Ton,
        OutKind::Tof,
        OutKind::Tp,
        OutKind::Ctu,
        OutKind::Ctd,
    ];

    fn of(o: &Output) -> OutKind {
        match o {
            Output::Coil(_) => OutKind::Coil,
            Output::NegCoil(_) => OutKind::NegCoil,
            Output::Set(_) => OutKind::Set,
            Output::Reset(_) => OutKind::Reset,
            Output::Ton(..) => OutKind::Ton,
            Output::Tof(..) => OutKind::Tof,
            Output::Tp(..) => OutKind::Tp,
            Output::Ctu(..) => OutKind::Ctu,
            Output::Ctd(..) => OutKind::Ctd,
        }
    }

    /// La stessa uscita con un altro tipo, tenendo quello che si può tenere.
    fn apply(self, o: &Output) -> Output {
        let a = o.target();
        let bit = match a {
            Addr::Q(_) | Addr::M(_) => a,
            _ => Addr::Q(0),
        };
        let t = match a {
            Addr::T(n) => n,
            _ => 0,
        };
        let c = match a {
            Addr::C(n) => n,
            _ => 0,
        };
        let timer_p = match o {
            Output::Ton(_, p) | Output::Tof(_, p) | Output::Tp(_, p) => *p,
            _ => 1000,
        };
        let count_p = match o {
            Output::Ctu(_, p) | Output::Ctd(_, p) => *p,
            _ => 10,
        };
        match self {
            OutKind::Coil => Output::Coil(bit),
            OutKind::NegCoil => Output::NegCoil(bit),
            OutKind::Set => Output::Set(bit),
            OutKind::Reset => Output::Reset(a),
            OutKind::Ton => Output::Ton(t, timer_p),
            OutKind::Tof => Output::Tof(t, timer_p),
            OutKind::Tp => Output::Tp(t, timer_p),
            OutKind::Ctu => Output::Ctu(c, count_p),
            OutKind::Ctd => Output::Ctd(c, count_p),
        }
    }
}

impl fmt::Display for OutKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let o = self.apply(&Output::Coil(Addr::Q(0)));
        f.write_str(o.label())
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Example(Example),
    Run(bool),
    Step,
    Reset,
    Tick,
    /// Un pulsante del quadro premuto o rilasciato.
    Press(usize, bool),
    Pick(usize),
    /// Sceglie un segmento.
    Select(usize),
    /// Modifica dell'elemento scelto.
    ContactKind(Kind),
    Address(String),
    OutputKind(OutKind),
    Preset(String),
    Comment(String),
    AddSeries,
    AddParallel,
    AddOutput,
    Remove,
    AddRung,
    RemoveRung,
    TbTitle(String),
    TbAuthor(String),
    TbCompany(String),
    TbNumber(String),
    TbRevision(String),
    TbDate(String),
    ExportPdf,
    PdfTo(Option<std::path::PathBuf>),
}

pub struct PlcState {
    example: usize,
    prog: Program,
    plc: Plc,
    running: bool,
    /// I pulsanti come li vede l'operatore: premuto o no (il morsetto dipende da NA/NC).
    pressed: [bool; INPUTS],
    selected: Option<(usize, Part)>,
    /// Il testo dell'indirizzo e del preset in modifica.
    addr_buf: String,
    preset_buf: String,
    page: doc::Drawing,
    hits: Vec<Hit>,
    hotspots: Vec<Hotspot>,
    tb: TitleBlock,
    saved: Option<Result<String, String>>,
}

impl Default for PlcState {
    fn default() -> Self {
        let mut s = PlcState {
            example: 0,
            prog: examples::start_stop(),
            plc: Plc::new(),
            running: true,
            pressed: [false; INPUTS],
            selected: None,
            addr_buf: String::new(),
            preset_buf: String::new(),
            page: doc::Drawing::default(),
            hits: Vec::new(),
            hotspots: Vec::new(),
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
    Message::Plc(msg)
}

/// Sceglie un esempio (per l'ambiente di sviluppo).
pub fn example(n: usize) -> Msg {
    Msg::Example(Example(n % examples::all().len()))
}

impl PlcState {
    pub fn running(&self) -> bool {
        self.running
    }

    fn load(&mut self, n: usize) {
        self.example = n;
        self.prog = examples::all()[n].clone();
        self.pressed = [false; INPUTS];
        self.selected = None;
        self.tb.title = self.prog.name.clone();
        self.restart();
    }

    fn restart(&mut self) {
        self.plc = Plc::for_program(&self.prog);
        self.apply_inputs();
        self.plc.scan(&self.prog, SCAN_MS);
        self.refresh();
    }

    fn apply_inputs(&mut self) {
        let rest = self.prog.rest_inputs();
        for i in 0..INPUTS {
            self.plc.inputs[i] = self.pressed[i] != rest[i];
        }
    }

    /// Ridisegna il programma con lo stato del PLC.
    fn refresh(&mut self) {
        let (d, hits) = draw::program(&self.prog, Some(&self.plc), self.selected);
        self.hotspots = hits
            .iter()
            .enumerate()
            .map(|(i, h)| Hotspot {
                id: i,
                min: pt(h.rect.x as f64, h.rect.y as f64),
                max: pt(h.rect.right() as f64, h.rect.bottom() as f64),
            })
            .collect();
        self.hits = hits;
        self.page = d;
    }

    fn rung_mut(&mut self) -> Option<&mut Rung> {
        let (r, _) = self.selected?;
        self.prog.rungs.get_mut(r)
    }

    fn contact_mut(&mut self) -> Option<&mut Net> {
        let (r, part) = self.selected?;
        let Part::Contact(k) = part else { return None };
        self.prog.rungs.get_mut(r)?.net.get_mut(k)
    }

    fn output_mut(&mut self) -> Option<&mut Output> {
        let (r, part) = self.selected?;
        let Part::Output(k) = part else { return None };
        self.prog.rungs.get_mut(r)?.outputs.get_mut(k)
    }

    /// Riempie i campi con l'elemento scelto.
    fn fill(&mut self) {
        let (addr, preset) = match self.selected {
            Some((r, Part::Contact(k))) => (
                self.prog.rungs[r]
                    .net
                    .contacts()
                    .get(k)
                    .map(|(_, a)| a.to_string()),
                None,
            ),
            Some((r, Part::Output(k))) => {
                let o = self.prog.rungs[r].outputs[k];
                (Some(o.target().to_string()), o.preset())
            }
            _ => (None, None),
        };
        self.addr_buf = addr.unwrap_or_default();
        self.preset_buf = preset.map(|p| p.to_string()).unwrap_or_default();
    }

    pub fn update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::Example(Example(n)) => self.load(n),
            Msg::Run(v) => self.running = v,
            Msg::Step => {
                self.apply_inputs();
                self.plc.scan(&self.prog, SCAN_MS);
            }
            Msg::Reset => self.restart(),
            Msg::Tick => {
                if !self.running {
                    return Task::none();
                }
                self.apply_inputs();
                self.plc.run(&self.prog, TICK_MS as u32, SCAN_MS);
            }
            Msg::Press(i, v) => {
                if i < INPUTS {
                    self.pressed[i] = v;
                    self.apply_inputs();
                    // Da fermo il PLC non vede il pulsante finché non si fa un passo.
                }
            }
            Msg::Pick(h) => {
                if let Some(hit) = self.hits.get(h) {
                    self.selected = Some((hit.rung, hit.part));
                    self.fill();
                }
            }
            Msg::Select(r) => {
                if r < self.prog.rungs.len() {
                    self.selected = Some((r, Part::Rung));
                    self.fill();
                }
            }
            Msg::ContactKind(Kind(k)) => {
                if let Some(Net::Contact(kind, _)) = self.contact_mut() {
                    *kind = k;
                }
            }
            Msg::Address(s) => {
                let parsed = Addr::parse(&s);
                self.addr_buf = s;
                if let Some(a) = parsed {
                    if let Some(Net::Contact(_, addr)) = self.contact_mut() {
                        *addr = a;
                    } else if let Some(o) = self.output_mut() {
                        let ok = match o {
                            Output::Coil(_) | Output::NegCoil(_) | Output::Set(_) => {
                                matches!(a, Addr::Q(_) | Addr::M(_))
                            }
                            Output::Reset(_) => !matches!(a, Addr::I(_)),
                            Output::Ton(..) | Output::Tof(..) | Output::Tp(..) => {
                                matches!(a, Addr::T(_))
                            }
                            Output::Ctu(..) | Output::Ctd(..) => matches!(a, Addr::C(_)),
                        };
                        if ok {
                            *o = match *o {
                                Output::Coil(_) => Output::Coil(a),
                                Output::NegCoil(_) => Output::NegCoil(a),
                                Output::Set(_) => Output::Set(a),
                                Output::Reset(_) => Output::Reset(a),
                                Output::Ton(_, p) => Output::Ton(a.index() as u8, p),
                                Output::Tof(_, p) => Output::Tof(a.index() as u8, p),
                                Output::Tp(_, p) => Output::Tp(a.index() as u8, p),
                                Output::Ctu(_, p) => Output::Ctu(a.index() as u8, p),
                                Output::Ctd(_, p) => Output::Ctd(a.index() as u8, p),
                            };
                        }
                    }
                }
            }
            Msg::OutputKind(k) => {
                if let Some(o) = self.output_mut() {
                    *o = k.apply(o);
                }
                self.fill();
            }
            Msg::Preset(s) => {
                if let Ok(v) = s.trim().parse::<u32>() {
                    if let Some(o) = self.output_mut() {
                        *o = match *o {
                            Output::Ton(t, _) => Output::Ton(t, v.max(1)),
                            Output::Tof(t, _) => Output::Tof(t, v.max(1)),
                            Output::Tp(t, _) => Output::Tp(t, v.max(1)),
                            Output::Ctu(c, _) => Output::Ctu(c, v),
                            Output::Ctd(c, _) => Output::Ctd(c, v),
                            other => other,
                        };
                    }
                }
                self.preset_buf = s;
            }
            Msg::Comment(s) => {
                if let Some(r) = self.rung_mut() {
                    r.comment = s;
                }
            }
            Msg::AddSeries | Msg::AddParallel => {
                if let Some((r, Part::Contact(k))) = self.selected {
                    let net = &mut self.prog.rungs[r].net;
                    let new = Net::no(Addr::I(0));
                    if matches!(msg, Msg::AddSeries) {
                        net.insert_series(k, new);
                    } else {
                        net.insert_parallel(k, new);
                    }
                    // Il nuovo contatto viene subito dopo quello scelto, in ordine di lettura.
                    self.selected = Some((r, Part::Contact(k + 1)));
                    self.fill();
                }
            }
            Msg::AddOutput => {
                if let Some((r, _)) = self.selected {
                    let outs = &mut self.prog.rungs[r].outputs;
                    outs.push(Output::Coil(Addr::Q(0)));
                    self.selected = Some((r, Part::Output(outs.len() - 1)));
                    self.fill();
                }
            }
            Msg::Remove => match self.selected {
                Some((r, Part::Contact(k))) => {
                    if self.prog.rungs[r].net.remove(k) {
                        self.selected = Some((r, Part::Rung));
                    }
                }
                Some((r, Part::Output(k))) => {
                    let outs = &mut self.prog.rungs[r].outputs;
                    if outs.len() > 1 {
                        outs.remove(k);
                        self.selected = Some((r, Part::Rung));
                    }
                }
                _ => {}
            },
            Msg::AddRung => {
                let at = self
                    .selected
                    .map(|(r, _)| r + 1)
                    .unwrap_or(self.prog.rungs.len());
                self.prog.rungs.insert(
                    at,
                    Rung {
                        comment: "Nuovo segmento".into(),
                        net: Net::no(Addr::I(0)),
                        outputs: vec![Output::Coil(Addr::Q(0))],
                    },
                );
                self.selected = Some((at, Part::Rung));
            }
            Msg::RemoveRung => {
                if let Some((r, _)) = self.selected {
                    if self.prog.rungs.len() > 1 {
                        self.prog.rungs.remove(r);
                        self.selected = None;
                        // Il flusso registrato non corrisponde più ai segmenti.
                        self.plc.flow.clear();
                    }
                }
            }
            Msg::TbTitle(v) => self.tb.title = v,
            Msg::TbAuthor(v) => self.tb.author = v,
            Msg::TbCompany(v) => self.tb.company = v,
            Msg::TbNumber(v) => self.tb.drawing_number = v,
            Msg::TbRevision(v) => self.tb.revision = v,
            Msg::TbDate(v) => self.tb.date = v,
            Msg::ExportPdf => {
                let name = if self.tb.title.trim().is_empty() {
                    "programma-plc".to_string()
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
                let bytes = pdf::pdf(&self.prog, &self.tb);
                self.saved = Some(match std::fs::write(&path, bytes) {
                    Ok(()) => Ok(format!("Programma salvato in {}", path.display())),
                    Err(e) => Err(format!("Impossibile scrivere {}: {e}", path.display())),
                });
            }
        }
        // Dopo una modifica il flusso della scansione precedente può non valere più:
        // si rifà subito una scansione senza far avanzare il tempo.
        if self.plc.flow.len() != self.prog.rungs.len()
            || self
                .plc
                .flow
                .iter()
                .zip(&self.prog.rungs)
                .any(|(f, r)| f.contacts.len() != r.net.count())
        {
            self.apply_inputs();
            self.plc.scan(&self.prog, 0);
        }
        self.refresh();
        Task::none()
    }

    // ---- Viste ----

    pub fn view_left(&self) -> Element<'_, Message> {
        let mut col = Column::new().spacing(theme::SPACE_SM);
        col = col.push(widgets::section("Programma"));
        col = col.push(
            pick_list(
                (0..examples::all().len()).map(Example).collect::<Vec<_>>(),
                Some(Example(self.example)),
                |e| m(Msg::Example(e)),
            )
            .width(Length::Fill)
            .padding([5, 8])
            .text_size(theme::TEXT_SM),
        );
        col = col.push(
            text(self.prog.description.clone())
                .size(theme::TEXT_XS)
                .style(theme::text_secondary),
        );

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Pulsanti e sensori"));
        for a in self.prog.used() {
            let Addr::I(n) = a else { continue };
            let i = n as usize;
            let sym = self.prog.symbol(a);
            let name = sym.map(|s| s.name.clone()).unwrap_or_else(|| a.to_string());
            let momentary = sym.map(|s| s.momentary).unwrap_or(true);
            let nc = sym.map(|s| s.nc).unwrap_or(false);
            let pressed = self.pressed[i];
            let control: Element<'_, Message> = if momentary {
                let face = container(
                    text(if pressed { "Premuto" } else { "Premi" })
                        .size(theme::TEXT_XS)
                        .font(theme::SANS_MEDIUM),
                )
                .padding([3, 10])
                .style(move |th: &iced::Theme| {
                    let t = theme::tokens(th);
                    container::Style::default()
                        .background(if pressed { t.accent_soft } else { t.chrome })
                        .border(
                            iced::border::rounded(theme::RADIUS_MD)
                                .color(t.border_strong)
                                .width(1),
                        )
                });
                mouse_area(face)
                    .on_press(m(Msg::Press(i, true)))
                    .on_release(m(Msg::Press(i, false)))
                    .on_exit(m(Msg::Press(i, false)))
                    .interaction(iced::mouse::Interaction::Pointer)
                    .into()
            } else {
                checkbox(pressed)
                    .label(if nc { "Intervenuto" } else { "Acceso" })
                    .on_toggle(move |v| m(Msg::Press(i, v)))
                    .text_size(theme::TEXT_XS)
                    .into()
            };
            col = col.push(
                row![
                    lamp(self.plc.inputs[i]),
                    text(a.to_string())
                        .size(theme::TEXT_XS)
                        .font(theme::MONO)
                        .style(theme::text_muted)
                        .width(34),
                    column![
                        text(name).size(theme::TEXT_SM),
                        text(if nc { "NC" } else { "NA" })
                            .size(theme::TEXT_XS)
                            .style(theme::text_muted),
                    ]
                    .width(Length::Fill),
                    control,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        col = col.push(space::vertical().height(6));
        col = col.push(widgets::section("Elemento scelto"));
        col = col.push(self.view_editor());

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
                        .on_input(move |s| m(msg(s)))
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

    fn view_editor(&self) -> Element<'_, Message> {
        let small = |label: &'static str, glyph, msg: Option<Msg>| {
            widgets::labeled_button(
                glyph,
                label,
                icons::Tone::Normal,
                msg.map(m),
                theme::secondary,
            )
        };
        let addr_field = |ok: bool| {
            row![
                text("Indirizzo")
                    .size(theme::TEXT_SM)
                    .style(theme::text_secondary)
                    .width(Length::Fill),
                text_input("I0.0", &self.addr_buf)
                    .on_input(|s| m(Msg::Address(s)))
                    .style(theme::input(ok))
                    .padding([4, 8])
                    .size(theme::TEXT_SM)
                    .font(theme::MONO)
                    .width(110),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };
        let ok = Addr::parse(&self.addr_buf).is_some();
        let mut col = Column::new().spacing(theme::SPACE_SM);
        match self.selected {
            None => {
                col = col.push(
                    text("Clic su un contatto, una bobina o il titolo di un segmento per modificarlo.")
                        .size(theme::TEXT_XS)
                        .style(theme::text_muted),
                );
                col = col.push(row![small(
                    "Nuovo segmento",
                    icons::Glyph::New,
                    Some(Msg::AddRung)
                )]);
            }
            Some((r, Part::Contact(k))) => {
                let (kind, a) = self.prog.rungs[r].net.contacts()[k];
                col = col.push(
                    text(format!(
                        "Segmento {}, contatto {}",
                        r + 1,
                        self.prog.name(a)
                    ))
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM),
                );
                col = col.push(
                    pick_list(Contact::ALL.map(Kind), Some(Kind(kind)), |k| {
                        m(Msg::ContactKind(k))
                    })
                    .width(Length::Fill)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
                );
                col = col.push(addr_field(ok));
                col = col.push(
                    row![
                        small("In serie", icons::Glyph::New, Some(Msg::AddSeries)),
                        small("In parallelo", icons::Glyph::Layers, Some(Msg::AddParallel)),
                    ]
                    .spacing(6),
                );
                col = col.push(row![small(
                    "Togli",
                    icons::Glyph::Delete,
                    (self.prog.rungs[r].net.count() > 1).then_some(Msg::Remove)
                ),]);
            }
            Some((r, Part::Output(k))) => {
                let o = self.prog.rungs[r].outputs[k];
                col = col.push(
                    text(format!(
                        "Segmento {}, uscita {}",
                        r + 1,
                        self.prog.name(o.target())
                    ))
                    .size(theme::TEXT_SM)
                    .font(theme::SANS_MEDIUM),
                );
                col = col.push(
                    pick_list(OutKind::ALL, Some(OutKind::of(&o)), |k| {
                        m(Msg::OutputKind(k))
                    })
                    .width(Length::Fill)
                    .padding([4, 8])
                    .text_size(theme::TEXT_SM),
                );
                col = col.push(addr_field(ok));
                if o.is_block() {
                    let timer = matches!(o.target(), Addr::T(_));
                    col = col.push(
                        row![
                            text(if timer { "Tempo PT" } else { "Conteggio PV" })
                                .size(theme::TEXT_SM)
                                .style(theme::text_secondary)
                                .width(Length::Fill),
                            text_input("", &self.preset_buf)
                                .on_input(|s| m(Msg::Preset(s)))
                                .style(theme::input(self.preset_buf.trim().parse::<u32>().is_ok()))
                                .padding([4, 8])
                                .size(theme::TEXT_SM)
                                .font(theme::MONO)
                                .width(80),
                            text(if timer { "ms" } else { "" })
                                .size(theme::TEXT_SM)
                                .style(theme::text_muted)
                                .width(22),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    );
                }
                col = col.push(
                    row![
                        small("Altra uscita", icons::Glyph::New, Some(Msg::AddOutput)),
                        small(
                            "Togli",
                            icons::Glyph::Delete,
                            (self.prog.rungs[r].outputs.len() > 1).then_some(Msg::Remove)
                        ),
                    ]
                    .spacing(6),
                );
            }
            Some((r, Part::Rung)) => {
                col = col.push(
                    text(format!("Segmento {}", r + 1))
                        .size(theme::TEXT_SM)
                        .font(theme::SANS_MEDIUM),
                );
                col = col.push(
                    text_input("Commento", &self.prog.rungs[r].comment)
                        .on_input(|s| m(Msg::Comment(s)))
                        .style(theme::input(true))
                        .padding([4, 8])
                        .size(theme::TEXT_SM),
                );
                col = col.push(
                    row![
                        small("Nuovo sotto", icons::Glyph::New, Some(Msg::AddRung)),
                        small("Altra uscita", icons::Glyph::New, Some(Msg::AddOutput)),
                    ]
                    .spacing(6),
                );
                col = col.push(row![small(
                    "Togli segmento",
                    icons::Glyph::Delete,
                    (self.prog.rungs.len() > 1).then_some(Msg::RemoveRung)
                )]);
            }
        }
        col.into()
    }

    pub fn view_center(&self) -> Element<'_, Message> {
        let run = if self.running {
            widgets::labeled_button(
                icons::Glyph::Close,
                "Ferma",
                icons::Tone::Normal,
                Some(m(Msg::Run(false))),
                theme::secondary,
            )
        } else {
            widgets::labeled_button(
                icons::Glyph::Play,
                "Avvia",
                icons::Tone::OnAccent,
                Some(m(Msg::Run(true))),
                theme::primary,
            )
        };
        let toolbar = row![
            icons::icon(icons::Glyph::Ladder, 16.0, icons::Tone::Accent),
            text("Programma ladder")
                .size(theme::TEXT_MD)
                .font(theme::SANS_SEMIBOLD),
            space::horizontal(),
            text(format!(
                "t = {} s",
                format!("{:.1}", self.plc.time as f64 / 1000.0).replace('.', ",")
            ))
            .size(theme::TEXT_SM)
            .font(theme::MONO)
            .wrapping(iced::widget::text::Wrapping::None),
            run,
            widgets::labeled_button(
                icons::Glyph::ChevronRight,
                "Passo",
                icons::Tone::Normal,
                (!self.running).then(|| m(Msg::Step)),
                theme::ghost,
            ),
            widgets::labeled_button(
                icons::Glyph::Undo,
                "Riavvia",
                icons::Tone::Normal,
                Some(m(Msg::Reset)),
                theme::ghost,
            ),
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
                Some(Message::ShowSheet("plc")),
                theme::ghost,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let body = canvas(sheet::SheetView {
            page: &self.page,
            hotspots: &self.hotspots,
            selected: None,
            on_select: |i| m(Msg::Pick(i)),
        })
        .width(Length::Fill)
        .height(Length::Fill);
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
        let mut col = Column::new()
            .spacing(theme::SPACE_MD)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 16.0,
                left: 14.0,
            });
        let mut k = column![title("Uscite".into())].spacing(6);
        for a in self.prog.used() {
            if !matches!(a, Addr::Q(_)) {
                continue;
            }
            k = k.push(
                row![
                    lamp(self.plc.get(a)),
                    text(a.to_string())
                        .size(theme::TEXT_XS)
                        .font(theme::MONO)
                        .style(theme::text_muted)
                        .width(34),
                    text(self.prog.name(a)).size(theme::TEXT_SM),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        col = col.push(card(k));

        let blocks: Vec<Addr> = self
            .prog
            .used()
            .into_iter()
            .filter(|a| matches!(a, Addr::T(_) | Addr::C(_) | Addr::M(_)))
            .collect();
        if !blocks.is_empty() {
            let mut k = column![title("Merker, tempi e conteggi".into())].spacing(6);
            for a in blocks {
                let (value, frac) = match a {
                    Addr::T(n) => {
                        let t = self.plc.timers[n as usize];
                        (
                            format!("{} / {}", draw::time(t.et), draw::time(t.pt)),
                            if t.pt > 0 {
                                t.et as f32 / t.pt as f32
                            } else {
                                0.0
                            },
                        )
                    }
                    Addr::C(n) => {
                        let c = self.plc.counters[n as usize];
                        (
                            format!("{} / {}", c.cv, c.pv),
                            if c.pv > 0 {
                                c.cv as f32 / c.pv as f32
                            } else {
                                0.0
                            },
                        )
                    }
                    _ => (String::new(), 0.0),
                };
                let mut line = row![
                    lamp(self.plc.get(a)),
                    text(a.to_string())
                        .size(theme::TEXT_XS)
                        .font(theme::MONO)
                        .style(theme::text_muted)
                        .width(34),
                    text(self.prog.name(a))
                        .size(theme::TEXT_SM)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if !value.is_empty() {
                    line = line.push(text(value).size(theme::TEXT_XS).font(theme::MONO));
                }
                k = k.push(line);
                if matches!(a, Addr::T(_) | Addr::C(_)) {
                    k = k.push(bar(frac.clamp(0.0, 1.0)));
                }
            }
            col = col.push(card(k));
        }

        let mut k = column![title("Ciclo di scansione".into())].spacing(6);
        k = k.push(kv(
            "Stato",
            if self.running {
                "RUN".into()
            } else {
                "STOP".into()
            },
        ));
        k = k.push(kv("Tempo di scansione", format!("{SCAN_MS} ms")));
        k = k.push(kv("Scansioni", format!("{}", self.plc.scans)));
        k = k.push(
            text(
                "Ogni scansione legge gli ingressi, esegue i segmenti dall'alto in basso e poi \
                 scrive le uscite. In verde i contatti chiusi e i fili sotto tensione.",
            )
            .size(theme::TEXT_XS)
            .style(theme::text_muted),
        );
        col = col.push(card(k));

        let doubles = self.prog.double_coils();
        if !doubles.is_empty() {
            let names: Vec<String> = doubles.iter().map(|a| a.to_string()).collect();
            col = col.push(card(
                text(format!(
                    "Bobina scritta in più segmenti: {}. Vale l'ultimo segmento, gli altri sono \
                     inutili: usa Set e Reset o un merker.",
                    names.join(", ")
                ))
                .size(theme::TEXT_SM)
                .style(theme::text_danger),
            ));
        }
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
        thin(scrollable(col)).into()
    }
}

/// La spia di un bit: verde se vale 1.
fn lamp<'a>(on: bool) -> Element<'a, Message> {
    container(space().width(10).height(10))
        .style(move |th: &iced::Theme| {
            let t = theme::tokens(th);
            container::Style::default()
                .background(if on { t.success } else { t.chrome })
                .border(iced::border::rounded(5).color(t.border_strong).width(1))
        })
        .into()
}

/// Una barra di avanzamento sottile.
fn bar<'a>(frac: f32) -> Element<'a, Message> {
    let full = (frac * 1000.0).round() as u16;
    let rest = 1000 - full.min(1000);
    let mut r = row![].height(4);
    if full > 0 {
        r = r.push(
            container(space().height(4))
                .width(Length::FillPortion(full))
                .style(|th: &iced::Theme| {
                    container::Style::default()
                        .background(theme::tokens(th).accent)
                        .border(iced::border::rounded(2))
                }),
        );
    }
    if rest > 0 {
        r = r.push(
            container(space().height(4))
                .width(Length::FillPortion(rest))
                .style(|th: &iced::Theme| {
                    container::Style::default()
                        .background(theme::tokens(th).chrome)
                        .border(iced::border::rounded(2))
                }),
        );
    }
    r.into()
}
