//! Il profilo altimetrico del percorso: si legge da un file GPX o KML (una traccia
//! disegnata da A a B con un programma di cartografia) e si controlla la prima zona di
//! Fresnel punto per punto, con la curvatura della Terra. Dà anche la distanza vera tra
//! le antenne (inclinata) e l'inclinazione da dare a ciascuna.

use electron_rf::propagation;

/// Un profilo: distanza dall'inizio e quota del suolo, in metri.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub name: String,
    pub points: Vec<(f64, f64)>,
    /// Le coordinate (latitudine, longitudine in gradi) di A e di B, se note: danno
    /// l'orientamento delle antenne.
    pub ends: Option<[(f64, f64); 2]>,
}

impl Profile {
    /// La lunghezza in orizzontale.
    pub fn length(&self) -> f64 {
        self.points.last().map(|p| p.0).unwrap_or(0.0)
    }

    pub fn start_alt(&self) -> f64 {
        self.points.first().map(|p| p.1).unwrap_or(0.0)
    }

    pub fn end_alt(&self) -> f64 {
        self.points.last().map(|p| p.1).unwrap_or(0.0)
    }

    /// La quota del suolo a distanza `x`, interpolata.
    pub fn ground(&self, x: f64) -> f64 {
        let p = &self.points;
        if p.is_empty() {
            return 0.0;
        }
        if x <= p[0].0 {
            return p[0].1;
        }
        for w in p.windows(2) {
            if x <= w[1].0 {
                let t = if w[1].0 > w[0].0 {
                    (x - w[0].0) / (w[1].0 - w[0].0)
                } else {
                    0.0
                };
                return w[0].1 + t * (w[1].1 - w[0].1);
            }
        }
        p[p.len() - 1].1
    }

    /// Il profilo nel verso opposto (da B ad A).
    pub fn reversed(&self) -> Profile {
        let l = self.length();
        Profile {
            name: self.name.clone(),
            points: self.points.iter().rev().map(|&(x, z)| (l - x, z)).collect(),
            ends: self.ends.map(|[a, b]| [b, a]),
        }
    }

    /// Un profilo rettilineo tra due quote, quando non c'è un file: il suolo scende (o
    /// sale) in linea retta da A a B.
    pub fn straight(length: f64, alt_a: f64, alt_b: f64) -> Profile {
        Profile {
            name: String::new(),
            points: vec![(0.0, alt_a), (length.max(1.0), alt_b)],
            ends: None,
        }
    }
}

/// Legge un file GPX o KML: riconosce il formato dal contenuto.
pub fn parse(name: &str, text: &str) -> Result<Profile, String> {
    let pts = if text.contains("<gpx") {
        gpx_points(text)
    } else if text.contains("<kml") {
        kml_points(text)
    } else {
        return Err("Il file non è un GPX né un KML.".into());
    };
    if pts.len() < 2 {
        return Err("Nel file non ci sono almeno due punti con le coordinate.".into());
    }
    if pts.iter().all(|p| p.2.is_none()) {
        return Err(
            "I punti non hanno la quota: esporta la traccia con l'altimetria (elevazione).".into(),
        );
    }
    // Le quote mancanti si prendono dal punto prima.
    let mut last = pts.iter().find_map(|p| p.2).unwrap_or(0.0);
    let mut points = Vec::with_capacity(pts.len());
    let mut x = 0.0;
    for (i, &(lat, lon, ele)) in pts.iter().enumerate() {
        if i > 0 {
            let (la, lo, _) = pts[i - 1];
            x += haversine(la, lo, lat, lon);
        }
        if let Some(e) = ele {
            last = e;
        }
        points.push((x, last));
    }
    if x < 1.0 {
        return Err("I punti sono tutti nello stesso posto.".into());
    }
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    Ok(Profile {
        name: name.to_string(),
        points,
        ends: Some([(first.0, first.1), (last.0, last.1)]),
    })
}

