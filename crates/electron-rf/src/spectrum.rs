//! Lo spettro all'uscita di una catena RF semplice: alcuni toni in ingresso, un
//! amplificatore non lineare e, se c'è, un mixer.
//!
//! L'amplificatore è un polinomio senza memoria `y = a1·x + a2·x² + a3·x³`, con i
//! coefficienti ricavati da guadagno, IIP2 e IIP3: è il modello con cui si definiscono
//! questi parametri nei datasheet, ed è valido finché si resta qualche dB sotto il punto
//! di compressione. I prodotti si calcolano in modo esatto: ogni tono è una coppia di
//! fasori a ±f, e le potenze del segnale sono convoluzioni dei fasori.

use crate::Complex;

/// Resistenza di riferimento per passare da ampiezze a potenze.
const R: f64 = 50.0;

/// dBm → ampiezza di picco (V) su 50 Ω.
pub fn dbm_to_amplitude(dbm: f64) -> f64 {
    (2.0 * R * 1e-3 * 10f64.powf(dbm / 10.0)).sqrt()
}

/// Ampiezza di picco (V) su 50 Ω → dBm.
pub fn amplitude_to_dbm(a: f64) -> f64 {
    10.0 * (a * a / (2.0 * R) / 1e-3).max(1e-30).log10()
}

/// Un tono in ingresso.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    pub f: f64,
    pub dbm: f64,
}

/// L'amplificatore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Amplifier {
    pub gain_db: f64,
    /// Punto d'intercetta del terzo ordine riferito all'ingresso (dBm).
    pub iip3_dbm: f64,
    /// Punto d'intercetta del secondo ordine riferito all'ingresso (dBm).
    pub iip2_dbm: f64,
    pub nf_db: f64,
}

impl Amplifier {
    /// Punto di compressione a 1 dB stimato (dBm all'ingresso): circa IIP3 − 9,6 dB per
    /// un polinomio del terzo ordine.
    pub fn ip1db_dbm(&self) -> f64 {
        self.iip3_dbm - 9.64
    }
}

/// Il mixer, dopo l'amplificatore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mixer {
    /// Frequenza dell'oscillatore locale.
    pub lo: f64,
    /// Guadagno di conversione (dB).
    pub gain_db: f64,
    /// Potenza dell'oscillatore locale che "scappa" all'uscita (dBm).
    pub lo_leak_dbm: f64,
}

/// Una riga dello spettro d'uscita.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub f: f64,
    pub dbm: f64,
    /// Come si è formata: "f1", "2f1−f2", "f1−LO"...
    pub label: String,
    /// L'ordine del prodotto (1 per i toni, 2 per armoniche seconde e somme...), senza
    /// contare l'oscillatore locale. La fuga dell'LO ha ordine 0.
    pub order: u32,
}

/// Un fasore a frequenza con segno, con i coefficienti dei toni che l'hanno formato.
#[derive(Debug, Clone)]
struct Phasor {
    f: f64,
    c: Complex,
    mix: Vec<i32>,
    lo: i32,
}

fn convolve(a: &[Phasor], b: &[Phasor]) -> Vec<Phasor> {
    let mut out = Vec::with_capacity(a.len() * b.len());
    for p in a {
        for q in b {
            out.push(Phasor {
                f: p.f + q.f,
                c: p.c * q.c,
                mix: p.mix.iter().zip(&q.mix).map(|(x, y)| x + y).collect(),
                lo: p.lo + q.lo,
            });
        }
    }
    merge(out)
}

/// Somma i fasori alla stessa frequenza con la stessa combinazione di toni.
fn merge(mut v: Vec<Phasor>) -> Vec<Phasor> {
    // Le frequenze si confrontano arrotondate al mHz, per non separare somme che
    // differiscono solo per gli arrotondamenti.
    let key = |p: &Phasor| (p.f * 1e3).round() as i64;
    v.sort_by(|a, b| {
        key(a)
            .cmp(&key(b))
            .then_with(|| a.mix.cmp(&b.mix))
            .then(a.lo.cmp(&b.lo))
    });
    let mut out: Vec<Phasor> = Vec::new();
    for p in v {
        match out.last_mut() {
            Some(last) if key(last) == key(&p) && last.mix == p.mix && last.lo == p.lo => {
                last.c = last.c + p.c;
            }
            _ => out.push(p),
        }
    }
    out
}

