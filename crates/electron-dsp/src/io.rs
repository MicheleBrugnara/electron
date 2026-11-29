//! Lettura e scrittura dei segnali: file WAV (PCM a 8, 16, 24, 32 bit e virgola mobile)
//! e tabelle CSV con o senza colonna dei tempi.

/// Un segnale caricato: uno o più canali alla stessa frequenza di campionamento.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub fs: f64,
    /// Nome e campioni di ogni canale.
    pub channels: Vec<(String, Vec<f64>)>,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// Legge un file WAV. I campioni interi sono riportati tra −1 e 1.
pub fn read_wav(bytes: &[u8]) -> Result<Recording, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("non è un file WAV (manca l'intestazione RIFF/WAVE)".into());
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(bytes, pos + 4).ok_or("blocco troncato")? as usize;
        let body_start = pos + 8;
        let body_end = (body_start + size).min(bytes.len());
        let body = &bytes[body_start..body_end];
        match id {
            b"fmt " => {
                let mut tag = u16_at(body, 0).ok_or("blocco fmt troncato")?;
                let ch = u16_at(body, 2).ok_or("blocco fmt troncato")?;
                let fs = u32_at(body, 4).ok_or("blocco fmt troncato")?;
                let bits = u16_at(body, 14).ok_or("blocco fmt troncato")?;
                // WAVE_FORMAT_EXTENSIBLE: il formato vero è nei primi due byte del GUID.
                if tag == 0xFFFE {
                    tag = u16_at(body, 24).ok_or("blocco fmt esteso troncato")?;
                }
                fmt = Some((tag, ch, fs, bits));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        // I blocchi sono allineati a 2 byte.
        pos = body_start + size + (size & 1);
    }
    let (tag, ch, fs, bits) = fmt.ok_or("manca il blocco fmt")?;
    let data = data.ok_or("manca il blocco data")?;
    if ch == 0 || fs == 0 {
        return Err("canali o frequenza di campionamento nulli".into());
    }
    let width = (bits as usize).div_ceil(8);
    let frame = width * ch as usize;
    if frame == 0 {
        return Err("formato dei campioni non valido".into());
    }
    let decode: fn(&[u8]) -> f64 = match (tag, bits) {
        (1, 8) => |s| (s[0] as f64 - 128.0) / 128.0,
        (1, 16) => |s| i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0,
        (1, 24) => |s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f64 / 8_388_608.0,
        (1, 32) => |s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64 / 2_147_483_648.0,
        (3, 32) => |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
        (3, 64) => |s| f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
        _ => {
            return Err(format!(
                "formato non supportato (codice {tag}, {bits} bit): servono PCM o virgola mobile"
            ))
        }
    };
    let frames = data.len() / frame;
    let mut channels: Vec<(String, Vec<f64>)> = (0..ch)
        .map(|c| {
            let name = match (ch, c) {
                (1, _) => "mono".to_string(),
                (2, 0) => "sinistro".to_string(),
                (2, 1) => "destro".to_string(),
                (_, c) => format!("canale {}", c + 1),
            };
            (name, Vec::with_capacity(frames))
        })
        .collect();
    for f in 0..frames {
        for (c, chan) in channels.iter_mut().enumerate() {
            let at = f * frame + c * width;
            chan.1.push(decode(&data[at..at + width]));
        }
    }
    Ok(Recording {
        fs: fs as f64,
        channels,
    })
}