/// La rotta iniziale (gradi da nord, in senso orario) per andare da 1 a 2 sul grande
/// cerchio: l'azimut a cui puntare l'antenna.
pub fn bearing(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dl = (lon2 - lon1).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// Il nome del punto cardinale più vicino (N, NNE, NE, …).
pub fn compass(deg: f64) -> &'static str {
    const N: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSO", "SO", "OSO", "O", "ONO",
        "NO", "NNO",
    ];
    N[(((deg % 360.0) + 360.0) % 360.0 / 22.5).round() as usize % 16]
}

/// `n` punti equidistanti sul grande cerchio da 1 a 2 (estremi compresi).
pub fn along(a: (f64, f64), b: (f64, f64), n: usize) -> Vec<(f64, f64)> {
    let n = n.max(2);
    let to_v = |(lat, lon): (f64, f64)| {
        let (p, l) = (lat.to_radians(), lon.to_radians());
        [p.cos() * l.cos(), p.cos() * l.sin(), p.sin()]
    };
    let (va, vb) = (to_v(a), to_v(b));
    let dot = (va[0] * vb[0] + va[1] * vb[1] + va[2] * vb[2]).clamp(-1.0, 1.0);
    let w = dot.acos();
    (0..n)
        .map(|i| {
            let t = i as f64 / (n - 1) as f64;
            let (ka, kb) = if w < 1e-12 {
                (1.0 - t, t)
            } else {
                (((1.0 - t) * w).sin() / w.sin(), (t * w).sin() / w.sin())
            };
            let v = [
                ka * va[0] + kb * vb[0],
                ka * va[1] + kb * vb[1],
                ka * va[2] + kb * vb[2],
            ];
            let lat = v[2].atan2((v[0] * v[0] + v[1] * v[1]).sqrt()).to_degrees();
            let lon = v[1].atan2(v[0]).to_degrees();
            (lat, lon)
        })
        .collect()
}

/// Il profilo da una serie di punti con la quota (per esempio scaricata da un servizio
/// di altimetria).
pub fn from_points(name: &str, pts: &[(f64, f64)], ele: &[f64]) -> Result<Profile, String> {
    if pts.len() < 2 || pts.len() != ele.len() {
        return Err("Le quote non corrispondono ai punti.".into());
    }
    let mut x = 0.0;
    let mut points = Vec::with_capacity(pts.len());
    for (i, (&(lat, lon), &z)) in pts.iter().zip(ele).enumerate() {
        if i > 0 {
            x += haversine(pts[i - 1].0, pts[i - 1].1, lat, lon);
        }
        points.push((x, z));
    }
    if x < 1.0 {
        return Err("A e B sono nello stesso punto.".into());
    }
    Ok(Profile {
        name: name.to_string(),
        points,
        ends: Some([pts[0], pts[pts.len() - 1]]),
    })
}

/// La richiesta al servizio di altimetria Open-Meteo (modello Copernicus DEM a 90 m,
/// gratuito per uso non commerciale, fino a 100 punti per volta).
pub fn elevation_url(pts: &[(f64, f64)]) -> String {
    let lat: Vec<String> = pts.iter().map(|p| format!("{:.5}", p.0)).collect();
    let lon: Vec<String> = pts.iter().map(|p| format!("{:.5}", p.1)).collect();
    format!(
        "https://api.open-meteo.com/v1/elevation?latitude={}&longitude={}",
        lat.join(","),
        lon.join(",")
    )
}

/// Le quote dalla risposta di Open-Meteo: `{"elevation":[1726.0,1650.5,…]}`.
pub fn parse_elevation(json: &str) -> Result<Vec<f64>, String> {
    let i = json.find("\"elevation\"").ok_or_else(|| {
        format!(
            "Risposta inattesa dal servizio delle quote: {}",
            short(json)
        )
    })?;
    let rest = &json[i..];
    let open = rest.find('[').ok_or("Risposta senza quote.")?;
    let close = rest.find(']').ok_or("Risposta senza quote.")?;
    rest[open + 1..close]
        .split(',')
        .map(|t| {
            t.trim()
                .parse::<f64>()
                .map_err(|_| format!("Quota non valida: {t}"))
        })
        .collect()
}

