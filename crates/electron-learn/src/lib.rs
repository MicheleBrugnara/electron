//! # electron-learn
//!
//! Le schede di teoria di ElectrON, scritte in Markdown e incluse nel programma.

/// Una scheda di teoria.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sheet {
    /// Identificatore stabile, usato dall'interfaccia.
    pub id: &'static str,
    pub title: &'static str,
    /// Testo in Markdown.
    pub body: &'static str,
}

/// Tutte le schede disponibili.
pub const SHEETS: &[Sheet] = &[
    Sheet {
        id: "resistore",
        title: "Resistore",
        body: include_str!("../schede/resistore.md"),
    },
    Sheet {
        id: "condensatore",
        title: "Condensatore",
        body: include_str!("../schede/condensatore.md"),
    },
    Sheet {
        id: "induttore",
        title: "Induttore",
        body: include_str!("../schede/induttore.md"),
    },
    Sheet {
        id: "diodo",
        title: "Diodo",
        body: include_str!("../schede/diodo.md"),
    },
    Sheet {
        id: "transistor",
        title: "Transistor bipolare",
        body: include_str!("../schede/transistor.md"),
    },
    Sheet {
        id: "mosfet",
        title: "MOSFET",
        body: include_str!("../schede/mosfet.md"),
    },
    Sheet {
        id: "opamp",
        title: "Amplificatore operazionale",
        body: include_str!("../schede/opamp.md"),
    },
    Sheet {
        id: "generatori",
        title: "Generatori e massa",
        body: include_str!("../schede/generatori.md"),
    },
];

/// Cerca una scheda per identificatore.
pub fn sheet(id: &str) -> Option<&'static Sheet> {
    SHEETS.iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ogni_scheda_ha_un_titolo() {
        for s in super::SHEETS {
            assert!(s.body.starts_with("# "), "{} senza titolo", s.id);
        }
    }
}
