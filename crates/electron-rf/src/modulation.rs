//! Modulazioni analogiche e digitali su un canale con rumore bianco gaussiano (AWGN).
//!
//! Per le digitali: la probabilità d'errore sul bit in funzione di Eb/N0, l'Eb/N0 che
//! serve per una data BER, la banda occupata e l'efficienza spettrale. Per le analogiche:
//! il rapporto segnale/rumore all'uscita del demodulatore in funzione di quello
//! all'ingresso, con la soglia della FM. E la capacità di Shannon, il limite che nessuna
//! modulazione può superare.

use crate::propagation::q;

/// Una modulazione digitale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Digital {
    /// On-off keying con rivelatore d'inviluppo (non coerente).
    Ook,
    /// FSK binaria non coerente (discriminatore o due filtri).
    Fsk,
    /// FSK gaussiana con indice 0,5 (Bluetooth LE): come la FSK non coerente.
    Gfsk,
    /// PSK differenziale binaria.
    Dbpsk,
    Bpsk,
    Qpsk,
    /// PSK a `M` fasi (M = 8, 16).
    Psk(u32),
    /// QAM quadrata a `M` punti (16, 64, 256, 1024).
    Qam(u32),
    /// `M` simboli ortogonali con rivelazione non coerente: la O-QPSK a spettro espanso
    /// dell'802.15.4 (M = 16) e i chirp della LoRa (M = 2^SF).
    Orthogonal(u32),
    /// OFDM con sottoportanti in QAM a `M` punti (M = 4 vuol dire QPSK).
    Ofdm(u32),
}

impl Digital {
    pub fn label(&self) -> String {
        match *self {
            Digital::Ook => "OOK (ASK on-off)".into(),
            Digital::Fsk => "2-FSK non coerente".into(),
            Digital::Gfsk => "GFSK (h = 0,5)".into(),
            Digital::Dbpsk => "DBPSK".into(),
            Digital::Bpsk => "BPSK".into(),
            Digital::Qpsk => "QPSK".into(),
            Digital::Psk(m) => format!("{m}-PSK"),
            Digital::Qam(m) => format!("{m}-QAM"),
            Digital::Orthogonal(m) => format!("{m}-ortogonale non coerente"),
            Digital::Ofdm(2) => "OFDM con BPSK".into(),
            Digital::Ofdm(4) => "OFDM con QPSK".into(),
            Digital::Ofdm(m) => format!("OFDM con {m}-QAM"),
        }
    }

    /// I bit per simbolo.
    pub fn bits(&self) -> f64 {
        match *self {
            Digital::Ook | Digital::Fsk | Digital::Gfsk | Digital::Dbpsk | Digital::Bpsk => 1.0,
            Digital::Qpsk => 2.0,
            Digital::Psk(m) | Digital::Qam(m) | Digital::Orthogonal(m) | Digital::Ofdm(m) => {
                (m as f64).log2()
            }
        }
    }

    /// Bit al secondo per hertz di banda occupata (banda a −20 dB circa, con il roll-off
    /// tipico dei filtri reali).
    pub fn efficiency(&self) -> f64 {
        match *self {
            // OOK e BPSK: lobo principale 2/T, con filtraggio circa 1,5/T.
            Digital::Ook | Digital::Dbpsk | Digital::Bpsk => 1.0 / 1.5,
            // FSK con deviazione pari al bit rate: regola di Carson ≈ 2·Rb.
            Digital::Fsk => 0.5,
            // BLE: 1 Mbit/s in un canale di 1 MHz a −20 dB (2 MHz di passo).
            Digital::Gfsk => 1.0,
            Digital::Qpsk | Digital::Psk(_) | Digital::Qam(_) => self.bits() / 1.35,
            // M chip o M frequenze per log2(M) bit.
            Digital::Orthogonal(m) => self.bits() / m as f64,
            // 802.11: 48 sottoportanti di dati su 64 e prefisso ciclico di 0,8 µs su 4 µs.
            Digital::Ofdm(_) => self.bits() * 48.0 / 64.0 * 0.8,
        }
    }