fn short(s: &str) -> String {
    s.chars().take(120).collect()
}

/// Distanza sul grande cerchio (m) tra due punti in gradi.
pub fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6_371_000.0;
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * R * a.sqrt().min(1.0).asin()
}

/// Il valore di un attributo `name="…"` dentro un tag.
fn attr(tag: &str, name: &str) -> Option<f64> {
    for q in ['"', '\''] {
        let key = format!("{name}={q}");
        if let Some(i) = tag.find(&key) {
            let rest = &tag[i + key.len()..];
            let end = rest.find(q)?;
            return rest[..end].trim().parse().ok();
        }
    }
    None
}

/// I punti di un GPX: traccia (`trkpt`), altrimenti percorso (`rtept`), altrimenti
/// waypoint (`wpt`).
fn gpx_points(text: &str) -> Vec<(f64, f64, Option<f64>)> {
    for tag in ["trkpt", "rtept", "wpt"] {
        let open = format!("<{tag}");
        let mut v = Vec::new();
        let mut rest = text;
        while let Some(i) = rest.find(&open) {
            rest = &rest[i + open.len()..];
            // Il tag deve finire qui (non `<trkptx`).
            if !rest.starts_with([' ', '\t', '\n', '\r', '>', '/']) {
                continue;
            }
            let head_end = rest.find('>').unwrap_or(rest.len());
            let head = &rest[..head_end];
            let (Some(lat), Some(lon)) = (attr(head, "lat"), attr(head, "lon")) else {
                continue;
            };
            let body_end = if head.ends_with('/') {
                0
            } else {
                rest.find(&format!("</{tag}>")).unwrap_or(head_end)
            };
            let body = &rest[head_end.min(body_end)..body_end.max(head_end)];
            let ele = body.find("<ele>").and_then(|j| {
                let b = &body[j + 5..];
                b.find("</ele>").and_then(|k| b[..k].trim().parse().ok())
            });
            v.push((lat, lon, ele));
        }
        if v.len() >= 2 {
            return v;
        }
    }
    Vec::new()
}

/// I punti di un KML: `<coordinates>lon,lat,alt …</coordinates>` (linea o punti) oppure
/// `<gx:coord>lon lat alt</gx:coord>` delle tracce.
fn kml_points(text: &str) -> Vec<(f64, f64, Option<f64>)> {
    let mut v = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("<coordinates>") {
        rest = &rest[i + 13..];
        let end = rest.find("</coordinates>").unwrap_or(rest.len());
        for t in rest[..end].split_whitespace() {
            let f: Vec<f64> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if f.len() >= 2 {
                v.push((f[1], f[0], f.get(2).copied()));
            }
        }
        rest = &rest[end..];
    }
    if v.len() < 2 {
        v.clear();
        let mut rest = text;
        while let Some(i) = rest.find("<gx:coord>") {
            rest = &rest[i + 10..];
            let end = rest.find("</gx:coord>").unwrap_or(rest.len());
            let f: Vec<f64> = rest[..end]
                .split_whitespace()
                .filter_map(|x| x.parse().ok())
                .collect();
            if f.len() >= 2 {
                v.push((f[1], f[0], f.get(2).copied()));
            }
            rest = &rest[end..];
        }
    }
    v
}

