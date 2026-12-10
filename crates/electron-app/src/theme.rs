//! Il sistema visivo di ElectrON: colori, caratteri, spaziature e stili dei widget.
//!
//! Tutti i colori dell'interfaccia passano da qui ([`Tokens`]), così il tema chiaro e
//! quello scuro restano coerenti e nessun widget usa colori "a mano".

use iced::widget::{button, container, text, text_input};
use iced::{border, font, Background, Border, Color, Font, Shadow, Theme, Vector};

// ---- Caratteri ----

/// Inter, il carattere dell'interfaccia.
pub const SANS: Font = Font::with_name("Inter");
pub const SANS_MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..SANS
};
pub const SANS_SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..SANS
};
/// JetBrains Mono, per i numeri delle misure (le cifre hanno tutte la stessa larghezza).
pub const MONO: Font = Font::with_name("JetBrains Mono");

/// I file dei caratteri, inclusi nell'eseguibile.
pub const FONT_FILES: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
];

// ---- Scala tipografica (px) ----

/// Didascalie, scorciatoie, intestazioni dei gruppi.
pub const TEXT_XS: f32 = 11.0;
/// Etichette dei campi, testo secondario.
pub const TEXT_SM: f32 = 12.0;
/// Testo normale.
pub const TEXT_MD: f32 = 13.0;
/// Titoli dei pannelli.
pub const TEXT_LG: f32 = 15.0;
/// Titoli delle finestre.
pub const TEXT_XL: f32 = 20.0;

// ---- Spaziature e raggi ----

pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 6.0;
pub const RADIUS_LG: f32 = 10.0;

// ---- Colori ----

/// I colori di un tema.
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    /// Barra degli strumenti e barra di stato.
    pub chrome: Color,
    /// Pannelli laterali.
    pub panel: Color,
    /// Sfondo del foglio dello schema.
    pub canvas: Color,
    /// Campi, schede e pulsanti a riposo.
    pub surface: Color,
    /// Elementi sotto il mouse.
    pub hover: Color,
    /// Elemento premuto o attivo (non primario).
    pub pressed: Color,
    /// Bordi e divisori.
    pub border: Color,
    pub border_strong: Color,
    /// Testo principale, secondario e terziario.
    pub text: Color,
    pub text_2: Color,
    pub text_3: Color,
    /// Colore d'accento (selezione, azione principale).
    pub accent: Color,
    /// Testo sopra il colore d'accento.
    pub on_accent: Color,
    /// Sfondo tenue d'accento (voce attiva in un elenco).
    pub accent_soft: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub danger_soft: Color,
    /// Tratto dei simboli e dei fili sullo schema.
    pub ink: Color,
    /// Punti della griglia.
    pub grid: Color,
    pub grid_major: Color,
    /// Nodi a tensione positiva e negativa.
    pub volt_pos: Color,
    pub volt_neg: Color,
    /// Puntini della corrente.
    pub current: Color,
    /// Ombra delle finestre sovrapposte.
    pub shadow: Color,
}

pub const DARK: Tokens = Tokens {
    chrome: rgb(0x0E1117),
    panel: rgb(0x141821),
    canvas: rgb(0x0F131A),
    surface: rgb(0x1B2029),
    hover: rgb(0x232936),
    pressed: rgb(0x2B3242),
    border: rgb(0x252B37),
    border_strong: rgb(0x343C4C),
    text: rgb(0xE7EAF0),
    text_2: rgb(0xA4ACBB),
    text_3: rgb(0x6E7789),
    accent: rgb(0x5B9DFF),
    on_accent: rgb(0x0B1220),
    accent_soft: Color::from_rgba(0.357, 0.616, 1.0, 0.16),
    success: rgb(0x4ADE80),
    warning: rgb(0xFBBF24),
    danger: rgb(0xF87171),
    danger_soft: Color::from_rgba(0.973, 0.443, 0.443, 0.14),
    ink: rgb(0xC5CDDA),
    grid: Color::from_rgba(0.77, 0.80, 0.85, 0.10),
    grid_major: Color::from_rgba(0.77, 0.80, 0.85, 0.22),
    volt_pos: rgb(0x4ADE80),
    volt_neg: rgb(0xF87171),
    current: rgb(0xFBBF24),
    shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
};

