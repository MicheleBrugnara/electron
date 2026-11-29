//! Il ciclo di scansione: legge gli ingressi, esegue i segmenti dall'alto in basso con
//! l'immagine aggiornata segmento per segmento, aggiorna temporizzatori e contatori e
//! scrive le uscite. Ogni scansione registra dove passa la corrente, per colorare lo
//! schema.

use crate::addr::{Addr, COUNTERS, INPUTS, MARKERS, OUTPUTS, TIMERS};
use crate::ladder::{Contact, Net, Output, Program};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Timer {
    /// Tempo trascorso, ms.
    pub et: u32,
    pub pt: u32,
    pub q: bool,
    running: bool,
    last_in: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Counter {
    pub cv: u32,
    pub pv: u32,
    pub q: bool,
    down: bool,
    loaded: bool,
    last_in: bool,
}

/// L'immagine di processo: tutti i bit leggibili dai contatti.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Image {
    pub i: [bool; INPUTS],
    pub q: [bool; OUTPUTS],
    pub m: [bool; MARKERS],
    pub t: [bool; TIMERS],
    pub c: [bool; COUNTERS],
}

impl Image {
    pub fn get(&self, a: Addr) -> bool {
        let k = a.index();
        match a {
            Addr::I(_) => self.i[k],
            Addr::Q(_) => self.q[k],
            Addr::M(_) => self.m[k],
            Addr::T(_) => self.t[k],
            Addr::C(_) => self.c[k],
        }
    }

    fn set(&mut self, a: Addr, v: bool) {
        let k = a.index();
        match a {
            Addr::I(_) => self.i[k] = v,
            Addr::Q(_) => self.q[k] = v,
            Addr::M(_) => self.m[k] = v,
            Addr::T(_) => self.t[k] = v,
            Addr::C(_) => self.c[k] = v,
        }
    }
}