/// L'esito del controllo lungo il percorso.
#[derive(Debug, Clone, PartialEq)]
pub struct PathCheck {
    /// Distanza orizzontale e distanza vera tra le antenne (m).
    pub horizontal: f64,
    pub slant: f64,
    /// Quote delle antenne sul livello del mare (m).
    pub z_a: f64,
    pub z_b: f64,
    /// Inclinazione da dare alle antenne (gradi, negativo = verso il basso).
    pub tilt_a: f64,
    pub tilt_b: f64,
    /// Il punto più critico: distanza da A, spazio libero sotto la congiungente (m, già
    /// tolta la curvatura) e raggio della prima zona di Fresnel lì.
    pub worst_x: f64,
    pub worst_clearance: f64,
    pub worst_r1: f64,
    /// Il rapporto spazio libero / r₁ nel punto peggiore: ≥ 0,6 vuol dire spazio libero,
    /// < 0 vuol dire che il terreno taglia la vista.
    pub ratio: f64,
    /// Perdita di diffrazione stimata nel punto peggiore (lama singola, ITU-R P.526).
    pub diffraction_db: f64,
    /// Azimut (gradi da nord vero) a cui puntare A verso B e B verso A, se le
    /// coordinate sono note.
    pub azimuth: Option<(f64, f64)>,
}

/// Il fattore k del raggio terrestre equivalente (atmosfera standard).
pub const K_FACTOR: f64 = 4.0 / 3.0;
const EARTH_R: f64 = 6_371_000.0;

