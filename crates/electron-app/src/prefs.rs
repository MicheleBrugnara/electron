//! Le preferenze dell'utente (tema, finestra di benvenuto), salvate in un piccolo file di
//! testo nella cartella delle impostazioni del sistema.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    pub dark: bool,
    /// Mostrare la finestra di benvenuto all'avvio.
    pub welcome: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            dark: true,
            welcome: true,
        }
    }
}

/// Il file delle preferenze: `~/Library/Application Support/ElectrON` su macOS,
/// `%APPDATA%\ElectrON` su Windows, `~/.config/electron` altrove.
fn path() -> Option<PathBuf> {
    let dir = if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/ElectrON")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?).join("ElectrON")
    } else {
        match std::env::var_os("XDG_CONFIG_HOME") {
            Some(d) => PathBuf::from(d).join("electron"),
            None => PathBuf::from(std::env::var_os("HOME")?).join(".config/electron"),
        }
    };
    Some(dir.join("preferenze.txt"))
}

impl Prefs {
    pub fn load() -> Prefs {
        let mut p = Prefs::default();
        let Some(text) = path().and_then(|f| std::fs::read_to_string(f).ok()) else {
            return p;
        };
        for line in text.lines() {
            match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                Some(("tema", v)) => p.dark = v != "chiaro",
                Some(("benvenuto", v)) => p.welcome = v != "no",
                _ => {}
            }
        }
        p
    }

    /// Salva le preferenze; un errore (cartella non scrivibile) non è grave e si ignora.
    pub fn save(&self) {
        let Some(file) = path() else { return };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(
            file,
            format!(
                "tema = {}\nbenvenuto = {}\n",
                if self.dark { "scuro" } else { "chiaro" },
                if self.welcome { "sì" } else { "no" }
            ),
        );
    }
}
