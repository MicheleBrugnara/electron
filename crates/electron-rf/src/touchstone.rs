//! Lettura dei file Touchstone (.s1p e .s2p), il formato in cui i costruttori danno i
//! parametri S dei loro componenti.
//!
//! ```text
//! ! commento
//! # GHz S MA R 50
//! 2.4  0.60 -120  4.5 95  0.06 40  0.40 -60
//! ```
//!
//! Nei .s2p l'ordine dei parametri è S11, S21, S12, S22. Dopo i parametri S può esserci
//! la tabella del rumore (frequenza, NFmin in dB, |Γopt|, ∠Γopt, Rn normalizzata):
//! comincia quando la frequenza torna indietro.

use crate::twoport::{Noise, SParams, TwoPortData};
use crate::Complex;

/// Un errore di lettura, con la riga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "riga {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Copy)]
enum Format {
    Ma,
    Db,
    Ri,
}

/// Le opzioni della riga `#`.
struct Options {
    scale: f64,
    format: Format,
    z0: f64,
}

fn options(line: &str, n: usize) -> Result<Options, ParseError> {
    let mut o = Options {
        scale: 1e9,
        format: Format::Ma,
        z0: 50.0,
    };
    let words: Vec<String> = line[1..]
        .split_whitespace()
        .map(|w| w.to_ascii_uppercase())
        .collect();
    let mut i = 0;
    while i < words.len() {
        match words[i].as_str() {
            "HZ" => o.scale = 1.0,
            "KHZ" => o.scale = 1e3,
            "MHZ" => o.scale = 1e6,
            "GHZ" => o.scale = 1e9,
            "S" => {}
            "MA" => o.format = Format::Ma,
            "DB" => o.format = Format::Db,
            "RI" => o.format = Format::Ri,
            "R" => {
                i += 1;
                o.z0 = words
                    .get(i)
                    .and_then(|w| w.parse().ok())
                    .ok_or_else(|| ParseError {
                        line: n,
                        message: "manca il valore dopo R".into(),
                    })?;
            }
            "Y" | "Z" | "H" | "G" => {
                return Err(ParseError {
                    line: n,
                    message: format!("sono supportati solo i parametri S, non {}", words[i]),
                })
            }
            other => {
                return Err(ParseError {
                    line: n,
                    message: format!("opzione sconosciuta \"{other}\""),
                })
            }
        }
        i += 1;
    }
    Ok(o)
}

fn pair(a: f64, b: f64, f: Format) -> Complex {
    match f {
        Format::Ma => Complex::polar(a, b.to_radians()),
        Format::Db => Complex::polar(10f64.powf(a / 20.0), b.to_radians()),
        Format::Ri => Complex::new(a, b),
    }
}

/// Le righe di numeri del file, ciascuna con il suo numero di riga.
type Rows = Vec<(usize, Vec<f64>)>;