/// Controlla il percorso: antenne alte `ha` e `hb` sul suolo, frequenza `f`.
pub fn analyze(p: &Profile, ha: f64, hb: f64, f: f64) -> PathCheck {
    let d = p.length().max(1.0);
    let z_a = p.start_alt() + ha;
    let z_b = p.end_alt() + hb;
    let dz = z_b - z_a;
    let slant = (d * d + dz * dz).sqrt();
    // La Terra curva abbassa l'orizzonte di d²/(2kR): conta per l'inclinazione.
    let drop = d * d / (2.0 * K_FACTOR * EARTH_R);
    let tilt_a = ((dz - drop) / d).atan().to_degrees();
    let tilt_b = ((-dz - drop) / d).atan().to_degrees();

    let n = 400;
    let mut worst = (0.0, f64::INFINITY, 0.0, f64::INFINITY);
    for i in 1..n {
        let x = d * i as f64 / n as f64;
        let line = z_a + dz * x / d;
        let ground = p.ground(x) + x * (d - x) / (2.0 * K_FACTOR * EARTH_R);
        let r1 = propagation::fresnel_radius(f, x, d - x).max(1e-6);
        let clear = line - ground;
        let ratio = clear / r1;
        if ratio < worst.3 {
            worst = (x, clear, r1, ratio);
        }
    }
    if !worst.3.is_finite() {
        worst = (d / 2.0, ha.min(hb), 1.0, f64::INFINITY);
    }
    // Parametro di Fresnel-Kirchhoff ν = −√2 · h/r₁ (h = spazio libero, positivo sotto).
    let v = -std::f64::consts::SQRT_2 * worst.3.min(10.0);
    let diffraction_db = if v > -0.78 {
        6.9 + 20.0 * (((v - 0.1).powi(2) + 1.0).sqrt() + v - 0.1).log10()
    } else {
        0.0
    };
    PathCheck {
        horizontal: d,
        slant,
        z_a,
        z_b,
        tilt_a,
        tilt_b,
        worst_x: worst.0,
        worst_clearance: worst.1,
        worst_r1: worst.2,
        ratio: worst.3,
        diffraction_db: diffraction_db.max(0.0),
        azimuth: p
            .ends
            .map(|[a, b]| (bearing(a.0, a.1, b.0, b.1), bearing(b.0, b.1, a.0, a.1))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legge_un_gpx() {
        let g = r#"<?xml version="1.0"?><gpx version="1.1"><trk><trkseg>
            <trkpt lat="46.0300" lon="11.1600"><ele>1726</ele></trkpt>
            <trkpt lat='46.0350' lon='11.2000'><ele>900.5</ele></trkpt>
            <trkpt lat="46.0400" lon="11.2300"><ele>472</ele></trkpt>
        </trkseg></trk></gpx>"#;
        let p = parse("prova.gpx", g).unwrap();
        assert_eq!(p.points.len(), 3);
        assert!((p.start_alt() - 1726.0).abs() < 1e-9);
        assert!((p.end_alt() - 472.0).abs() < 1e-9);
        assert!(p.length() > 5000.0 && p.length() < 6000.0, "{}", p.length());
    }

    #[test]
    fn azimut_e_punti_intermedi() {
        // Verso est all'equatore: 90°, e al ritorno 270°.
        assert!((bearing(0.0, 0.0, 0.0, 1.0) - 90.0).abs() < 1e-9);
        assert!((bearing(0.0, 1.0, 0.0, 0.0) - 270.0).abs() < 1e-9);
        assert_eq!(compass(44.0), "NE");
        assert_eq!(compass(359.0), "N");
        let v = along((46.04, 11.18), (46.06, 11.24), 5);
        assert_eq!(v.len(), 5);
        assert!((v[4].0 - 46.06).abs() < 1e-9 && (v[4].1 - 11.24).abs() < 1e-9);
        assert!((v[2].1 - 11.21).abs() < 1e-3);
        let p = from_points("x", &v, &[1700.0, 1400.0, 1000.0, 700.0, 480.0]).unwrap();
        let c = analyze(&p, 3.0, 15.0, 5.6e9);
        let (az_a, az_b) = c.azimuth.unwrap();
        assert!(az_a > 60.0 && az_a < 70.0, "{az_a}");
        assert!((az_b - (az_a + 180.0)).abs() < 0.1, "{az_b}");
    }

    #[test]
    fn legge_le_quote() {
        let j = r#"{"elevation":[1726.0,1650.5, 472]}"#;
        assert_eq!(parse_elevation(j).unwrap(), vec![1726.0, 1650.5, 472.0]);
        assert!(parse_elevation(r#"{"error":true,"reason":"x"}"#).is_err());
        let u = elevation_url(&[(46.04, 11.18), (46.06, 11.24)]);
        assert!(u.ends_with("latitude=46.04000,46.06000&longitude=11.18000,11.24000"));
    }

    #[test]
    fn legge_un_kml() {
        let k = "<kml><Placemark><LineString><coordinates>
            11.16,46.03,1726 11.20,46.035,900 11.23,46.04,472
            </coordinates></LineString></Placemark></kml>";
        let p = parse("prova.kml", k).unwrap();
        assert_eq!(p.points.len(), 3);
        assert!((p.ground(0.0) - 1726.0).abs() < 1e-9);
    }

    #[test]
    fn senza_quote_e_un_errore() {
        let g =
            r#"<gpx><trkpt lat="46" lon="11"></trkpt><trkpt lat="46.1" lon="11"></trkpt></gpx>"#;
        assert!(parse("x.gpx", g).is_err());
    }

    #[test]
    fn marzola_pergine() {
        // Dalla cima (1726 m) a Pergine (472 m), 5,23 km: la discesa è più ripida della
        // congiungente vicino alla cima, poi il terreno resta sotto.
        let p = Profile {
            name: String::new(),
            ends: None,
            points: vec![
                (0.0, 1726.0),
                (500.0, 1550.0),
                (1500.0, 1200.0),
                (3000.0, 800.0),
                (4500.0, 520.0),
                (5230.0, 472.0),
            ],
        };
        let c = analyze(&p, 3.0, 15.0, 5.6e9);
        assert!((c.slant - 5384.0).abs() < 10.0, "{}", c.slant);
        assert!(c.tilt_a < -13.0 && c.tilt_a > -14.0, "{}", c.tilt_a);
        assert!(c.tilt_b > 13.0 && c.tilt_b < 14.0, "{}", c.tilt_b);
        assert!(c.ratio > 0.6, "{}", c.ratio);
        assert_eq!(c.diffraction_db, 0.0);
    }

    #[test]
    fn una_collina_in_mezzo_toglie_potenza() {
        let p = Profile {
            name: String::new(),
            points: vec![(0.0, 100.0), (2000.0, 130.0), (4000.0, 100.0)],
            ends: None,
        };
        let c = analyze(&p, 10.0, 10.0, 2.4e9);
        assert!(c.ratio < 0.0);
        assert!(c.diffraction_db > 6.0);
    }
}
