//! Cronologia delle modifiche, per annulla e ripeti.
//!
//! Conserva copie intere dello schema: gli schemi sono piccoli, e così ogni modifica è
//! annullabile senza che ogni comando debba sapere come disfarsi.

use electron_core::{ComponentId, Schematic};

/// Numero massimo di passi annullabili.
const LIMIT: usize = 200;

/// Modifiche che si fondono in un solo passo se arrivano una dopo l'altra, come i tasti
/// premuti mentre si scrive il valore di un parametro.
pub type MergeKey = (ComponentId, usize);

pub struct History {
    undo: Vec<Schematic>,
    redo: Vec<Schematic>,
    /// Lo schema dopo l'ultima modifica registrata.
    committed: Schematic,
    last_key: Option<MergeKey>,
}

impl History {
    pub fn new(schematic: &Schematic) -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            committed: schematic.clone(),
            last_key: None,
        }
    }

    /// Registra lo stato attuale dello schema, se è cambiato. Con la stessa `key` della
    /// modifica precedente i due passi diventano uno solo.
    pub fn commit(&mut self, current: &Schematic, key: Option<MergeKey>) {
        if *current == self.committed {
            return;
        }
        let merge = key.is_some() && key == self.last_key;
        let previous = std::mem::replace(&mut self.committed, current.clone());
        if !merge {
            self.undo.push(previous);
            if self.undo.len() > LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_key = key;
    }

    /// Lo schema prima dell'ultima modifica, se c'è.
    pub fn undo(&mut self) -> Option<Schematic> {
        let previous = self.undo.pop()?;
        self.redo
            .push(std::mem::replace(&mut self.committed, previous.clone()));
        self.last_key = None;
        Some(previous)
    }

    /// Lo schema dopo la modifica appena annullata, se c'è.
    pub fn redo(&mut self) -> Option<Schematic> {
        let next = self.redo.pop()?;
        self.undo
            .push(std::mem::replace(&mut self.committed, next.clone()));
        self.last_key = None;
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use electron_core::{ComponentKind, Point, Rotation};

    fn with_resistor(s: &Schematic, ohm: f64) -> Schematic {
        let mut s = s.clone();
        s.add(
            ComponentKind::Resistor { resistance: ohm },
            Point::new(0, 0),
            Rotation::R0,
        );
        s
    }

    #[test]
    fn annulla_e_ripeti() {
        let empty = Schematic::new();
        let mut h = History::new(&empty);
        let one = with_resistor(&empty, 1e3);
        h.commit(&one, None);
        let two = with_resistor(&one, 2e3);
        h.commit(&two, None);
        assert_eq!(h.undo(), Some(one.clone()));
        assert_eq!(h.undo(), Some(empty.clone()));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), Some(one.clone()));
        // Una modifica nuova cancella i passi da ripetere.
        let other = with_resistor(&one, 5e3);
        h.commit(&other, None);
        assert!(!h.can_redo());
        assert_eq!(h.undo(), Some(one));
    }

    #[test]
    fn i_tasti_dello_stesso_campo_sono_un_passo() {
        let start = with_resistor(&Schematic::new(), 1e3);
        let id = start.components[0].id;
        let mut h = History::new(&start);
        let mut s = start.clone();
        for v in [4.0, 47.0, 470.0, 4700.0] {
            s.components[0].kind = ComponentKind::Resistor { resistance: v };
            h.commit(&s, Some((id, 0)));
        }
        assert_eq!(h.undo(), Some(start));
        assert!(!h.can_undo());
    }

    #[test]
    fn nessun_passo_se_non_cambia_niente() {
        let s = Schematic::new();
        let mut h = History::new(&s);
        h.commit(&s, None);
        assert!(!h.can_undo());
    }
}