    /// La probabilità d'errore sul bit con Eb/N0 lineare.
    pub fn ber(&self, ebn0: f64) -> f64 {
        let g = ebn0.max(0.0);
        let p = match *self {
            // Rivelatore d'inviluppo, energia media per bit Eb: ½·e^(−Eb/2N0) è la stima
            // per SNR alto.
            Digital::Ook | Digital::Fsk | Digital::Gfsk => 0.5 * (-g / 2.0).exp(),
            Digital::Dbpsk => 0.5 * (-g).exp(),
            Digital::Bpsk | Digital::Qpsk | Digital::Ofdm(2) | Digital::Ofdm(4) => {
                q((2.0 * g).sqrt())
            }
            Digital::Psk(m) => {
                let k = (m as f64).log2();
                (2.0 / k) * q((2.0 * k * g).sqrt() * (std::f64::consts::PI / m as f64).sin())
            }
            Digital::Qam(m) | Digital::Ofdm(m) => qam_ber(m, g),
            Digital::Orthogonal(m) => orthogonal_ber(m, g),
        };
        p.clamp(0.0, 0.5)
    }

    /// L'Eb/N0 (dB) che dà la BER voluta, per bisezione.
    pub fn ebn0_for(&self, ber: f64) -> f64 {
        let (mut lo, mut hi) = (-10.0f64, 60.0f64);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if self.ber(db_to_lin(mid)) > ber {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    /// Il rapporto segnale/rumore (dB) nella banda occupata che serve per la BER voluta:
    /// SNR = Eb/N0 · Rb/B.
    pub fn snr_for(&self, ber: f64) -> f64 {
        self.ebn0_for(ber) + 10.0 * self.efficiency().log10()
    }

    /// Se il ricevitore ha bisogno della fase della portante (coerente).
    pub fn coherent(&self) -> bool {
        !matches!(
            self,
            Digital::Ook | Digital::Fsk | Digital::Gfsk | Digital::Dbpsk | Digital::Orthogonal(_)
        )
    }

    /// Se l'ampiezza porta informazione: serve un amplificatore lineare, con il PA lontano
    /// dalla compressione (back-off).
    pub fn needs_linear_pa(&self) -> bool {
        matches!(self, Digital::Ook | Digital::Qam(_) | Digital::Ofdm(_))
    }

    /// Il back-off consigliato del PA (dB sotto P1dB) per non deformare la costellazione.
    pub fn pa_backoff_db(&self) -> f64 {
        match *self {
            Digital::Ofdm(m) => 6.0 + (m as f64).log2() * 0.5,
            Digital::Qam(m) => 3.0 + (m as f64).log2() * 0.5,
            Digital::Qpsk | Digital::Bpsk | Digital::Psk(_) => 1.0,
            _ => 0.0,
        }
    }

    /// Le modulazioni da confrontare nel grafico della BER.
    pub const CURVES: [Digital; 10] = [
        Digital::Ook,
        Digital::Fsk,
        Digital::Dbpsk,
        Digital::Bpsk,
        Digital::Psk(8),
        Digital::Qam(16),
        Digital::Qam(64),
        Digital::Qam(256),
        Digital::Orthogonal(16),
        Digital::Orthogonal(128),
    ];
}

/// BER della QAM quadrata con codifica di Gray.
fn qam_ber(m: u32, g: f64) -> f64 {
    let mf = m as f64;
    let k = mf.log2();
    (4.0 / k) * (1.0 - 1.0 / mf.sqrt()) * q((3.0 * k * g / (mf - 1.0)).sqrt())
}

/// BER di M segnali ortogonali con rivelazione non coerente (somma esatta a segni
/// alterni, calcolata in logaritmi per M grandi).
fn orthogonal_ber(m: u32, g: f64) -> f64 {
    let k = (m as f64).log2();
    let es = k * g;
    if m > 64 {
        // Per M grandi la somma alterna perde precisione: maggiorante dell'unione
        // (M − 1)/2 · e^(−Es/2), con lo stesso andamento. Il fattore M/(2(M−1)) porta
        // dalla probabilità sul simbolo a quella sul bit.
        let ps = ((m - 1) as f64 / 2.0 * (-es / 2.0).exp()).min(1.0);
        return ps * (m as f64 / 2.0) / (m as f64 - 1.0);
    }
    let mut ps = 0.0;
    let mut binom = 1.0; // C(M−1, n)
    for n in 1..m {
        binom *= (m - n) as f64 / n as f64;
        let sign = if n % 2 == 1 { 1.0 } else { -1.0 };
        let nf = n as f64;
        ps += sign * binom / (nf + 1.0) * (-nf / (nf + 1.0) * es).exp();
    }
    let ps = ps.clamp(0.0, 1.0);
    ps * (m as f64 / 2.0) / (m as f64 - 1.0)
}

/// Una modulazione analogica di un segnale (voce, musica) di banda `W`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Analog {
    /// AM a doppia banda con portante, indice di modulazione `m`.
    Am { m: f64 },
    /// Doppia banda a portante soppressa.
    Dsb,
    /// Banda laterale unica.
    Ssb,
    /// FM con indice `beta` = deviazione / W.
    Fm { beta: f64 },
}

impl Analog {
    pub fn label(&self) -> String {
        match *self {
            Analog::Am { m } => format!("AM (m = {})", fmt1(m)),
            Analog::Dsb => "DSB-SC".into(),
            Analog::Ssb => "SSB".into(),
            Analog::Fm { beta } => format!("FM (β = {})", fmt1(beta)),
        }
    }

