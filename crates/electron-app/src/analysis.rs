//! Calcoli degli strumenti: FFT delle tracce dell'oscilloscopio e sweep DC di un
//! parametro.

use electron_core::{ComponentId, Netlist, Point, Schematic};

/// Spettro di un segnale campionato in modo non uniforme.
pub struct Spectrum {
    /// Frequenze (Hz), dalla prima diversa da zero fino a metà della frequenza di
    /// campionamento.
    pub frequencies: Vec<f64>,
    /// Ampiezza di picco di ogni componente, in volt.
    pub amplitudes: Vec<f64>,
    /// Risoluzione vera (1 / durata analizzata): due righe più vicine di così non si
    /// distinguono. Il grafico è più fitto perché il segnale è allungato con zeri.
    pub resolution: f64,
    /// Valore medio (componente continua) del tratto analizzato.
    pub mean: f64,
}

impl Spectrum {
    /// Ampiezze in dBV (0 dBV = 1 V di picco).
    pub fn dbv(&self) -> Vec<f64> {
        self.amplitudes
            .iter()
            .map(|a| 20.0 * a.max(1e-12).log10())
            .collect()
    }

    /// Frequenza e ampiezza della componente più forte (la fondamentale).
    pub fn fundamental(&self) -> Option<(f64, f64)> {
        // Le righe sotto ~1,5 volte la risoluzione sono solo coda della componente continua.
        self.frequencies
            .iter()
            .zip(&self.amplitudes)
            .filter(|(&f, _)| f >= 1.5 * self.resolution)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(&f, &a)| (f, a))
    }

    /// Distorsione armonica totale (dalla 2ª alla 10ª armonica), in percentuale.
    pub fn thd(&self) -> Option<f64> {
        let (f0, a0) = self.fundamental()?;
        // Servono almeno tre periodi per separare la fondamentale dalle armoniche.
        if a0 <= 0.0 || self.frequencies.len() < 2 || f0 < 3.0 * self.resolution {
            return None;
        }
        let df = self.frequencies[1] - self.frequencies[0];
        let reach = ((self.resolution / df).round() as isize).max(1) * 2;
        let mut sum = 0.0;
        for h in 2..=10 {
            let target = f0 * h as f64;
            if target > *self.frequencies.last()? {
                break;
            }
            // Il picco più alto entro ±2 risoluzioni dall'armonica (la finestra allarga
            // i picchi).
            let k = (target / df).round() as isize - 1;
            let peak = (k - reach..=k + reach)
                .filter_map(|j| usize::try_from(j).ok())
                .filter_map(|j| self.amplitudes.get(j))
                .fold(0.0f64, |m, &a| m.max(a));
            sum += peak * peak;
        }
        Some(100.0 * sum.sqrt() / a0)
    }
}

/// FFT complessa radix-2 sul posto (la lunghezza deve essere una potenza di due).
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f64::consts::PI / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (angle * k as f64).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * c - im[b] * s;
                let ti = re[b] * s + im[b] * c;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Spettro della traccia `values` campionata agli istanti `time`, usando solo la parte da
