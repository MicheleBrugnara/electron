//! Il programma a contatti: segmenti (rung) fatti di contatti in serie e in parallelo che
//! comandano bobine, temporizzatori e contatori.

use crate::addr::Addr;

/// I contatti della norma IEC 61131-3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contact {
    /// Normalmente aperto: chiuso quando il bit vale 1.
    No,
    /// Normalmente chiuso: chiuso quando il bit vale 0.
    Nc,
    /// Fronte di salita: chiuso per una sola scansione quando il bit passa da 0 a 1.
    Rising,
    /// Fronte di discesa.
    Falling,
}

impl Contact {
    pub const ALL: [Contact; 4] = [Contact::No, Contact::Nc, Contact::Rising, Contact::Falling];

    pub fn label(&self) -> &'static str {
        match self {
            Contact::No => "NA (normalmente aperto)",
            Contact::Nc => "NC (normalmente chiuso)",
            Contact::Rising => "Fronte di salita P",
            Contact::Falling => "Fronte di discesa N",
        }
    }
}

/// La rete di contatti a sinistra delle uscite.
#[derive(Debug, Clone, PartialEq)]
pub enum Net {
    Contact(Contact, Addr),
    Series(Vec<Net>),
    Parallel(Vec<Net>),
}

impl Net {
    pub fn no(a: Addr) -> Net {
        Net::Contact(Contact::No, a)
    }
    pub fn nc(a: Addr) -> Net {
        Net::Contact(Contact::Nc, a)
    }

    /// I contatti in ordine di lettura (da sinistra a destra, dall'alto in basso).
    pub fn contacts(&self) -> Vec<(Contact, Addr)> {
        let mut out = Vec::new();
        self.walk(&mut |c, a| out.push((c, a)));
        out
    }

    fn walk(&self, f: &mut impl FnMut(Contact, Addr)) {
        match self {
            Net::Contact(c, a) => f(*c, *a),
            Net::Series(v) | Net::Parallel(v) => v.iter().for_each(|n| n.walk(f)),
        }
    }

    pub fn count(&self) -> usize {
        match self {
            Net::Contact(..) => 1,
            Net::Series(v) | Net::Parallel(v) => v.iter().map(Net::count).sum(),
        }
    }

    /// Il contatto numero `k` in ordine di lettura.
    pub fn get_mut(&mut self, k: usize) -> Option<&mut Net> {
        fn go<'a>(n: &'a mut Net, k: &mut usize) -> Option<&'a mut Net> {
            match n {
                Net::Contact(..) => {
                    if *k == 0 {
                        Some(n)
                    } else {
                        *k -= 1;
                        None
                    }
                }
                Net::Series(v) | Net::Parallel(v) => {
                    for c in v.iter_mut() {
                        if let Some(r) = go(c, k) {
                            return Some(r);
                        }
                    }
                    None
                }
            }
        }
        let mut k = k;
        go(self, &mut k)
    }

    /// Mette un nuovo contatto in serie dopo il contatto `k`.
    pub fn insert_series(&mut self, k: usize, new: Net) {
        if let Some(n) = self.get_mut(k) {
            let old = std::mem::replace(n, Net::Series(Vec::new()));
            *n = Net::Series(vec![old, new]);
        }
        self.normalize();
    }

    /// Mette un nuovo contatto in parallelo al contatto `k`.
    pub fn insert_parallel(&mut self, k: usize, new: Net) {
        if let Some(n) = self.get_mut(k) {
            let old = std::mem::replace(n, Net::Series(Vec::new()));
            *n = Net::Parallel(vec![old, new]);
        }
        self.normalize();
    }

    /// Toglie il contatto `k`; l'ultimo contatto di un segmento non si toglie.
    pub fn remove(&mut self, k: usize) -> bool {
        if self.count() <= 1 {
            return false;
        }
        fn go(n: &mut Net, k: &mut usize) -> bool {
            if let Net::Series(v) | Net::Parallel(v) = n {
                let mut i = 0;
                while i < v.len() {
                    if let Net::Contact(..) = v[i] {
                        if *k == 0 {
                            v.remove(i);
                            return true;
                        }
                        *k -= 1;
                    } else if go(&mut v[i], k) {
                        return true;
                    }
                    i += 1;
                }
            }
            false
        }
        let mut k = k;
        let done = go(self, &mut k);
        self.normalize();
        done
    }

    /// Toglie i gruppi vuoti o con un solo elemento e appiattisce serie in serie e
    /// paralleli in parallelo.
    pub fn normalize(&mut self) {
        let series = matches!(self, Net::Series(_));
        let v = match self {
            Net::Contact(..) => return,
            Net::Series(v) | Net::Parallel(v) => v,
        };
        let mut flat = Vec::new();
        for mut c in std::mem::take(v) {
            c.normalize();
            match c {
                Net::Series(inner) | Net::Parallel(inner) if inner.is_empty() => {}
                Net::Series(inner) if series => flat.extend(inner),
                Net::Parallel(inner) if !series => flat.extend(inner),
                other => flat.push(other),
            }
        }
        *v = flat;
        if v.len() == 1 {
            let only = v.pop().unwrap();
            *self = only;
        }
    }
}

