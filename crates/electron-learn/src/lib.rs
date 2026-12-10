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
        id: "comandi",
        title: "Interruttori, potenziometri, lampadine e batterie",
        body: include_str!("../schede/comandi.md"),
    },
    Sheet {
        id: "multimetro",
        title: "Amperometro e voltmetro",
        body: include_str!("../schede/multimetro.md"),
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
        id: "zener",
        title: "Diodo Zener",
        body: include_str!("../schede/zener.md"),
    },
    Sheet {
        id: "darlington",
        title: "Coppia Darlington",
        body: include_str!("../schede/darlington.md"),
    },
    Sheet {
        id: "regolatore",
        title: "Regolatori di tensione",
        body: include_str!("../schede/regolatore.md"),
    },
    Sheet {
        id: "gpio",
        title: "Pin d'uscita di un microcontrollore",
        body: include_str!("../schede/gpio.md"),
    },
    Sheet {
        id: "driver",
        title: "Driver di gate",
        body: include_str!("../schede/driver.md"),
    },
    Sheet {
        id: "modello-ldo",
        title: "Modello: alimentazione 5 V → 3,3 V",
        body: include_str!("../schede/modello-ldo.md"),
    },
    Sheet {
        id: "modello-led-gpio",
        title: "Modello: LED su un GPIO",
        body: include_str!("../schede/modello-led-gpio.md"),
    },
    Sheet {
        id: "modello-low-side",
        title: "Modello: MOSFET low-side",
        body: include_str!("../schede/modello-low-side.md"),
    },
    Sheet {
        id: "modello-rele",
        title: "Modello: relè con transistor",
        body: include_str!("../schede/modello-rele.md"),
    },
    Sheet {
        id: "modello-livelli",
        title: "Modello: adattamento di livello",
        body: include_str!("../schede/modello-livelli.md"),
    },
    Sheet {
        id: "modello-zener",
        title: "Modello: protezione con Zener",
        body: include_str!("../schede/modello-zener.md"),
    },
    Sheet {
        id: "modello-gate-driver",
        title: "Modello: driver di gate",
        body: include_str!("../schede/modello-gate-driver.md"),
    },
    Sheet {
        id: "generatori",
        title: "Generatori e massa",
        body: include_str!("../schede/generatori.md"),
    },
    Sheet {
        id: "bode",
        title: "Diagramma di Bode",
        body: include_str!("../schede/bode.md"),
    },
    Sheet {
        id: "fft",
        title: "Spettro e FFT",
        body: include_str!("../schede/fft.md"),
    },
    Sheet {
        id: "sweep",
        title: "Sweep DC",
        body: include_str!("../schede/sweep.md"),
    },
    Sheet {
        id: "porte",
        title: "Porte logiche",
        body: include_str!("../schede/porte.md"),
    },
    Sheet {
        id: "flipflop",
        title: "Flip-flop D",
        body: include_str!("../schede/flipflop.md"),
    },
    Sheet {
        id: "timer555",
        title: "Il timer 555",
        body: include_str!("../schede/timer555.md"),
    },
    Sheet {
        id: "switching",
        title: "Convertitori switching",
        body: include_str!("../schede/switching.md"),
    },
    Sheet {
        id: "rf",
        title: "Risonanza e adattamento d'impedenza",
        body: include_str!("../schede/rf.md"),
    },
    Sheet {
        id: "fasori",
        title: "Fasori, potenze e rifasamento",
        body: include_str!("../schede/fasori.md"),
    },
    Sheet {
        id: "trifase",
        title: "Sistemi trifase",
        body: include_str!("../schede/trifase.md"),
    },
    Sheet {
        id: "trasformatore",
        title: "Il trasformatore",
        body: include_str!("../schede/trasformatore.md"),
    },
    Sheet {
        id: "motori",
        title: "Motori elettrici",
        body: include_str!("../schede/motori.md"),
    },
    Sheet {
        id: "impianti",
        title: "Protezioni e impianti",
        body: include_str!("../schede/impianti.md"),
    },
    Sheet {
        id: "industria-fv",
        title: "Impianti industriali e fotovoltaici",
        body: include_str!("../schede/industria-fv.md"),
    },
    Sheet {
        id: "schemi",
        title: "Schemi e quadri elettrici",
        body: include_str!("../schede/schemi.md"),
    },
    Sheet {
        id: "plc",
        title: "Il PLC e il linguaggio a contatti",
        body: include_str!("../schede/plc.md"),
    },
    Sheet {
        id: "smith",
        title: "La carta di Smith",
        body: include_str!("../schede/smith.md"),
    },
    Sheet {
        id: "lna",
        title: "Amplificatore a basso rumore (LNA)",
        body: include_str!("../schede/lna.md"),
    },
    Sheet {
        id: "spettro-rf",
        title: "Analisi spettrale a radiofrequenza",
        body: include_str!("../schede/spettro-rf.md"),
    },
    Sheet {
        id: "antenne",
        title: "Antenne: impedenza, diagramma e guadagno",
        body: include_str!("../schede/antenne.md"),
    },
    Sheet {
        id: "filtri-digitali",
        title: "Filtri digitali: FIR e IIR",
        body: include_str!("../schede/filtri-digitali.md"),
    },
    Sheet {
        id: "trasformata-z",
        title: "La trasformata Z e il piano dei poli e degli zeri",
        body: include_str!("../schede/trasformata-z.md"),
    },
    Sheet {
        id: "analisi-spettrale",
        title: "Analisi spettrale: finestre, leakage, zero-padding e spettrogramma",
        body: include_str!("../schede/analisi-spettrale.md"),
    },
    Sheet {
        id: "wavelet",
        title: "Wavelet: scalogramma, livelli e pulizia dal rumore",
        body: include_str!("../schede/wavelet.md"),
    },
    Sheet {
        id: "campionamento",
        title: "Campionamento e quantizzazione: Nyquist, aliasing, dither",
        body: include_str!("../schede/campionamento.md"),
    },
    Sheet {
        id: "convoluzione",
        title: "Convoluzione e correlazione",
        body: include_str!("../schede/convoluzione.md"),
    },
    Sheet {
        id: "segnali-reali",
        title: "Segnali reali: dal file allo spettro",
        body: include_str!("../schede/segnali-reali.md"),
    },
    Sheet {
        id: "collegamento-radio",
        title: "Progettare un collegamento radio",
        body: include_str!("../schede/collegamento-radio.md"),
    },
    Sheet {
        id: "modulazioni",
        title: "Modulazioni e capacità del canale",
        body: include_str!("../schede/modulazioni.md"),
    },
    Sheet {
        id: "linee-trasmissione",
        title: "Linee di trasmissione: impedenza, perdite, riflessioni",
        body: include_str!("../schede/linee-trasmissione.md"),
    },
    Sheet {
        id: "fibra-ottica",
        title: "Fibra ottica: modi, attenuazione, dispersione, moduli",
        body: include_str!("../schede/fibra-ottica.md"),
    },
    Sheet {
        id: "pcb",
        title: "Dalla simulazione al PCB",
        body: include_str!("../schede/pcb.md"),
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