/// Lo stato di un contatto nell'ultima scansione.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ContactFlow {
    /// La corrente arriva al contatto.
    pub fed: bool,
    /// Il contatto è chiuso.
    pub closed: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RungFlow {
    pub contacts: Vec<ContactFlow>,
    /// La corrente arriva alle uscite.
    pub power: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plc {
    /// Gli ingressi come li imposta l'utente (i morsetti del PLC).
    pub inputs: [bool; INPUTS],
    pub image: Image,
    last: Image,
    pub timers: [Timer; TIMERS],
    pub counters: [Counter; COUNTERS],
    /// Tempo simulato dall'avvio, ms.
    pub time: u64,
    pub scans: u64,
    pub flow: Vec<RungFlow>,
}

impl Default for Plc {
    fn default() -> Self {
        Plc {
            inputs: [false; INPUTS],
            image: Image::default(),
            last: Image::default(),
            timers: [Timer::default(); TIMERS],
            counters: [Counter::default(); COUNTERS],
            time: 0,
            scans: 0,
            flow: Vec::new(),
        }
    }
}

fn eval(net: &Net, fed: bool, img: &Image, last: &Image, out: &mut Vec<ContactFlow>) -> bool {
    match net {
        Net::Contact(kind, a) => {
            let now = img.get(*a);
            let before = last.get(*a);
            let closed = match kind {
                Contact::No => now,
                Contact::Nc => !now,
                Contact::Rising => now && !before,
                Contact::Falling => !now && before,
            };
            out.push(ContactFlow { fed, closed });
            fed && closed
        }
        Net::Series(v) => v.iter().fold(fed, |p, n| eval(n, p, img, last, out)),
        Net::Parallel(v) => {
            // Tutti i rami vanno valutati (per il flusso), senza fermarsi al primo chiuso.
            let mut any = false;
            for n in v {
                any |= eval(n, fed, img, last, out);
            }
            any
        }
    }
}

impl Plc {
    pub fn new() -> Self {
        Self::default()
    }

    /// Un PLC con gli ingressi a riposo per il programma.
    pub fn for_program(p: &Program) -> Self {
        Plc {
            inputs: p.rest_inputs(),
            ..Self::default()
        }
    }

    /// Un ciclo di scansione di `dt` ms.
    pub fn scan(&mut self, prog: &Program, dt: u32) {
        self.image.i = self.inputs;
        let mut flows = Vec::with_capacity(prog.rungs.len());
        for r in &prog.rungs {
            let mut contacts = Vec::new();
            let p = eval(&r.net, true, &self.image, &self.last, &mut contacts);
            for o in &r.outputs {
                self.output(o, p, dt);
            }
            flows.push(RungFlow { contacts, power: p });
        }
        // I temporizzatori non comandati in questa scansione restano fermi.
        self.last = self.image.clone();
        self.flow = flows;
        self.time += dt as u64;
        self.scans += 1;
    }

    /// Fa girare il PLC per `ms` con scansioni da `dt`.
    pub fn run(&mut self, prog: &Program, ms: u32, dt: u32) {
        let dt = dt.max(1);
        let mut left = ms;
        while left > 0 {
            let step = left.min(dt);
            self.scan(prog, step);
            left -= step;
        }
    }

    fn output(&mut self, o: &Output, p: bool, dt: u32) {
        match *o {
            Output::Coil(a) => self.image.set(a, p),
            Output::NegCoil(a) => self.image.set(a, !p),
            Output::Set(a) => {
                if p {
                    self.image.set(a, true)
                }
            }
            Output::Reset(a) => {
                if p {
                    match a {
                        Addr::T(t) => {
                            let tm = &mut self.timers[t as usize];
                            tm.et = 0;
                            tm.q = false;
                            tm.running = false;
                            self.image.t[t as usize] = false;
                        }
                        Addr::C(c) => {
                            let k = &mut self.counters[c as usize];
                            k.cv = if k.down { k.pv } else { 0 };
                            k.q = k.down && k.pv == 0;
                            self.image.c[c as usize] = k.q;
                        }
                        _ => self.image.set(a, false),
                    }
                }
            }
            Output::Ton(t, pt) => {
                let tm = &mut self.timers[t as usize];
                tm.pt = pt;
                if p {
                    tm.et = (tm.et + dt).min(pt);
                } else {
                    tm.et = 0;
                }
                tm.q = p && tm.et >= pt;
                tm.last_in = p;
                self.image.t[t as usize] = tm.q;
            }
            Output::Tof(t, pt) => {
                let tm = &mut self.timers[t as usize];
                tm.pt = pt;
                if p {
                    tm.q = true;
                    tm.et = 0;
                } else if tm.q {
                    tm.et = (tm.et + dt).min(pt);
                    if tm.et >= pt {
                        tm.q = false;
                    }
                }
                tm.last_in = p;
                self.image.t[t as usize] = tm.q;
            }
            Output::Tp(t, pt) => {
                let tm = &mut self.timers[t as usize];
                tm.pt = pt;
                if p && !tm.last_in && !tm.running {
                    tm.running = true;
                    tm.et = 0;
                }
                if tm.running {
                    tm.et = (tm.et + dt).min(pt);
                    if tm.et >= pt {
                        tm.running = false;
                    }
                } else if !p {
                    tm.et = 0;
                }
                tm.q = tm.running;
                tm.last_in = p;
                self.image.t[t as usize] = tm.q;
            }
            Output::Ctu(c, pv) | Output::Ctd(c, pv) => {
                let down = matches!(o, Output::Ctd(..));
                let k = &mut self.counters[c as usize];
                k.pv = pv;
                k.down = down;
                if down && !k.loaded {
                    k.cv = pv;
                }
                k.loaded = true;
                if p && !k.last_in {
                    if down {
                        k.cv = k.cv.saturating_sub(1);
                    } else {
                        k.cv = k.cv.saturating_add(1);
                    }
                }
                k.q = if down { k.cv == 0 } else { k.cv >= pv };
                k.last_in = p;
                self.image.c[c as usize] = k.q;
            }
        }
    }

    /// Lo stato di un bit, per la tabella delle variabili.
    pub fn get(&self, a: Addr) -> bool {
        match a {
            Addr::I(n) => self.inputs[n as usize],
            _ => self.image.get(a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples;
    use crate::ladder::Rung;

    fn prog(rungs: Vec<Rung>) -> Program {
        Program {
            name: String::new(),
            description: String::new(),
            symbols: Vec::new(),
            rungs,
        }
    }

    #[test]
    fn self_holding_start_stop() {
        let p = examples::all().remove(0);
        let mut plc = Plc::for_program(&p);
        plc.run(&p, 50, 10);
        assert!(!plc.image.q[0]);
        plc.inputs[1] = true; // marcia
        plc.run(&p, 50, 10);
        plc.inputs[1] = false;
        plc.run(&p, 50, 10);
        assert!(plc.image.q[0], "il motore resta acceso per l'autoritenuta");
        plc.inputs[0] = false; // arresto: il contatto NC si apre
        plc.run(&p, 20, 10);
        assert!(!plc.image.q[0]);
    }

    #[test]
    fn ton_waits() {
        let p = prog(vec![Rung {
            comment: String::new(),
            net: Net::no(Addr::I(0)),
            outputs: vec![Output::Ton(0, 1000)],
        }]);
        let mut plc = Plc::new();
        plc.inputs[0] = true;
        plc.run(&p, 990, 10);
        assert!(!plc.image.t[0]);
        plc.run(&p, 10, 10);
        assert!(plc.image.t[0]);
        plc.inputs[0] = false;
        plc.run(&p, 10, 10);
        assert!(!plc.image.t[0]);
    }

    #[test]
    fn tof_and_tp() {
        let p = prog(vec![Rung {
            comment: String::new(),
            net: Net::no(Addr::I(0)),
            outputs: vec![Output::Tof(0, 500), Output::Tp(1, 300)],
        }]);
        let mut plc = Plc::new();
        plc.inputs[0] = true;
        plc.run(&p, 100, 10);
        assert!(plc.image.t[0] && plc.image.t[1]);
        plc.inputs[0] = false;
        plc.run(&p, 250, 10);
        assert!(plc.image.t[0], "TOF ancora a 1");
        assert!(!plc.image.t[1], "TP finito dopo 300 ms");
        plc.run(&p, 260, 10);
        assert!(!plc.image.t[0]);
    }

    #[test]
    fn counter_counts_edges() {
        let p = prog(vec![
            Rung {
                comment: String::new(),
                net: Net::no(Addr::I(0)),
                outputs: vec![Output::Ctu(0, 3)],
            },
            Rung {
                comment: String::new(),
                net: Net::no(Addr::I(1)),
                outputs: vec![Output::Reset(Addr::C(0))],
            },
        ]);
        let mut plc = Plc::new();
        for _ in 0..3 {
            plc.inputs[0] = true;
            plc.run(&p, 30, 10);
            plc.inputs[0] = false;
            plc.run(&p, 30, 10);
        }
        assert_eq!(plc.counters[0].cv, 3);
        assert!(plc.image.c[0]);
        plc.inputs[1] = true;
        plc.run(&p, 10, 10);
        assert_eq!(plc.counters[0].cv, 0);
        assert!(!plc.image.c[0]);
    }

    #[test]
    fn rising_edge_lasts_one_scan() {
        let p = prog(vec![Rung {
            comment: String::new(),
            net: Net::Contact(Contact::Rising, Addr::I(0)),
            outputs: vec![Output::Coil(Addr::M(0))],
        }]);
        let mut plc = Plc::new();
        plc.inputs[0] = true;
        plc.scan(&p, 10);
        assert!(plc.image.m[0]);
        plc.scan(&p, 10);
        assert!(!plc.image.m[0]);
    }

    #[test]
    fn examples_run() {
        for p in examples::all() {
            let mut plc = Plc::for_program(&p);
            plc.run(&p, 1000, 10);
            assert_eq!(plc.flow.len(), p.rungs.len());
            for (r, f) in p.rungs.iter().zip(&plc.flow) {
                assert_eq!(r.net.count(), f.contacts.len());
            }
            assert!(p.double_coils().is_empty(), "{}", p.name);
        }
    }
}