    /// La banda occupata (Hz) per un messaggio di banda `w`.
    pub fn bandwidth(&self, w: f64) -> f64 {
        match *self {
            Analog::Am { .. } | Analog::Dsb => 2.0 * w,
            Analog::Ssb => w,
            // Regola di Carson.
            Analog::Fm { beta } => 2.0 * (beta + 1.0) * w,
        }
    }

    /// SNR in uscita (lineare) dato γ = S/(N0·W), il rapporto di riferimento in banda base.
    /// Per la FM con modulante sinusoidale si usa la formula con la soglia (scatti):
    /// SNR = 1,5·β²·γ / (1 + (12β/π)·γ·e^(−γ/(2(β+1)))).
    pub fn output_snr(&self, gamma: f64) -> f64 {
        match *self {
            Analog::Am { m } => {
                // Rivelatore d'inviluppo, sopra soglia.
                let eff = m * m / (2.0 + m * m);
                eff * gamma
            }
            Analog::Dsb | Analog::Ssb => gamma,
            Analog::Fm { beta } => {
                let clicks = 12.0 * beta / std::f64::consts::PI
                    * gamma
                    * (-gamma / (2.0 * (beta + 1.0))).exp();
                1.5 * beta * beta * gamma / (1.0 + clicks)
            }
        }
    }