/// Il nome di un prodotto, come "2f1−f2" o "f1−LO": prima i termini positivi.
fn label(mix: &[i32], lo: i32) -> String {
    let mut terms: Vec<(String, i32)> = mix
        .iter()
        .enumerate()
        .filter(|t| *t.1 != 0)
        .map(|(i, &m)| (format!("f{}", i + 1), m))
        .collect();
    if lo != 0 {
        terms.push(("LO".into(), lo));
    }
    terms.sort_by_key(|t| t.1 < 0);
    let mut s = String::new();
    for (name, m) in terms {
        let sign = if m < 0 {
            "−"
        } else if s.is_empty() {
            ""
        } else {
            "+"
        };
        let k = m.unsigned_abs();
        let coef = if k == 1 { String::new() } else { k.to_string() };
        s += &format!("{sign}{coef}{name}");
    }
    if s.is_empty() {
        "DC".into()
    } else {
        s
    }
}

/// Lo spettro d'uscita. Si tengono le righe sopra `floor_dbm`.
pub fn output(
    tones: &[Tone],
    amp: Option<&Amplifier>,
    mixer: Option<&Mixer>,
    floor_dbm: f64,
) -> Vec<Line> {
    let n = tones.len();
    // Il segnale d'ingresso: ogni tono A·cos(ωt) è A/2 a +f e A/2 a −f.
    let mut x: Vec<Phasor> = Vec::new();
    for (i, t) in tones.iter().enumerate() {
        let a = dbm_to_amplitude(t.dbm) / 2.0;
        for s in [1, -1] {
            let mut mix = vec![0; n];
            mix[i] = s;
            x.push(Phasor {
                f: s as f64 * t.f,
                c: Complex::from(a),
                mix,
                lo: 0,
            });
        }
    }
    let mut y = match amp {
        None => x,
        Some(a) => {
            let a1 = 10f64.powf(a.gain_db / 20.0);
            let a_ip3 = dbm_to_amplitude(a.iip3_dbm);
            let a_ip2 = dbm_to_amplitude(a.iip2_dbm);
            let a3 = -4.0 / 3.0 * a1 / (a_ip3 * a_ip3);
            let a2 = a1 / a_ip2;
            let x2 = convolve(&x, &x);
            let x3 = convolve(&x2, &x);
            let mut all: Vec<Phasor> = Vec::new();
            all.extend(x.iter().cloned().map(|mut p| {
                p.c = p.c * a1;
                p
            }));
            all.extend(x2.into_iter().map(|mut p| {
                p.c = p.c * a2;
                p
            }));
            all.extend(x3.into_iter().map(|mut p| {
                p.c = p.c * a3;
                p
            }));
            merge(all)
        }
    };
    if let Some(m) = mixer {
        let k = 10f64.powf(m.gain_db / 20.0);
        let mut shifted = Vec::new();
        for p in &y {
            for s in [1, -1] {
                shifted.push(Phasor {
                    f: p.f + s as f64 * m.lo,
                    c: p.c * k,
                    mix: p.mix.clone(),
                    lo: p.lo + s,
                });
            }
        }
        let leak = dbm_to_amplitude(m.lo_leak_dbm) / 2.0;
        for s in [1, -1] {
            shifted.push(Phasor {
                f: s as f64 * m.lo,
                c: Complex::from(leak),
                mix: vec![0; n],
                lo: s,
            });
        }
        y = merge(shifted);
    }
    // Un segnale reale ha i fasori a +f e −f coniugati: basta tenere quelli a f > 0 e
    // raddoppiarne l'ampiezza. I prodotti con la stessa combinazione di toni sono già
    // sommati (per esempio f1 e il suo contributo del terzo ordine, che lo comprime);
    // combinazioni diverse alla stessa frequenza restano righe separate, perché in generale
    // vengono da segnali diversi e non hanno una fase in comune.
    let lines: Vec<(f64, Complex, Vec<i32>, i32)> = y
        .into_iter()
        .filter(|p| p.f > 1e-3)
        .map(|p| (p.f, p.c, p.mix, p.lo))
        .collect();
    lines
        .into_iter()
        .filter_map(|(f, c, mix, lo)| {
            let amp = 2.0 * c.abs();
            let dbm = amplitude_to_dbm(amp);
            (dbm > floor_dbm).then(|| Line {
                f,
                dbm,
                // L'LO non conta: f1−LO è il segnale utile convertito, di primo ordine.
                order: mix.iter().map(|m| m.unsigned_abs()).sum::<u32>(),
                label: label(&mix, lo),
            })
        })
        .filter(|l| l.f > 0.0)
        .collect()
}