pub const LIGHT: Tokens = Tokens {
    chrome: rgb(0xF3F4F7),
    panel: rgb(0xFAFBFC),
    canvas: rgb(0xFFFFFF),
    surface: rgb(0xFFFFFF),
    hover: rgb(0xEDEFF3),
    pressed: rgb(0xE2E6EC),
    border: rgb(0xE1E4EA),
    border_strong: rgb(0xC9CED8),
    text: rgb(0x161B26),
    text_2: rgb(0x4B5565),
    text_3: rgb(0x8590A2),
    accent: rgb(0x2563EB),
    on_accent: rgb(0xFFFFFF),
    accent_soft: Color::from_rgba(0.145, 0.388, 0.922, 0.10),
    success: rgb(0x16A34A),
    warning: rgb(0xD97706),
    danger: rgb(0xDC2626),
    danger_soft: Color::from_rgba(0.863, 0.149, 0.149, 0.08),
    ink: rgb(0x1F2937),
    grid: Color::from_rgba(0.12, 0.16, 0.22, 0.13),
    grid_major: Color::from_rgba(0.12, 0.16, 0.22, 0.28),
    volt_pos: rgb(0x15A34A),
    volt_neg: rgb(0xDC2626),
    current: rgb(0xEA8A00),
    shadow: Color::from_rgba(0.06, 0.09, 0.16, 0.18),
};

/// Lo schermo degli strumenti (oscilloscopio, Bode...) resta scuro in entrambi i temi,
/// come quello di uno strumento vero.
pub const SCREEN_BG: Color = rgb(0x0B0E13);
pub const SCREEN_TEXT: Color = rgb(0xD6DCE6);

/// Colori dei canali dell'oscilloscopio, usati anche per le sonde sullo schema.
pub const CHANNELS: [Color; 2] = [rgb(0xFACC15), rgb(0x38BDF8)];

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8(
        (hex >> 16) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

/// I colori del tema in uso.
pub fn tokens(theme: &Theme) -> &'static Tokens {
    if theme.extended_palette().is_dark {
        &DARK
    } else {
        &LIGHT
    }
}

/// Il tema di iced costruito dai nostri colori.
pub fn theme(dark: bool) -> Theme {
    let t = if dark { &DARK } else { &LIGHT };
    Theme::custom(
        if dark {
            "ElectrON scuro"
        } else {
            "ElectrON chiaro"
        },
        iced::theme::Palette {
            background: t.panel,
            text: t.text,
            primary: t.accent,
            success: t.success,
            warning: t.warning,
            danger: t.danger,
        },
    )
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

// ---- Contenitori ----

/// Barra degli strumenti in alto.
pub fn toolbar(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.chrome.into()),
        border: Border {
            color: t.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        text_color: Some(t.text),
        ..container::Style::default()
    }
}

/// Pannello laterale o inferiore.
pub fn panel(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.panel.into()),
        text_color: Some(t.text),
        ..container::Style::default()
    }
}

/// Riga sottile che separa le zone della finestra.
pub fn divider(theme: &Theme) -> container::Style {
    container::Style::default().background(tokens(theme).border)
}

/// Scheda con bordo, per raggruppare informazioni dentro un pannello.
pub fn card(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.surface.into()),
        border: border::rounded(RADIUS_MD).width(1).color(t.border),
        text_color: Some(t.text),
        ..container::Style::default()
    }
}

/// Finestra sovrapposta (parametri, aiuto, benvenuto).
pub fn modal(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.panel.into()),
        border: border::rounded(RADIUS_LG).width(1).color(t.border_strong),
        shadow: Shadow {
            color: t.shadow,
            offset: Vector::new(0.0, 12.0),
            blur_radius: 40.0,
        },
        text_color: Some(t.text),
        ..container::Style::default()
    }
}