    /// Il γ (dB) che dà l'SNR d'uscita voluto, per bisezione.
    pub fn gamma_for(&self, out_db: f64) -> f64 {
        let (mut lo, mut hi) = (-20.0f64, 100.0f64);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if lin_to_db(self.output_snr(db_to_lin(mid))) < out_db {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    /// Il guadagno sul rumore rispetto alla banda base (dB), sopra soglia.
    pub fn figure_of_merit_db(&self) -> f64 {
        lin_to_db(self.output_snr(1e9) / 1e9)
    }

    /// La soglia della FM: CNR ≈ 10 dB nella banda di Carson, cioè γ ≈ 10 dB · 2(β+1).
    pub fn threshold_gamma_db(&self) -> Option<f64> {
        match *self {
            Analog::Fm { beta } => Some(10.0 + lin_to_db(2.0 * (beta + 1.0))),
            _ => None,
        }
    }
}

fn fmt1(v: f64) -> String {
    let s = format!("{v:.1}").replace('.', ",");
    s.trim_end_matches(",0").to_string()
}

/// La capacità di Shannon (bit/s) di un canale di banda `b` con SNR lineare.
pub fn shannon(b: f64, snr: f64) -> f64 {
    b * (1.0 + snr.max(0.0)).log2()
}

/// L'Eb/N0 minimo (dB) per trasmettere senza errori con efficienza `eta` bit/s/Hz:
/// (2^η − 1)/η. Tende a −1,59 dB quando η → 0.
pub fn shannon_ebn0_db(eta: f64) -> f64 {
    let eta = eta.max(1e-6);
    lin_to_db((2f64.powf(eta) - 1.0) / eta)
}

pub fn db_to_lin(db: f64) -> f64 {
    10f64.powf(db / 10.0)
}

pub fn lin_to_db(x: f64) -> f64 {
    10.0 * x.max(1e-300).log10()
}

/// Il tempo in aria (s) di un pacchetto LoRa (Semtech AN1200.13): fattore di
/// espansione `sf`, banda `bw` Hz, `payload` byte, code rate 4/(4+`cr`), preambolo di 8
/// simboli, intestazione esplicita e CRC.
pub fn lora_time_on_air(sf: u32, bw: f64, payload: u32, cr: u32) -> f64 {
    let t_sym = 2f64.powi(sf as i32) / bw;
    let de = if t_sym > 16e-3 { 1.0 } else { 0.0 };
    let sf_f = sf as f64;
    let num = 8.0 * payload as f64 - 4.0 * sf_f + 28.0 + 16.0;
    let den = 4.0 * (sf_f - 2.0 * de);
    let n_payload = 8.0 + ((num / den).ceil() * (cr as f64 + 4.0)).max(0.0);
    (8.0 + 4.25 + n_payload) * t_sym
}

/// Il bit rate utile della LoRa: SF·BW/2^SF · 4/(4+cr).
pub fn lora_bit_rate(sf: u32, bw: f64, cr: u32) -> f64 {
    sf as f64 * bw / 2f64.powi(sf as i32) * 4.0 / (4.0 + cr as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bpsk_a_9_6_db() {
        // BER 10⁻⁵ con BPSK: Eb/N0 = 9,6 dB.
        let e = Digital::Bpsk.ebn0_for(1e-5);
        assert!((e - 9.6).abs() < 0.1, "{e}");
        // QPSK uguale per bit.
        assert!((Digital::Qpsk.ebn0_for(1e-5) - e).abs() < 1e-6);
    }

    #[test]
    fn qam_più_punti_più_eb_n0() {
        let a = Digital::Qam(16).ebn0_for(1e-5);
        let b = Digital::Qam(64).ebn0_for(1e-5);
        assert!((a - 13.4).abs() < 0.3, "16-QAM {a}");
        assert!((b - 17.8).abs() < 0.4, "64-QAM {b}");
    }

    #[test]
    fn fsk_non_coerente() {
        // 2-FSK non coerente a 10⁻⁵: 13,4 dB.
        let e = Digital::Fsk.ebn0_for(1e-5);
        assert!((e - 13.4).abs() < 0.1, "{e}");
    }

    #[test]
    fn ortogonali_coerenti_con_la_somma() {
        // M = 2 deve coincidere con la FSK non coerente.
        let a = orthogonal_ber(2, 10.0);
        let b = 0.5 * (-5.0f64).exp();
        assert!((a - b).abs() < 1e-12);
        // Più simboli, meno Eb/N0.
        assert!(Digital::Orthogonal(16).ebn0_for(1e-5) < Digital::Fsk.ebn0_for(1e-5));
    }

    #[test]
    fn lora_snr_come_semtech() {
        // SF7 e SF12 a 125 kHz: −7,5 e −20 dB di SNR nel datasheet.
        for (sf, want) in [(7u32, -7.5), (12u32, -20.0)] {
            let m = Digital::Orthogonal(1 << sf);
            let rb = lora_bit_rate(sf, 125e3, 1);
            let snr = m.ebn0_for(1e-5) + lin_to_db(rb / 125e3);
            assert!((snr - want).abs() < 2.5, "SF{sf}: {snr}");
        }
    }

    #[test]
    fn shannon_limite() {
        assert!((shannon_ebn0_db(1e-6) + 1.59).abs() < 0.01);
        assert!((shannon_ebn0_db(1.0) - 0.0).abs() < 1e-9);
        assert!((shannon(1e6, 1.0) - 1e6).abs() < 1e-6);
    }

    #[test]
    fn fm_migliora_sopra_soglia() {
        let fm = Analog::Fm { beta: 5.0 };
        // 1,5·25 = 37,5 → 15,7 dB sopra la banda base.
        assert!((fm.figure_of_merit_db() - 15.74).abs() < 0.05);
        // Sotto soglia crolla.
        let below = lin_to_db(fm.output_snr(db_to_lin(10.0)));
        assert!(below < 10.0 + 15.74 - 3.0, "{below}");
        let am = Analog::Am { m: 1.0 };
        assert!((am.figure_of_merit_db() + 4.77).abs() < 0.01);
    }

    #[test]
    fn lora_tempo_in_aria() {
        // SF12, 125 kHz, 20 byte, CR 4/5: circa 1,3 s (calcolatore Semtech: 1318,9 ms).
        let t = lora_time_on_air(12, 125e3, 20, 1);
        assert!((t - 1.3189).abs() < 0.01, "{t}");
        // SF7: 56,6 ms.
        let t7 = lora_time_on_air(7, 125e3, 20, 1);
        assert!((t7 - 0.0566).abs() < 0.002, "{t7}");
    }
}
