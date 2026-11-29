//! Protezioni: interruttori magnetotermici (curve B, C, D), fusibili gG, differenziali e
//! selettività tra due protezioni in serie.
//!
//! Le caratteristiche tempo-corrente sono fasce: la norma dà i punti in cui l'interruttore
//! non deve intervenire e quelli in cui deve. Qui le fasce passano per i punti della
//! CEI EN 60898-1 (1,13, 1,45 e 2,55 In e le soglie magnetiche) e tra un punto e l'altro
//! seguono l'andamento tipico dei cataloghi, interpolato in scala logaritmica. Il bordo
//! inferiore della fascia termica è quello tipico dei cataloghi, più alto del minimo di
//! norma (1 s a 2,55 In): con il minimo di norma nessuna coppia di interruttori
//! risulterebbe selettiva nel campo dei sovraccarichi.

/// La curva magnetica di un interruttore modulare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// Intervento magnetico tra 3 e 5 In: linee lunghe, carichi resistivi, generatori.
    B,
    /// Tra 5 e 10 In: uso generale, illuminazione e prese.
    C,
    /// Tra 10 e 20 In: motori e trasformatori con forti correnti di spunto.
    D,
}

impl Curve {
    pub const ALL: [Curve; 3] = [Curve::B, Curve::C, Curve::D];

    /// Soglie magnetiche minima e massima, in multipli di In.
    pub fn magnetic(&self) -> (f64, f64) {
        match self {
            Curve::B => (3.0, 5.0),
            Curve::C => (5.0, 10.0),
            Curve::D => (10.0, 20.0),
        }
    }
}

/// Una protezione contro le sovracorrenti.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Device {
    /// Interruttore magnetotermico con corrente nominale In.
    Breaker { rating: f64, curve: Curve },
    /// Fusibile gG (uso generale) con corrente nominale In.
    Fuse { rating: f64 },
}

/// Correnti nominali degli interruttori modulari.
pub const BREAKER_RATINGS: [f64; 10] = [6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0];

/// Correnti nominali dei fusibili gG.
pub const FUSE_RATINGS: [f64; 15] = [
    2.0, 4.0, 6.0, 10.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0,
];

/// Interpolazione lineare in log-log su una tabella (x crescenti). Fuori dalla tabella si
/// prolunga l'ultimo tratto.
fn loglog(table: &[(f64, f64)], x: f64) -> f64 {
    let lx = x.max(1e-12).ln();
    let n = table.len();
    let i = table
        .iter()
        .position(|(a, _)| *a > x)
        .unwrap_or(n - 1)
        .clamp(1, n - 1);
    let (x0, y0) = table[i - 1];
    let (x1, y1) = table[i];
    let t = (lx - x0.ln()) / (x1.ln() - x0.ln());
    (y0.ln() + t * (y1.ln() - y0.ln())).exp()
}

/// Tempo che indica "non interviene": oltre un'ora la curva si considera infinita.
pub const NEVER: f64 = f64::INFINITY;

/// Tempo di intervento magnetico (istantaneo).
const INSTANT_MAX: f64 = 0.1;
const INSTANT_MIN: f64 = 0.005;

impl Device {
    pub fn rating(&self) -> f64 {
        match self {
            Device::Breaker { rating, .. } | Device::Fuse { rating } => *rating,
        }
    }

    /// La corrente convenzionale di intervento I2 (entro un'ora): 1,45 In per gli
    /// interruttori, 1,6 In per i fusibili gG.
    pub fn conventional_trip(&self) -> f64 {
        match self {
            Device::Breaker { rating, .. } => 1.45 * rating,
            Device::Fuse { rating } => 1.6 * rating,
        }
    }

    /// Il tempo minimo prima del quale la protezione non interviene, con la corrente `i`.
    pub fn min_time(&self, i: f64) -> f64 {
        let x = i / self.rating();
        match self {
            Device::Breaker { curve, .. } => {
                if x <= 1.13 {
                    return NEVER;
                }
                let (m_min, _) = curve.magnetic();
                if x >= m_min {
                    return INSTANT_MIN;
                }
                loglog(
                    &[
                        (1.13, 3600.0),
                        (1.45, 1200.0),
                        (2.0, 120.0),
                        (2.55, 30.0),
                        (5.0, 4.0),
                        (20.0, 0.3),
                    ],
                    x,
                )
            }
            Device::Fuse { .. } => {
                if x <= 1.25 {
                    return NEVER;
                }
                0.5 * Self::fuse_time(x)
            }
        }
    }

    /// Il tempo massimo entro cui la protezione interviene sicuramente.
    pub fn max_time(&self, i: f64) -> f64 {
        let x = i / self.rating();
        match self {
            Device::Breaker { curve, .. } => {
                if x < 1.45 {
                    return NEVER;
                }
                let (_, m_max) = curve.magnetic();
                if x >= m_max {
                    return INSTANT_MAX.min(loglog(&[(1.0, 0.1), (100.0, 0.01)], x / m_max));
                }
                loglog(
                    &[
                        (1.45, 3600.0),
                        (2.55, 60.0),
                        (4.0, 15.0),
                        (6.0, 7.0),
                        (10.0, 3.0),
                        (20.0, 1.0),
                    ],
                    x,
                )
            }
            Device::Fuse { .. } => {
                if x < 1.6 {
                    return NEVER;
                }
                Self::fuse_time(x)
            }
        }
    }

