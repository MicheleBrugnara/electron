//! I dati del cartiglio, salvati con lo schema e usati nei PDF (schemi, impianti, PLC).

use serde::{Deserialize, Serialize};

/// Il formato del foglio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Paper {
    #[default]
    A4,
    A3,
    A2,
}

impl Paper {
    pub const ALL: [Paper; 3] = [Paper::A4, Paper::A3, Paper::A2];

    /// Lato corto e lato lungo, in millimetri.
    pub fn size_mm(self) -> (f32, f32) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A2 => (420.0, 594.0),
        }
    }
}

impl std::fmt::Display for Paper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
        })
    }
}

/// Orientamento del foglio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Orientation {
    /// Orizzontale, il più comune per gli schemi.
    #[default]
    Landscape,
    Portrait,
}

impl std::fmt::Display for Orientation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Orientation::Landscape => "Orizzontale",
            Orientation::Portrait => "Verticale",
        })
    }
}

/// I campi del cartiglio (ISO 7200). I campi vuoti restano vuoti nel disegno.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TitleBlock {
    /// Titolo del disegno, per esempio "Alimentatore 5 V".
    pub title: String,
    /// Sottotitolo o descrizione breve.
    pub subtitle: String,
    /// Ente, azienda o scuola.
    pub company: String,
    /// Chi ha disegnato.
    pub author: String,
    /// Chi ha controllato o approvato.
    pub checked_by: String,
    /// Numero (codice) del disegno.
    pub drawing_number: String,
    /// Revisione, per esempio "A" o "01".
    pub revision: String,
    /// Data di emissione, scritta come si vuole (per esempio 29/11/2026).
    pub date: String,
    /// Note libere del progetto, usate nella documentazione.
    pub notes: String,
    pub paper: Paper,
    pub orientation: Orientation,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_cartiglio_parziale_si_legge_con_i_valori_predefiniti() {
        let t: TitleBlock = ron::from_str("(title: \"Prova\", paper: A3)").unwrap();
        assert_eq!(t.title, "Prova");
        assert_eq!(t.paper, Paper::A3);
        assert_eq!(t.orientation, Orientation::Landscape);
        assert!(t.author.is_empty());
    }
}
