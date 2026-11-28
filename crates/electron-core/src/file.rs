//! Salvataggio e caricamento degli schemi in formato RON (testo leggibile).

use serde::{Deserialize, Serialize};

use crate::schematic::Schematic;

/// Versione del formato file. Va incrementata quando il formato cambia in modo incompatibile.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct FileContents {
    format: u32,
    schematic: Schematic,
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("Errore di lettura o scrittura: {0}")]
    Io(#[from] std::io::Error),
    #[error("Il file non è uno schema ElectrON valido: {0}")]
    Parse(#[from] ron::error::SpannedError),
    #[error("Impossibile salvare lo schema: {0}")]
    Serialize(#[from] ron::Error),
    #[error("Il file usa il formato {found}, ma questa versione di ElectrON legge fino al formato {FORMAT_VERSION}.")]
    UnsupportedVersion { found: u32 },
}

/// Converte uno schema nel testo del file.
pub fn to_string(s: &Schematic) -> Result<String, FileError> {
    let contents = FileContents {
        format: FORMAT_VERSION,
        schematic: s.clone(),
    };
    Ok(ron::ser::to_string_pretty(
        &contents,
        ron::ser::PrettyConfig::default(),
    )?)
}

/// Legge uno schema dal testo del file.
pub fn from_str(text: &str) -> Result<Schematic, FileError> {
    let contents: FileContents = ron::from_str(text)?;
    if contents.format > FORMAT_VERSION {
        return Err(FileError::UnsupportedVersion {
            found: contents.format,
        });
    }
    Ok(contents.schematic)
}

pub fn save(path: &std::path::Path, s: &Schematic) -> Result<(), FileError> {
    std::fs::write(path, to_string(s)?)?;
    Ok(())
}

pub fn load(path: &std::path::Path) -> Result<Schematic, FileError> {
    from_str(&std::fs::read_to_string(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::{ComponentKind, Waveform};
    use crate::schematic::{Point, Rotation};

    #[test]
    fn andata_e_ritorno() {
        let mut s = Schematic::new();
        s.add(
            ComponentKind::VoltageSource {
                waveform: Waveform::Sine {
                    offset: 0.0,
                    amplitude: 5.0,
                    frequency: 50.0,
                    phase_deg: 0.0,
                },
            },
            Point::new(0, 0),
            Rotation::R90,
        );
        s.add_wire(Point::new(0, 2), Point::new(4, 2));
        let text = to_string(&s).unwrap();
        assert_eq!(from_str(&text).unwrap(), s);
    }
}