/// Scrive un WAV mono PCM a 16 bit; i valori oltre ±1 vengono tosati.
pub fn write_wav(fs: f64, x: &[f64]) -> Vec<u8> {
    let data_len = (x.len() * 2) as u32;
    let fs = fs.round().clamp(1.0, u32::MAX as f64) as u32;
    let mut out = Vec::with_capacity(44 + x.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&fs.to_le_bytes());
    out.extend_from_slice(&(fs * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for v in x {
        let s = (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Un numero scritto all'italiana o all'inglese.
fn parse_num(s: &str, decimal_comma: bool) -> Option<f64> {
    let t = s.trim().trim_matches('"');
    if t.is_empty() {
        return None;
    }
    let t = if decimal_comma {
        t.replace('.', "").replace(',', ".")
    } else {
        t.to_string()
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Legge una tabella CSV. Il separatore (virgola, punto e virgola o tabulazione) e la
/// virgola decimale si riconoscono da soli. Se la prima colonna cresce con passo
/// regolare è il tempo e dà la frequenza di campionamento; altrimenti si usa
/// `default_fs`.
pub fn read_csv(text: &str, default_fs: f64) -> Result<Recording, String> {
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.is_empty() {
        return Err("il file è vuoto".into());
    }
    let sample = lines
        .iter()
        .take(20)
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    let sep = [';', '\t', ',']
        .into_iter()
        .max_by_key(|c| sample.matches(*c).count())
        .filter(|c| sample.contains(*c));
    // Con il punto e virgola (o la tabulazione) la virgola è quasi sempre decimale.
    let decimal_comma = matches!(sep, Some(';') | Some('\t')) && sample.contains(',');
    let split = |l: &str| -> Vec<String> {
        match sep {
            Some(c) => l.split(c).map(|s| s.to_string()).collect(),
            None => vec![l.to_string()],
        }
    };
    let first = split(lines[0]);
    let header = first.iter().any(|c| parse_num(c, decimal_comma).is_none());
    let names: Vec<String> = if header {
        first
            .iter()
            .map(|s| s.trim().trim_matches('"').to_string())
            .collect()
    } else {
        (0..first.len())
            .map(|i| format!("colonna {}", i + 1))
            .collect()
    };
    let mut cols: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
    for l in lines.iter().skip(usize::from(header)) {
        let cells = split(l);
        let vals: Vec<Option<f64>> = (0..names.len())
            .map(|i| cells.get(i).and_then(|c| parse_num(c, decimal_comma)))
            .collect();
        if vals.iter().all(|v| v.is_some()) {
            for (c, v) in cols.iter_mut().zip(vals) {
                c.push(v.unwrap_or(0.0));
            }
        }
    }
    if cols.first().is_none_or(|c| c.len() < 2) {
        return Err("servono almeno due righe di numeri".into());
    }
    let mut fs = default_fs;
    let mut named: Vec<(String, Vec<f64>)> = names.into_iter().zip(cols).collect();
    if named.len() > 1 {
        let t = &named[0].1;
        let dts: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect();
        if dts.iter().all(|d| *d > 0.0) {
            let mut s = dts.clone();
            s.sort_by(|a, b| a.total_cmp(b));
            let med = s[s.len() / 2];
            let regular = dts.iter().all(|d| (d - med).abs() <= 0.01 * med);
            if regular {
                fs = 1.0 / med;
                named.remove(0);
            } else {
                return Err(
                    "la prima colonna sembra un tempo ma il passo non è regolare: ricampiona i dati"
                        .into(),
                );
            }
        }
    }
    Ok(Recording {
        fs,
        channels: named,
    })
}

/// Riporta su una griglia regolare a frequenza `fs` un segnale con tempi irregolari,
/// interpolando linearmente.
pub fn resample(time: &[f64], x: &[f64], fs: f64) -> Vec<f64> {
    if time.len() < 2 || x.len() != time.len() || fs <= 0.0 {
        return x.to_vec();
    }
    let t0 = time[0];
    let dur = time[time.len() - 1] - t0;
    let n = (dur * fs + 1e-6).floor() as usize + 1;
    let mut j = 0;
    (0..n)
        .map(|i| {
            let t = t0 + i as f64 / fs;
            while j + 2 < time.len() && time[j + 1] < t {
                j += 1;
            }
            let (ta, tb) = (time[j], time[j + 1]);
            let a = if tb > ta {
                ((t - ta) / (tb - ta)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            x[j] * (1.0 - a) + x[j + 1] * a
        })
        .collect()
}

/// Una tabella CSV con il tempo e uno o più segnali, col punto e virgola e la virgola
/// decimale (come la apre un foglio di calcolo italiano).
pub fn write_csv(fs: f64, columns: &[(&str, &[f64])]) -> String {
    let mut out = String::from("tempo (s)");
    for (name, _) in columns {
        out.push(';');
        out.push_str(name);
    }
    out.push('\n');
    let n = columns.iter().map(|c| c.1.len()).max().unwrap_or(0);
    for i in 0..n {
        out.push_str(&format!("{:e}", i as f64 / fs).replace('.', ","));
        for (_, c) in columns {
            out.push(';');
            if let Some(v) = c.get(i) {
                out.push_str(&format!("{v}").replace('.', ","));
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_andata_e_ritorno() {
        let x: Vec<f64> = (0..100).map(|i| (i as f64 * 0.1).sin() * 0.8).collect();
        let r = read_wav(&write_wav(8000.0, &x)).unwrap();
        assert_eq!(r.fs, 8000.0);
        assert_eq!(r.channels.len(), 1);
        let y = &r.channels[0].1;
        assert_eq!(y.len(), 100);
        for (a, b) in x.iter().zip(y) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn wav_stereo_24_bit() {
        // Intestazione a mano: 2 canali, 24 bit, due fotogrammi.
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36u32 + 12).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&48000u32.to_le_bytes());
        b.extend_from_slice(&(48000u32 * 6).to_le_bytes());
        b.extend_from_slice(&6u16.to_le_bytes());
        b.extend_from_slice(&24u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&12u32.to_le_bytes());
        // +0,5 e −0,5, poi 0 e quasi +1.
        for v in [0x40_0000i32, -0x40_0000, 0, 0x7F_FFFF] {
            b.extend_from_slice(&v.to_le_bytes()[..3]);
        }
        let r = read_wav(&b).unwrap();
        assert_eq!(r.channels.len(), 2);
        assert!((r.channels[0].1[0] - 0.5).abs() < 1e-6);
        assert!((r.channels[1].1[0] + 0.5).abs() < 1e-6);
        assert!(r.channels[1].1[1] > 0.999);
    }

    #[test]
    fn csv_italiano_con_tempo() {
        let t = "tempo;tensione;corrente\n0;1,5;0,1\n0,001;2;0,2\n0,002;2,5;0,3\n";
        let r = read_csv(t, 1.0).unwrap();
        assert!((r.fs - 1000.0).abs() < 1e-6);
        assert_eq!(r.channels.len(), 2);
        assert_eq!(r.channels[0].0, "tensione");
        assert_eq!(r.channels[0].1, vec![1.5, 2.0, 2.5]);
    }

    #[test]
    fn csv_una_colonna_senza_intestazione() {
        let r = read_csv("0.5\n-0.25\n1e-3\n", 44100.0).unwrap();
        assert_eq!(r.fs, 44100.0);
        assert_eq!(r.channels[0].1, vec![0.5, -0.25, 0.001]);
        // Andata e ritorno con il nostro formato.
        let back = read_csv(&write_csv(1000.0, &[("x", &[1.0, 2.0, 3.0])]), 1.0).unwrap();
        assert!((back.fs - 1000.0).abs() < 1e-3);
        assert_eq!(back.channels[0].1, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn ricampionamento() {
        let t = [0.0, 0.1, 0.3, 0.4];
        let x = [0.0, 1.0, 3.0, 4.0];
        let y = resample(&t, &x, 10.0);
        assert_eq!(y.len(), 5);
        for (i, v) in y.iter().enumerate() {
            assert!((v - i as f64).abs() < 1e-9);
        }
    }
}