/// Le uscite di un segmento, a destra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Output {
    /// Bobina: il bit segue il segmento.
    Coil(Addr),
    /// Bobina negata.
    NegCoil(Addr),
    /// Set: il bit va a 1 e ci resta.
    Set(Addr),
    /// Reset: il bit (o il temporizzatore, o il contatore) torna a 0.
    Reset(Addr),
    /// Temporizzatore con ritardo all'eccitazione: Q va a 1 dopo `ms` di ingresso a 1.
    Ton(u8, u32),
    /// Temporizzatore con ritardo alla diseccitazione: Q resta a 1 per `ms` dopo che
    /// l'ingresso torna a 0.
    Tof(u8, u32),
    /// Impulso: Q a 1 per `ms` dal fronte di salita dell'ingresso.
    Tp(u8, u32),
    /// Contatore in avanti: conta i fronti di salita, Q a 1 quando arriva a `pv`.
    Ctu(u8, u32),
    /// Contatore all'indietro: parte da `pv`, Q a 1 quando arriva a 0.
    Ctd(u8, u32),
}

impl Output {
    pub fn label(&self) -> &'static str {
        match self {
            Output::Coil(_) => "Bobina",
            Output::NegCoil(_) => "Bobina negata",
            Output::Set(_) => "Set",
            Output::Reset(_) => "Reset",
            Output::Ton(..) => "TON ritardo all'eccitazione",
            Output::Tof(..) => "TOF ritardo alla diseccitazione",
            Output::Tp(..) => "TP impulso",
            Output::Ctu(..) => "CTU contatore avanti",
            Output::Ctd(..) => "CTD contatore indietro",
        }
    }

    /// L'indirizzo comandato.
    pub fn target(&self) -> Addr {
        match *self {
            Output::Coil(a) | Output::NegCoil(a) | Output::Set(a) | Output::Reset(a) => a,
            Output::Ton(t, _) | Output::Tof(t, _) | Output::Tp(t, _) => Addr::T(t),
            Output::Ctu(c, _) | Output::Ctd(c, _) => Addr::C(c),
        }
    }

    /// Preset in ms per i temporizzatori, conteggio per i contatori.
    pub fn preset(&self) -> Option<u32> {
        match *self {
            Output::Ton(_, p)
            | Output::Tof(_, p)
            | Output::Tp(_, p)
            | Output::Ctu(_, p)
            | Output::Ctd(_, p) => Some(p),
            _ => None,
        }
    }

    pub fn is_block(&self) -> bool {
        self.preset().is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rung {
    /// Il commento sopra il segmento.
    pub comment: String,
    pub net: Net,
    pub outputs: Vec<Output>,
}

/// Un simbolo: il nome di un indirizzo nella tabella delle variabili.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub addr: Addr,
    pub name: String,
    pub comment: String,
    /// Per gli ingressi: pulsante (torna a riposo da solo) o selettore (resta).
    pub momentary: bool,
    /// Per gli ingressi: contatto normalmente chiuso, come i pulsanti di arresto, i
    /// termici e i finecorsa di sicurezza: a riposo il morsetto vale 1.
    pub nc: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub name: String,
    pub description: String,
    pub symbols: Vec<Symbol>,
    pub rungs: Vec<Rung>,
}

impl Program {
    pub fn symbol(&self, a: Addr) -> Option<&Symbol> {
        self.symbols.iter().find(|s| s.addr == a)
    }

    /// Il nome di un indirizzo, o l'indirizzo stesso.
    pub fn name(&self, a: Addr) -> String {
        self.symbol(a)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| a.to_string())
    }

    /// I morsetti di ingresso a riposo: 1 per i contatti normalmente chiusi.
    pub fn rest_inputs(&self) -> [bool; crate::addr::INPUTS] {
        let mut v = [false; crate::addr::INPUTS];
        for s in &self.symbols {
            if let Addr::I(n) = s.addr {
                v[n as usize] = s.nc;
            }
        }
        v
    }

    /// Gli indirizzi usati, in ordine.
    pub fn used(&self) -> Vec<Addr> {
        let mut v: Vec<Addr> = self.symbols.iter().map(|s| s.addr).collect();
        for r in &self.rungs {
            v.extend(r.net.contacts().into_iter().map(|(_, a)| a));
            v.extend(r.outputs.iter().map(Output::target));
        }
        v.sort();
        v.dedup();
        v
    }

    /// Le bobine scritte in più di un segmento: un errore classico (vince l'ultima).
    pub fn double_coils(&self) -> Vec<Addr> {
        let mut seen = Vec::new();
        let mut twice = Vec::new();
        for r in &self.rungs {
            for o in &r.outputs {
                if let Output::Coil(a) | Output::NegCoil(a) = o {
                    if seen.contains(a) {
                        if !twice.contains(a) {
                            twice.push(*a);
                        }
                    } else {
                        seen.push(*a);
                    }
                }
            }
        }
        twice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_the_net() {
        let mut n = Net::no(Addr::I(0));
        n.insert_series(0, Net::nc(Addr::I(1)));
        assert_eq!(n.count(), 2);
        n.insert_parallel(0, Net::no(Addr::Q(0)));
        assert_eq!(
            n,
            Net::Series(vec![
                Net::Parallel(vec![Net::no(Addr::I(0)), Net::no(Addr::Q(0))]),
                Net::nc(Addr::I(1)),
            ])
        );
        assert!(n.remove(1));
        assert_eq!(
            n,
            Net::Series(vec![Net::no(Addr::I(0)), Net::nc(Addr::I(1))])
        );
        assert!(n.remove(0));
        assert!(!n.remove(0));
        assert_eq!(n, Net::nc(Addr::I(1)));
    }
}