/// Velo scuro dietro una finestra sovrapposta.
pub fn backdrop(_theme: &Theme) -> container::Style {
    container::Style::default().background(Color::from_rgba(0.02, 0.03, 0.05, 0.55))
}

/// Suggerimento che compare al passaggio del mouse.
pub fn tooltip(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.surface.into()),
        border: border::rounded(RADIUS_MD).width(1).color(t.border_strong),
        shadow: Shadow {
            color: t.shadow,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        text_color: Some(t.text),
        ..container::Style::default()
    }
}

/// Riquadro di avviso (errore della simulazione).
pub fn alert(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.danger_soft.into()),
        border: border::rounded(RADIUS_MD)
            .width(1)
            .color(with_alpha(t.danger, 0.5)),
        text_color: Some(t.text),
        ..container::Style::default()
    }
}

/// Tasto di una scorciatoia, disegnato come un tasto della tastiera.
pub fn keycap(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(t.surface.into()),
        border: border::rounded(RADIUS_SM).width(1).color(t.border_strong),
        text_color: Some(t.text_2),
        ..container::Style::default()
    }
}

/// Lo schermo scuro degli strumenti.
pub fn screen(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(SCREEN_BG.into()),
        border: border::rounded(RADIUS_MD),
        ..container::Style::default()
    }
}

// ---- Testo ----

pub fn text_secondary(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).text_2),
    }
}

pub fn text_muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).text_3),
    }
}

pub fn text_accent(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).accent),
    }
}

pub fn text_danger(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tokens(theme).danger),
    }
}

// ---- Pulsanti ----

fn base_button(t: &Tokens) -> button::Style {
    button::Style {
        background: None,
        text_color: t.text,
        border: border::rounded(RADIUS_MD),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Pulsante d'icona della barra degli strumenti: trasparente, sfondo al passaggio.
pub fn icon_button(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let mut s = base_button(t);
    s.text_color = t.text_2;
    match status {
        button::Status::Hovered => {
            s.background = Some(t.hover.into());
            s.text_color = t.text;
        }
        button::Status::Pressed => {
            s.background = Some(t.pressed.into());
            s.text_color = t.text;
        }
        button::Status::Disabled => s.text_color = with_alpha(t.text_3, 0.6),
        button::Status::Active => {}
    }
    s
}

/// Pulsante d'icona acceso (strumento attivo, interruttore attivo).
pub fn icon_button_on(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let mut s = base_button(t);
    s.background = Some(t.accent_soft.into());
    s.text_color = t.accent;
    s.border = border::rounded(RADIUS_MD)
        .width(1)
        .color(with_alpha(t.accent, 0.45));
    if status == button::Status::Hovered {
        s.background = Some(with_alpha(t.accent, 0.24).into());
    }
    s
}

/// Azione principale (Avvia, Fatto, Inizia).
pub fn primary(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let mut s = base_button(t);
    s.background = Some(t.accent.into());
    s.text_color = t.on_accent;
    match status {
        button::Status::Hovered => {
            s.background = Some(mix(t.accent, Color::WHITE, 0.12).into());
        }
        button::Status::Pressed => {
            s.background = Some(mix(t.accent, Color::BLACK, 0.12).into());
        }
        button::Status::Disabled => {
            s.background = Some(with_alpha(t.accent, 0.35).into());
        }
        button::Status::Active => {}
    }
    s
}

/// Azione secondaria, con bordo.
pub fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let mut s = base_button(t);
    s.background = Some(t.surface.into());
    s.border = border::rounded(RADIUS_MD).width(1).color(t.border_strong);
    match status {
        button::Status::Hovered => s.background = Some(t.hover.into()),
        button::Status::Pressed => s.background = Some(t.pressed.into()),
        button::Status::Disabled => s.text_color = t.text_3,
        button::Status::Active => {}
    }
    s
}

/// Azione distruttiva (Elimina).
pub fn danger(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let mut s = secondary(theme, status);
    s.text_color = t.danger;
    if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        s.background = Some(t.danger_soft.into());
        s.border = border::rounded(RADIUS_MD)
            .width(1)
            .color(with_alpha(t.danger, 0.5));
    }
    s
}

