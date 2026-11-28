//! Formattazione e lettura dei valori con i prefissi SI, all'italiana.
//!
//! - `format_si(4700.0, "Ω")` dà `"4,7 kΩ"`
//! - `parse_si("4k7")`, `parse_si("4,7k")` e `parse_si("4.7e3")` danno tutti `4700.0`

const PREFIXES: [(f64, &str); 9] = [
    (1e9, "G"),
    (1e6, "M"),
    (1e3, "k"),
    (1.0, ""),
    (1e-3, "m"),
    (1e-6, "µ"),
    (1e-9, "n"),
    (1e-12, "p"),
    (1e-15, "f"),
];

/// Formatta un valore con il prefisso SI adatto e la virgola decimale.
pub fn format_si(value: f64, unit: &str) -> String {
    if value == 0.0 || !value.is_finite() {
        return format!(
            "{} {unit}",
            if value.is_finite() {
                "0".into()
            } else {
                value.to_string()
            }
        );
    }
    let abs = value.abs();
    let (scale, prefix) = PREFIXES
        .iter()
        .copied()
        .find(|&(s, _)| abs >= s * 0.999_5)
        .unwrap_or(PREFIXES[PREFIXES.len() - 1]);
    let scaled = value / scale;
    // Tre cifre significative.
    let decimals = if scaled.abs() >= 100.0 {
        0
    } else if scaled.abs() >= 10.0 {
        1
    } else {
        2
    };
    let mut s = format!("{scaled:.decimals$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    format!("{} {prefix}{unit}", s.replace('.', ","))
}

fn prefix_scale(c: char) -> Option<f64> {
    Some(match c {
        'G' => 1e9,
        'M' => 1e6,
        'k' | 'K' => 1e3,
        'm' => 1e-3,
        'u' | 'µ' | 'μ' => 1e-6,
        'n' => 1e-9,
        'p' => 1e-12,
        'f' => 1e-15,
        _ => return None,
    })
}

/// Legge un valore scritto a mano: accetta virgola o punto, prefissi SI, la notazione
/// "4k7" dei resistori e un'eventuale unità finale (che viene ignorata).
pub fn parse_si(text: &str) -> Option<f64> {
    let t: String = text.trim().replace(',', ".").replace(' ', "");
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = t.parse::<f64>() {
        return Some(v);
    }
    // Separa la parte numerica iniziale.
    let num_end = t
        .char_indices()
        .find(|&(i, c)| {
            !(c.is_ascii_digit()
                || c == '.'
                || ((c == '-' || c == '+') && i == 0)
                || ((c == 'e' || c == 'E')
                    && t[i + 1..].starts_with(|n: char| n.is_ascii_digit() || n == '-')))
        })
        .map(|(i, _)| i)
        .unwrap_or(t.len());
    let (num, rest) = t.split_at(num_end);
    let mut chars = rest.chars();
    let first = chars.next()?;
    let scale = prefix_scale(first);
    match scale {
        Some(scale) => {
            let after: String = chars.collect();
            // Notazione "4k7": cifre dopo il prefisso = parte decimale.
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            let base = if !digits.is_empty() && !num.contains('.') {
                format!("{num}.{digits}").parse::<f64>().ok()?
            } else {
                num.parse::<f64>().ok()?
            };
            Some(base * scale)
        }
        // Nessun prefisso: il resto è solo l'unità (es. "10V").
        None => num.parse::<f64>().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formattazione() {
        assert_eq!(format_si(4700.0, "Ω"), "4,7 kΩ");
        assert_eq!(format_si(100e-9, "F"), "100 nF");
        assert_eq!(format_si(1.0, "V"), "1 V");
        assert_eq!(format_si(-0.0123, "A"), "-12,3 mA");
        assert_eq!(format_si(0.0, "V"), "0 V");
    }

    fn circa(text: &str, atteso: f64) {
        let v = parse_si(text).unwrap_or_else(|| panic!("{text} non letto"));
        assert!(
            (v - atteso).abs() <= atteso.abs() * 1e-12,
            "{text}: {v} invece di {atteso}"
        );
    }

    #[test]
    fn lettura() {
        circa("4k7", 4700.0);
        circa("4,7k", 4700.0);
        circa("4.7e3", 4700.0);
        circa("100n", 100e-9);
        circa("10 V", 10.0);
        circa("2u2F", 2.2e-6);
        circa("1M", 1e6);
        assert_eq!(parse_si("abc"), None);
    }
}