/// `from` (frazione della durata, 0..1) in poi. Il segnale viene ricampionato a passo
/// costante e moltiplicato per una finestra di Hann.
pub fn spectrum(time: &[f64], values: &[f64], from: f64) -> Option<Spectrum> {
    let (&t_first, &t_last) = (time.first()?, time.last()?);
    let t0 = t_first + (t_last - t_first) * from.clamp(0.0, 0.9);
    let start = time.iter().position(|&t| t >= t0)?;
    let samples = time.len() - start;
    if samples < 16 {
        return None;
    }
    let n = samples.next_power_of_two().clamp(16, 1 << 16);
    let span = t_last - time[start];
    if span <= 0.0 {
        return None;
    }
    let dt = span / n as f64;
    // Ricampionamento lineare a passo costante.
    let mut re = Vec::with_capacity(n);
    let mut k = start;
    for i in 0..n {
        let t = time[start] + i as f64 * dt;
        while k + 1 < time.len() && time[k + 1] < t {
            k += 1;
        }
        let v = if k + 1 < time.len() {
            let (ta, tb) = (time[k], time[k + 1]);
            let w = if tb > ta { (t - ta) / (tb - ta) } else { 0.0 };
            values[k] + (values[k + 1] - values[k]) * w.clamp(0.0, 1.0)
        } else {
            values[k]
        };
        re.push(v);
    }
    // Si toglie la media, così la continua non sporca le prime righe.
    let mean = re.iter().sum::<f64>() / n as f64;
    // Finestra di Hann; il fattore di guadagno coerente è 0,5.
    for (i, v) in re.iter_mut().enumerate() {
        *v -= mean;
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos();
        *v *= w;
    }
    // Zeri in coda (×4): righe più fitte, picchi letti con meno errore.
    let padded = (n * 4).min(1 << 18);
    re.resize(padded, 0.0);
    let mut im = vec![0.0; padded];
    fft(&mut re, &mut im);
    let df = 1.0 / (padded as f64 * dt);
    let scale = 2.0 / (n as f64 * 0.5);
    let frequencies = (1..padded / 2).map(|k| k as f64 * df).collect();
    let amplitudes = (1..padded / 2)
        .map(|k| re[k].hypot(im[k]) * scale)
        .collect();
    Some(Spectrum {
        frequencies,
        amplitudes,
        resolution: 1.0 / span,
        mean,
    })
}

/// Misure di una traccia, pesate sul tempo (il passo del transitorio può variare).
pub struct Measures {
    pub mean: f64,
    pub rms: f64,
    pub min: f64,
    pub max: f64,
}

/// Media, valore efficace, minimo e massimo di `values` dalla frazione `from` della
/// durata in poi.
pub fn measure(time: &[f64], values: &[f64], from: f64) -> Option<Measures> {
    let (&t_first, &t_last) = (time.first()?, time.last()?);
    let t0 = t_first + (t_last - t_first) * from.clamp(0.0, 0.99);
    let start = time.iter().position(|&t| t >= t0)?;
    let (mut area, mut square, mut span) = (0.0, 0.0, 0.0);
    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in start..values.len() {
        min = min.min(values[i]);
        max = max.max(values[i]);
        if i > start {
            let dt = time[i] - time[i - 1];
            let (a, b) = (values[i - 1], values[i]);
            area += (a + b) / 2.0 * dt;
            square += (a * a + a * b + b * b) / 3.0 * dt;
            span += dt;
        }
    }
    (span > 0.0).then(|| Measures {
        mean: area / span,
        rms: (square / span).sqrt(),
        min,
        max,
    })
}

/// Risultato di uno sweep DC: per ogni valore del parametro, la tensione in ogni punto
/// richiesto (NaN dove il circuito non ha soluzione).
pub struct Sweep {
    pub values: Vec<f64>,
    pub voltages: Vec<Vec<f64>>,
}