/// Pulsante senza bordo, come un collegamento (voci di elenco, "Teoria").
pub fn ghost(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let mut s = base_button(t);
    s.text_color = t.text_2;
    match status {
        button::Status::Hovered => {
            s.background = Some(t.hover.into());
            s.text_color = t.text;
        }
        button::Status::Pressed => s.background = Some(t.pressed.into()),
        button::Status::Disabled => s.text_color = t.text_3,
        button::Status::Active => {}
    }
    s
}

/// Voce di un elenco (tavolozza, esempi). `active` evidenzia quella scelta.
pub fn list_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let mut s = base_button(t);
        if active {
            s.background = Some(t.accent_soft.into());
            s.border = border::rounded(RADIUS_MD)
                .width(1)
                .color(with_alpha(t.accent, 0.45));
            return s;
        }
        match status {
            button::Status::Hovered => s.background = Some(t.hover.into()),
            button::Status::Pressed => s.background = Some(t.pressed.into()),
            _ => {}
        }
        s
    }
}

/// Come [`list_item`], per una riga che non si preme.
pub fn list_item_container(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let t = tokens(theme);
        let mut s = container::Style::default();
        if active {
            s.background = Some(t.accent_soft.into());
            s.border = border::rounded(RADIUS_MD)
                .width(1)
                .color(with_alpha(t.accent, 0.45));
        }
        s
    }
}

/// Linguetta di una barra a schede: sottolineata quando è attiva.
pub fn tab(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let mut s = base_button(t);
        s.border = border::rounded(RADIUS_SM);
        if active {
            s.background = Some(t.surface.into());
            s.text_color = t.text;
            s.border = border::rounded(RADIUS_SM).width(1).color(t.border_strong);
        } else {
            s.text_color = t.text_2;
            if status == button::Status::Hovered {
                s.text_color = t.text;
                s.background = Some(t.hover.into());
            }
        }
        s
    }
}

// ---- Campi ----

/// Campo di testo: con `valid` falso il bordo diventa rosso.
pub fn input(valid: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        let t = tokens(theme);
        let focused = matches!(status, text_input::Status::Focused { .. });
        let border_color = if !valid {
            t.danger
        } else if focused {
            t.accent
        } else if matches!(status, text_input::Status::Hovered) {
            t.border_strong
        } else {
            t.border
        };
        text_input::Style {
            background: Background::Color(t.surface),
            border: border::rounded(RADIUS_MD).width(1).color(border_color),
            icon: t.text_3,
            placeholder: t.text_3,
            value: t.text,
            selection: with_alpha(t.accent, 0.35),
        }
    }
}

fn mix(a: Color, b: Color, k: f32) -> Color {
    Color::from_rgba(
        a.r + (b.r - a.r) * k,
        a.g + (b.g - a.g) * k,
        a.b + (b.b - a.b) * k,
        a.a,
    )
}

/// Pulsantino sugli schermi scuri degli strumenti (per esempio "Esporta").
pub fn screen_button(_theme: &Theme, status: button::Status) -> button::Style {
    let a = match status {
        button::Status::Hovered => 0.22,
        button::Status::Pressed => 0.32,
        _ => 0.10,
    };
    button::Style {
        background: Some(with_alpha(SCREEN_TEXT, a).into()),
        text_color: SCREEN_TEXT,
        border: border::rounded(RADIUS_MD)
            .width(1)
            .color(with_alpha(SCREEN_TEXT, 0.18)),
        shadow: Shadow::default(),
        snap: true,
    }
}