/// Legge i numeri del file, riga per riga, con il numero di riga.
fn numbers(text: &str) -> Result<(Options, Rows), ParseError> {
    let mut opts = None;
    let mut rows = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.split('!').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            if opts.is_none() {
                opts = Some(options(line, n)?);
            }
            continue;
        }
        if line.starts_with('[') {
            return Err(ParseError {
                line: n,
                message: "il formato Touchstone 2.0 non è ancora supportato".into(),
            });
        }
        let vals = line
            .split_whitespace()
            .map(|w| {
                w.parse::<f64>().map_err(|_| ParseError {
                    line: n,
                    message: format!("\"{w}\" non è un numero"),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        rows.push((n, vals));
    }
    let opts = opts.unwrap_or(Options {
        scale: 1e9,
        format: Format::Ma,
        z0: 50.0,
    });
    Ok((opts, rows))
}

/// Legge un file .s2p.
pub fn parse_s2p(text: &str) -> Result<TwoPortData, ParseError> {
    let (o, rows) = numbers(text)?;
    // I valori di una frequenza possono andare a capo: si raccolgono a gruppi di 9.
    let mut flat: Vec<(usize, f64)> = Vec::new();
    let mut noise_rows = Vec::new();
    let mut last_f = f64::NEG_INFINITY;
    let mut in_noise = false;
    for (n, vals) in rows {
        // Una riga da 5 valori che comincia con una frequenza più bassa dell'ultima apre
        // la tabella del rumore.
        let starts_record = flat.len() % 9 == 0;
        if starts_record && !in_noise && vals.len() == 5 && vals[0] * o.scale <= last_f {
            in_noise = true;
        }
        if in_noise {
            if vals.len() != 5 {
                return Err(ParseError {
                    line: n,
                    message: "una riga del rumore ha 5 valori".into(),
                });
            }
            noise_rows.push(vals);
            continue;
        }
        if starts_record {
            last_f = vals[0] * o.scale;
        }
        flat.extend(vals.into_iter().map(|v| (n, v)));
    }
    if flat.len() % 9 != 0 {
        return Err(ParseError {
            line: flat.last().map_or(0, |p| p.0),
            message: "ogni frequenza deve avere 8 valori (S11, S21, S12, S22)".into(),
        });
    }
    let mut data = TwoPortData {
        z0: o.z0,
        ..TwoPortData::default()
    };
    for rec in flat.chunks(9) {
        let v: Vec<f64> = rec.iter().map(|p| p.1).collect();
        data.s.push((
            v[0] * o.scale,
            SParams {
                s11: pair(v[1], v[2], o.format),
                s21: pair(v[3], v[4], o.format),
                s12: pair(v[5], v[6], o.format),
                s22: pair(v[7], v[8], o.format),
            },
        ));
    }
    for v in noise_rows {
        data.noise.push((
            v[0] * o.scale,
            Noise {
                nf_min_db: v[1],
                gamma_opt: Complex::polar(v[2], v[3].to_radians()),
                rn: v[4],
            },
        ));
    }
    if data.s.is_empty() {
        return Err(ParseError {
            line: 0,
            message: "il file non contiene parametri S".into(),
        });
    }
    data.s.sort_by(|a, b| a.0.total_cmp(&b.0));
    data.noise.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(data)
}

/// Legge un file .s1p: per ogni frequenza il Γ (S11) di un carico, come un'antenna.
pub fn parse_s1p(text: &str) -> Result<(f64, Vec<(f64, Complex)>), ParseError> {
    let (o, rows) = numbers(text)?;
    let mut out = Vec::new();
    for (n, v) in rows {
        if v.len() != 3 {
            return Err(ParseError {
                line: n,
                message: "ogni riga di un .s1p ha 3 valori".into(),
            });
        }
        out.push((v[0] * o.scale, pair(v[1], v[2], o.format)));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok((o.z0, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legge_parametri_e_rumore() {
        let text = "! prova\n# GHz S MA R 50\n\
                    2.0 0.70 -110 5.0 100 0.05 45 0.45 -50\n\
                    3.0 0.60 -140\n 4.0 80 0.06 40 0.40 -70\n\
                    ! rumore\n\
                    2.0 0.5 0.40 60 0.10\n3.0 0.6 0.35 90 0.12\n";
        let d = parse_s2p(text).unwrap();
        assert_eq!(d.s.len(), 2);
        assert_eq!(d.noise.len(), 2);
        assert_eq!(d.s[1].0, 3e9);
        assert!((d.s[0].1.s21.abs() - 5.0).abs() < 1e-12);
        assert!((d.s[1].1.s12.arg().to_degrees() - 40.0).abs() < 1e-9);
        assert!((d.noise[1].1.nf_min_db - 0.6).abs() < 1e-12);
    }

    #[test]
    fn formati_db_e_ri() {
        let d = parse_s2p("# MHz S DB R 50\n2400 -6 0 20 0 -30 0 -10 0\n").unwrap();
        assert_eq!(d.s[0].0, 2.4e9);
        assert!((d.s[0].1.s21.abs() - 10.0).abs() < 1e-9);
        let d = parse_s2p("# Hz S RI\n1e9 0.1 0.2 1 0 0 0 0 0\n").unwrap();
        assert_eq!(d.s[0].1.s11, Complex::new(0.1, 0.2));
    }

    #[test]
    fn errori_chiari() {
        let e = parse_s2p("# GHz S MA\n2.0 0.7 x\n").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(parse_s2p("# GHz Z MA\n").is_err());
    }

    #[test]
    fn legge_un_s1p() {
        let (z0, v) = parse_s1p("# GHz S RI R 50\n2.4 0.1 -0.2\n2.5 0.0 0.0\n").unwrap();
        assert_eq!(z0, 50.0);
        assert_eq!(v.len(), 2);
    }
}