/// Il rumore termico (dBm) in una banda `rbw` (Hz), all'uscita di una catena con guadagno
/// `gain_db` e cifra di rumore `nf_db`: −174 dBm/Hz + 10·log10(RBW) + NF + G.
pub fn noise_floor_dbm(rbw: f64, nf_db: f64, gain_db: f64) -> f64 {
    -174.0 + 10.0 * rbw.max(1.0).log10() + nf_db + gain_db
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(lines: &[Line], f: f64) -> &Line {
        lines
            .iter()
            .find(|l| (l.f - f).abs() < 1.0)
            .unwrap_or_else(|| panic!("manca la riga a {f} Hz"))
    }

    #[test]
    fn conversione_dbm() {
        assert!((dbm_to_amplitude(10.0) - 1.0).abs() < 1e-12);
        assert!((amplitude_to_dbm(1.0) - 10.0).abs() < 1e-12);
    }

    #[test]
    fn intermodulazione_del_terzo_ordine() {
        // Due toni a −30 dBm, guadagno 15 dB, IIP3 −5 dBm: i prodotti 2f1−f2 escono a
        // Pout − 2·(IIP3 − Pin) = −15 − 50 = −65 dBm (la regola del 3:1).
        let tones = [
            Tone {
                f: 2440e6,
                dbm: -30.0,
            },
            Tone {
                f: 2441e6,
                dbm: -30.0,
            },
        ];
        let amp = Amplifier {
            gain_db: 15.0,
            iip3_dbm: -5.0,
            iip2_dbm: 100.0,
            nf_db: 1.0,
        };
        let lines = output(&tones, Some(&amp), None, -200.0);
        let f1 = find(&lines, 2440e6);
        // Il termine del terzo ordine comprime appena la fondamentale (meno di 0,1 dB).
        assert!((f1.dbm - -15.0).abs() < 0.1, "fondamentale {}", f1.dbm);
        let im3 = find(&lines, 2439e6);
        assert_eq!(im3.label, "2f1−f2");
        assert_eq!(im3.order, 3);
        assert!((im3.dbm - -65.0).abs() < 0.01, "IM3 {}", im3.dbm);
        let im3b = find(&lines, 2442e6);
        assert_eq!(im3b.label, "2f2−f1");
        assert!((im3b.dbm - -65.0).abs() < 0.01);
        // Ci sono anche le armoniche terze.
        find(&lines, 3.0 * 2440e6);
    }

    #[test]
    fn seconda_armonica_da_iip2() {
        // Un tono a Pin: la seconda armonica è a Pout − (IIP2 − Pin) − 6 dB.
        let amp = Amplifier {
            gain_db: 10.0,
            iip3_dbm: 100.0,
            iip2_dbm: 20.0,
            nf_db: 1.0,
        };
        let lines = output(&[Tone { f: 1e9, dbm: -10.0 }], Some(&amp), None, -200.0);
        let h2 = find(&lines, 2e9);
        assert_eq!(h2.label, "2f1");
        assert!((h2.dbm - (0.0 - 30.0 - 6.02)).abs() < 0.01, "H2 {}", h2.dbm);
    }

    #[test]
    fn il_mixer_sposta_e_crea_l_immagine() {
        let mixer = Mixer {
            lo: 2400e6,
            gain_db: -6.0,
            lo_leak_dbm: -40.0,
        };
        let tones = [Tone {
            f: 2440e6,
            dbm: -50.0,
        }];
        let lines = output(&tones, None, Some(&mixer), -200.0);
        let fi = find(&lines, 40e6);
        assert_eq!(fi.label, "f1−LO");
        assert!((fi.dbm - -56.0).abs() < 1e-9);
        let sum = find(&lines, 4840e6);
        assert_eq!(sum.label, "f1+LO");
        let lo = find(&lines, 2400e6);
        assert!((lo.dbm - -40.0).abs() < 1e-9);
        // Un tono alla frequenza immagine (2·LO − f) finisce sulla stessa IF.
        let image = [Tone {
            f: 2360e6,
            dbm: -50.0,
        }];
        let lines = output(&image, None, Some(&mixer), -200.0);
        assert!((find(&lines, 40e6).dbm - -56.0).abs() < 1e-9);
    }

    #[test]
    fn rumore_termico() {
        assert!((noise_floor_dbm(1e6, 0.0, 0.0) - -114.0).abs() < 1e-9);
    }
}