/// Fa variare il parametro `field` del componente `id` da `start` a `stop` in `points`
/// passi (logaritmici se `log`), e legge la tensione nei punti `probes`.
pub fn dc_sweep(
    schematic: &Schematic,
    id: ComponentId,
    field: usize,
    (start, stop, points): (f64, f64, usize),
    log: bool,
    probes: &[Point],
) -> Result<Sweep, String> {
    if points < 2 {
        return Err("servono almeno 2 punti".into());
    }
    if log && (start <= 0.0 || stop <= 0.0) {
        return Err("con la scala logaritmica gli estremi devono essere positivi".into());
    }
    let mut out = Sweep {
        values: Vec::with_capacity(points),
        voltages: vec![Vec::with_capacity(points); probes.len()],
    };
    for i in 0..points {
        let k = i as f64 / (points - 1) as f64;
        let value = if log {
            start * (stop / start).powf(k)
        } else {
            start + (stop - start) * k
        };
        let mut s = schematic.clone();
        let Some(c) = s.component_mut(id) else {
            return Err("il componente non esiste più".into());
        };
        crate::parts::set_field(&mut c.kind, field, value);
        let reading = Netlist::from_schematic(&s)
            .map_err(|e| e.to_string())
            .and_then(|n| {
                electron_sim::operating_point(&n)
                    .map(|op| (n, op))
                    .map_err(|e| e.to_string())
            });
        out.values.push(value);
        for (j, &p) in probes.iter().enumerate() {
            let v = match &reading {
                Ok((n, op)) => {
                    crate::App::node_in(n, &s, p).map_or(f64::NAN, |node| op.voltage(node))
                }
                Err(_) => f64::NAN,
            };
            out.voltages[j].push(v);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spettro_di_una_sinusoide_con_seconda_armonica() {
        // 1 V a 1 kHz più 0,1 V a 2 kHz: THD del 10%.
        let n = 8192;
        let time: Vec<f64> = (0..n).map(|i| i as f64 * 1e-6).collect();
        let w = 2.0 * std::f64::consts::PI * 1e3;
        let values: Vec<f64> = time
            .iter()
            .map(|&t| (w * t).sin() + 0.1 * (2.0 * w * t).sin())
            .collect();
        let s = spectrum(&time, &values, 0.0).unwrap();
        let (f0, a0) = s.fundamental().unwrap();
        assert!((f0 - 1e3).abs() < 30.0, "f0 = {f0}");
        assert!((a0 - 1.0).abs() < 0.02, "ampiezza {a0}");
        let thd = s.thd().unwrap();
        assert!((thd - 10.0).abs() < 0.3, "THD = {thd}%");
    }

    #[test]
    fn la_continua_non_conta_come_fondamentale() {
        // 5 V di continua più 0,5 V a 50 Hz, passo non uniforme come nel transitorio.
        let mut time = Vec::new();
        let mut t = 0.0;
        while t < 0.2 {
            time.push(t);
            t += if time.len() % 2 == 0 { 30e-6 } else { 70e-6 };
        }
        let w = 2.0 * std::f64::consts::PI * 50.0;
        let values: Vec<f64> = time.iter().map(|&t| 5.0 + 0.5 * (w * t).sin()).collect();
        let s = spectrum(&time, &values, 0.0).unwrap();
        assert!((s.mean - 5.0).abs() < 0.01, "media {}", s.mean);
        let (f0, a0) = s.fundamental().unwrap();
        assert!((f0 - 50.0).abs() < 2.0, "f0 = {f0}");
        assert!((a0 - 0.5).abs() < 0.01, "ampiezza {a0}");
        assert!(s.thd().unwrap() < 0.5);
        // Con un periodo e mezzo la THD non si può misurare.
        let short = spectrum(&time, &values, 0.85).unwrap();
        assert!(short.thd().is_none());
    }

    #[test]
    fn misure_di_una_sinusoide_con_continua() {
        // 2 V di continua più 1 V di picco: media 2, RMS √(4 + 0,5), picco-picco 2.
        let time: Vec<f64> = (0..=10_000).map(|i| i as f64 * 1e-6).collect();
        let w = 2.0 * std::f64::consts::PI * 1e3;
        let values: Vec<f64> = time.iter().map(|&t| 2.0 + (w * t).sin()).collect();
        let m = measure(&time, &values, 0.0).unwrap();
        assert!((m.mean - 2.0).abs() < 1e-3, "media {}", m.mean);
        assert!((m.rms - 4.5f64.sqrt()).abs() < 1e-3, "RMS {}", m.rms);
        assert!((m.max - m.min - 2.0).abs() < 1e-3);
    }

    #[test]
    fn sweep_del_resistore_di_un_partitore() {
        // 10 V su 1 kΩ + R2: l'uscita segue 10·R2/(1k + R2).
        let s = (crate::examples::EXAMPLES[0].build)();
        let r2 = s
            .components
            .iter()
            .find(|c| matches!(c.kind, electron_core::ComponentKind::Resistor { resistance } if resistance > 2e3))
            .unwrap()
            .id;
        let out = Point::new(12, 4);
        let sw = dc_sweep(&s, r2, 0, (100.0, 100e3, 13), true, &[out]).unwrap();
        assert_eq!(sw.values.len(), 13);
        for (r, v) in sw.values.iter().zip(&sw.voltages[0]) {
            let expected = 10.0 * r / (1e3 + r);
            assert!(
                (v - expected).abs() < 1e-6,
                "R2 = {r}: {v} invece di {expected}"
            );
        }
        assert!(dc_sweep(&s, r2, 0, (0.0, 1e3, 5), true, &[out]).is_err());
    }
}