    /// Curva tipica di fusione di un gG, in multipli di In.
    fn fuse_time(x: f64) -> f64 {
        loglog(
            &[
                (1.6, 3600.0),
                (2.0, 300.0),
                (3.0, 25.0),
                (4.0, 7.0),
                (5.0, 3.0),
                (6.0, 1.5),
                (8.0, 0.5),
                (10.0, 0.2),
                (15.0, 0.05),
                (20.0, 0.02),
                (30.0, 0.006),
            ],
            x,
        )
        .max(0.002)
    }

    /// La corrente oltre la quale l'intervento è entro 0,1 s (istantaneo per un
    /// interruttore): serve per la protezione contro i contatti indiretti nei sistemi TN
    /// e per il corto circuito in fondo alla linea.
    pub fn instant_current(&self) -> f64 {
        match self {
            Device::Breaker { rating, curve } => rating * curve.magnetic().1,
            Device::Fuse { rating } => rating * 10.0,
        }
    }
}

/// La selettività tra una protezione a monte e una a valle: fino a quale corrente
/// interviene solo quella a valle. `None` se è selettiva su tutto l'intervallo provato
/// (fino a `i_max`).
pub fn selectivity_limit(upstream: &Device, downstream: &Device, i_max: f64) -> Option<f64> {
    // Si cerca la prima corrente in cui la monte può intervenire prima che la valle
    // abbia certamente finito.
    let start = downstream.rating() * 1.5;
    let steps = 600;
    let ratio = (i_max / start).max(1.0);
    for k in 0..=steps {
        let i = start * ratio.powf(k as f64 / steps as f64);
        let down = downstream.max_time(i);
        let up = upstream.min_time(i);
        if up <= down {
            return Some(i);
        }
    }
    None
}

/// Il tipo di differenziale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RcdKind {
    /// Generale: interviene subito.
    General,
    /// Selettivo (S): ritardato, per stare a monte di un altro differenziale.
    Selective,
}

/// Tempi massimi di intervento di un differenziale (CEI EN 61008/61009) con la corrente
/// di guasto `i` rispetto alla soglia `idn`. `None` sotto la soglia: tra 0,5 e 1 IΔn
/// l'intervento non è garantito.
pub fn rcd_max_time(kind: RcdKind, idn: f64, i: f64) -> Option<f64> {
    let x = i / idn;
    if x < 1.0 {
        return None;
    }
    Some(match (kind, x >= 5.0, x >= 2.0) {
        (RcdKind::General, true, _) => 0.04,
        (RcdKind::General, false, true) => 0.15,
        (RcdKind::General, false, false) => 0.3,
        (RcdKind::Selective, true, _) => 0.15,
        (RcdKind::Selective, false, true) => 0.2,
        (RcdKind::Selective, false, false) => 0.5,
    })
}

/// La resistenza di terra massima in un sistema TT: RA·IΔn ≤ 50 V (CEI 64-8, 413.1.4).
pub fn max_earth_resistance(idn: f64) -> f64 {
    50.0 / idn
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mcb(rating: f64, curve: Curve) -> Device {
        Device::Breaker { rating, curve }
    }

    #[test]
    fn i_punti_della_norma() {
        let d = mcb(16.0, Curve::C);
        assert_eq!(d.min_time(1.13 * 16.0), NEVER);
        assert!((d.max_time(1.45 * 16.0) - 3600.0).abs() < 1e-6);
        let t = d.max_time(2.55 * 16.0);
        assert!((t - 60.0).abs() < 1e-6);
        // La norma chiede almeno 1 s a 2,55 In; i cataloghi stanno ben sopra.
        assert!(d.min_time(2.55 * 16.0) >= 1.0);
        // Sotto la soglia magnetica minima non interviene subito, sopra la massima sì.
        assert!(d.min_time(4.9 * 16.0) > 0.1);
        assert!(d.max_time(10.0 * 16.0) <= 0.1);
    }

    #[test]
    fn la_fascia_e_ordinata() {
        for c in Curve::ALL {
            let d = mcb(10.0, c);
            for k in 1..200 {
                let i = 10.0 * (1.2 + k as f64 * 0.2);
                assert!(d.min_time(i) <= d.max_time(i), "{c:?} a {i} A");
            }
        }
        let f = Device::Fuse { rating: 25.0 };
        for k in 1..200 {
            let i = 25.0 * (1.7 + k as f64 * 0.2);
            assert!(f.min_time(i) <= f.max_time(i));
        }
    }

    #[test]
    fn selettivita_amperometrica() {
        // Un 40 A curva C a monte di un 10 A curva C: selettivo fino alla soglia
        // magnetica minima del 40 A (200 A).
        let lim = selectivity_limit(&mcb(40.0, Curve::C), &mcb(10.0, Curve::C), 10_000.0)
            .expect("non è selettivo all'infinito");
        assert!((lim - 200.0).abs() < 10.0, "{lim}");
        // Due interruttori uguali non sono selettivi.
        let same = selectivity_limit(&mcb(16.0, Curve::C), &mcb(16.0, Curve::C), 10_000.0);
        assert!(same.unwrap() < 30.0);
    }

    #[test]
    fn differenziale_e_terra() {
        assert_eq!(rcd_max_time(RcdKind::General, 0.03, 0.01), None);
        assert_eq!(rcd_max_time(RcdKind::General, 0.03, 0.15), Some(0.04));
        assert!((max_earth_resistance(0.03) - 1666.7).abs() < 0.1);
    }
}
