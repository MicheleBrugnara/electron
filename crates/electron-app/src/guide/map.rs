//! La mappa del passo Canale: le piastrelle di OpenStreetMap, un clic per posare A e B,
//! il profilo del terreno scaricato lungo la retta e l'orientamento delle antenne.
//!
//! Le piastrelle vengono da tile.openstreetmap.org e le quote dal servizio di altimetria
//! di Open-Meteo (modello Copernicus a 90 m): servono la rete e un uso leggero, come
//! chiedono le regole dei due servizi (niente scaricamenti in massa).

use std::collections::HashMap;

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::widget::image::Handle;
use iced::widget::text::Alignment as A;
use iced::{Color, Point, Rectangle, Renderer, Size, Task, Theme, Vector};

use electron_guide::wireless::terrain::{self, Profile};

use crate::{theme, Message};

const TILE: f64 = 256.0;
const MIN_ZOOM: u8 = 3;
const MAX_ZOOM: u8 = 18;
const UA: &str = "ElectrON/0.1 (simulatore didattico di elettronica)";

#[derive(Debug, Clone)]
pub enum MapMsg {
    /// Spostamento in pixel dello schermo.
    Pan(f32, f32),
    /// Zoom di un livello (+1 o −1) tenendo fermo il punto sotto il cursore.
    Zoom(i8, f64, f64),
    /// Un clic sulla mappa: posa il punto scelto.
    Click(f64, f64),
    /// Quale punto posa il prossimo clic: A (`false`) o B (`true`).
    Placing(bool),
    Tile((u8, u32, u32), Result<Vec<u8>, String>),
    Profile(Result<Profile, String>),
    /// Chiede le piastrelle che mancano (al primo passaggio del mouse).
    Refresh,
    /// Zoom di un livello attorno al centro (pulsanti + e −).
    Step(i8),
    /// Il testo della ricerca, l'invio, i risultati e la scelta di un risultato.
    Query(String),
    Search,
    Found(Result<Vec<Place>, String>),
    Goto(usize),
}

/// Un luogo trovato dalla ricerca.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

enum Slot {
    Loading,
    Ready(Handle),
    Failed,
}

pub struct MapState {
    pub center: (f64, f64),
    pub zoom: u8,
    pub a: Option<(f64, f64)>,
    pub b: Option<(f64, f64)>,
    pub placing_b: bool,
    tiles: HashMap<(u8, u32, u32), Slot>,
    pub status: Option<String>,
    pub loading: bool,
    pub query: String,
    pub places: Vec<Place>,
    last_search: Option<std::time::Instant>,
}

impl Default for MapState {
    fn default() -> Self {
        MapState {
            center: (46.05, 11.2),
            zoom: 12,
            a: None,
            b: None,
            placing_b: false,
            tiles: HashMap::new(),
            status: None,
            loading: false,
            query: String::new(),
            places: Vec::new(),
            last_search: None,
        }
    }
}

/// Coordinate del mondo in pixel (Mercatore sferico) allo zoom `z`.
pub fn to_world(lat: f64, lon: f64, z: u8) -> (f64, f64) {
    let n = TILE * 2f64.powi(z as i32);
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    let x = (lon + 180.0) / 360.0 * n;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
    (x, y)
}

pub fn from_world(x: f64, y: f64, z: u8) -> (f64, f64) {
    let n = TILE * 2f64.powi(z as i32);
    let lon = x / n * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees();
    (lat, lon)
}

/// Scarica un indirizzo senza bloccare l'interfaccia.
async fn get(url: String) -> Result<Vec<u8>, String> {
    tokio::task::spawn_blocking(move || {
        let mut r = ureq::get(&url)
            .header("User-Agent", UA)
            .call()
            .map_err(|e| format!("rete: {e}"))?;
        r.body_mut().read_to_vec().map_err(|e| format!("rete: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Le quote lungo la retta da A a B, in 100 punti.
async fn profile(a: (f64, f64), b: (f64, f64)) -> Result<Profile, String> {
    let pts = terrain::along(a, b, 100);
    let body = get(terrain::elevation_url(&pts)).await?;
    let json = String::from_utf8(body).map_err(|_| "Risposta non di testo.".to_string())?;
    let ele = terrain::parse_elevation(&json)?;
    terrain::from_points("Mappa (quote Copernicus 90 m)", &pts, &ele)
}

/// Codifica un testo per un indirizzo web.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// La ricerca dei luoghi di OpenStreetMap (Nominatim): al massimo una richiesta al
/// secondo, solo all'invio.
pub fn search_url(q: &str) -> String {
    format!(
        "https://nominatim.openstreetmap.org/search?q={}&format=json&limit=6&accept-language=it",
        encode(q)
    )
}

/// I luoghi dalla risposta di Nominatim.
pub fn parse_places(json: &str) -> Result<Vec<Place>, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|_| "Risposta non valida dalla ricerca.".to_string())?;
    let arr = v.as_array().ok_or("Risposta non valida dalla ricerca.")?;
    Ok(arr
        .iter()
        .filter_map(|o| {
            let num = |k: &str| o.get(k)?.as_str()?.parse::<f64>().ok();
            Some(Place {
                name: o.get("display_name")?.as_str()?.to_string(),
                lat: num("lat")?,
                lon: num("lon")?,
            })
        })
        .collect())
}

async fn search(q: String) -> Result<Vec<Place>, String> {
    let body = get(search_url(&q)).await?;
    parse_places(&String::from_utf8(body).map_err(|_| "Risposta non di testo.".to_string())?)
}

fn wrap(msg: MapMsg) -> Message {
    super::wireless::map_msg(msg)
}

impl MapState {
    /// Le piastrelle attorno al centro che mancano: le chiede alla rete.
    pub fn request_tiles(&mut self) -> Task<Message> {
        if self.tiles.len() > 600 {
            self.tiles.clear();
        }
        let z = self.zoom;
        let (cx, cy) = to_world(self.center.0, self.center.1, z);
        let n = 2u32.pow(z as u32);
        // Un'area più grande di qualsiasi finestra ragionevole.
        let (hw, hh) = (1100.0, 700.0);
        let x0 = ((cx - hw) / TILE).floor().max(0.0) as u32;
        let x1 = (((cx + hw) / TILE).floor() as u32).min(n - 1);
        let y0 = ((cy - hh) / TILE).floor().max(0.0) as u32;
        let y1 = (((cy + hh) / TILE).floor() as u32).min(n - 1);
        let mut tasks = Vec::new();
        for x in x0..=x1 {
            for y in y0..=y1 {
                let key = (z, x, y);
                if self.tiles.contains_key(&key) {
                    continue;
                }
                self.tiles.insert(key, Slot::Loading);
                let url = format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png");
                tasks.push(Task::perform(get(url), move |r| wrap(MapMsg::Tile(key, r))));
            }
        }
        Task::batch(tasks)
    }

    /// Gestisce un messaggio della mappa. Restituisce il profilo appena scaricato, da
    /// mettere nelle specifiche.
    pub fn update(&mut self, msg: MapMsg) -> (Task<Message>, Option<Profile>) {
        match msg {
            MapMsg::Pan(dx, dy) => {
                let (x, y) = to_world(self.center.0, self.center.1, self.zoom);
                self.center = from_world(x - dx as f64, y - dy as f64, self.zoom);
                (self.request_tiles(), None)
            }
            MapMsg::Zoom(dz, lat, lon) => {
                let z = (self.zoom as i32 + dz as i32).clamp(MIN_ZOOM as i32, MAX_ZOOM as i32);
                let z = z as u8;
                if z != self.zoom {
                    // Il punto sotto il cursore resta fermo.
                    let (px, py) = to_world(lat, lon, self.zoom);
                    let (cx, cy) = to_world(self.center.0, self.center.1, self.zoom);
                    let (ox, oy) = (px - cx, py - cy);
                    let (nx, ny) = to_world(lat, lon, z);
                    self.zoom = z;
                    self.center = from_world(nx - ox, ny - oy, z);
                }
                (self.request_tiles(), None)
            }
            MapMsg::Refresh => (self.request_tiles(), None),
            MapMsg::Step(dz) => {
                let (lat, lon) = self.center;
                self.update(MapMsg::Zoom(dz, lat, lon))
            }
            MapMsg::Query(q) => {
                self.query = q;
                (Task::none(), None)
            }
            MapMsg::Search => {
                let q = self.query.trim().to_string();
                if q.is_empty() {
                    return (Task::none(), None);
                }
                let now = std::time::Instant::now();
                if self
                    .last_search
                    .is_some_and(|t| now.duration_since(t).as_millis() < 1100)
                {
                    self.status = Some("Una ricerca al secondo: riprova tra un attimo.".into());
                    return (Task::none(), None);
                }
                self.last_search = Some(now);
                self.status = Some(format!("Cerco «{q}»…"));
                (Task::perform(search(q), |r| wrap(MapMsg::Found(r))), None)
            }
            MapMsg::Found(r) => {
                match r {
                    Ok(v) if v.is_empty() => {
                        self.places.clear();
                        self.status = Some("Nessun luogo trovato.".into());
                    }
                    Ok(v) => {
                        self.places = v;
                        self.status = None;
                        return self.update(MapMsg::Goto(0));
                    }
                    Err(e) => self.status = Some(format!("Ricerca non riuscita ({e}).")),
                }
                (Task::none(), None)
            }
            MapMsg::Goto(i) => {
                if let Some(p) = self.places.get(i) {
                    self.center = (p.lat, p.lon);
                    self.zoom = self.zoom.max(14);
                }
                (self.request_tiles(), None)
            }
            MapMsg::Placing(b) => {
                self.placing_b = b;
                (Task::none(), None)
            }
            MapMsg::Click(lat, lon) => {
                if self.placing_b {
                    self.b = Some((lat, lon));
                } else {
                    self.a = Some((lat, lon));
                    self.placing_b = true;
                }
                match (self.a, self.b) {
                    (Some(a), Some(b)) => {
                        self.loading = true;
                        self.status = Some("Scarico le quote lungo il percorso…".into());
                        (
                            Task::perform(profile(a, b), |r| wrap(MapMsg::Profile(r))),
                            None,
                        )
                    }
                    _ => (Task::none(), None),
                }
            }
            MapMsg::Tile(key, r) => {
                let slot = match r {
                    Ok(bytes) => Slot::Ready(Handle::from_bytes(bytes)),
                    Err(e) => {
                        self.status = Some(format!("Mappa non disponibile ({e})."));
                        Slot::Failed
                    }
                };
                self.tiles.insert(key, slot);
                (Task::none(), None)
            }
            MapMsg::Profile(r) => {
                self.loading = false;
                match r {
                    Ok(p) => {
                        self.status = None;
                        (Task::none(), Some(p))
                    }
                    Err(e) => {
                        self.status = Some(format!("Quote non scaricate: {e}"));
                        (Task::none(), None)
                    }
                }
            }
        }
    }
}

/// Il disegno della mappa, con i due punti e l'orientamento.
pub struct MapView<'a> {
    pub st: &'a MapState,
    /// Azimut di A verso B e di B verso A, se calcolati.
    pub azimuth: Option<(f64, f64)>,
    pub tilt: Option<(f64, f64)>,
}

#[derive(Default)]
pub struct Drag {
    pressed: Option<Point>,
    last: Point,
    moved: bool,
    /// Lo scorrimento accumulato: si cambia livello solo quando basta, e non più di
    /// uno ogni tanto (i trackpad mandano decine di piccoli eventi per un gesto).
    scroll: f32,
    last_zoom: Option<std::time::Instant>,
    asked_tiles: bool,
}

impl MapView<'_> {
    fn origin(&self, bounds: Size) -> (f64, f64) {
        let (cx, cy) = to_world(self.st.center.0, self.st.center.1, self.st.zoom);
        (
            cx - bounds.width as f64 / 2.0,
            cy - bounds.height as f64 / 2.0,
        )
    }

    fn screen(&self, bounds: Size, ll: (f64, f64)) -> Point {
        let (ox, oy) = self.origin(bounds);
        let (x, y) = to_world(ll.0, ll.1, self.st.zoom);
        Point::new((x - ox) as f32, (y - oy) as f32)
    }

    fn latlon(&self, bounds: Size, p: Point) -> (f64, f64) {
        let (ox, oy) = self.origin(bounds);
        from_world(ox + p.x as f64, oy + p.y as f64, self.st.zoom)
    }
}

fn label(f: &mut Frame, s: &str, p: Point, c: Color, ax: A) {
    let w = s.chars().count() as f32 * 6.6 + 12.0;
    let x = match ax {
        A::Left => p.x,
        A::Right => p.x - w,
        _ => p.x - w / 2.0,
    };
    f.fill(
        &Path::rounded_rectangle(Point::new(x, p.y - 10.0), Size::new(w, 20.0), 4.0.into()),
        Color::from_rgba(0.08, 0.1, 0.14, 0.88),
    );
    f.fill_text(Text {
        content: s.to_string(),
        position: Point::new(x + 6.0, p.y),
        color: c,
        size: 11.5.into(),
        font: theme::MONO,
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

impl canvas::Program<Message> for MapView<'_> {
    type State = Drag;

    fn update(
        &self,
        state: &mut Drag,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let pos = cursor.position_in(bounds);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = pos?;
                state.pressed = Some(p);
                state.last = p;
                state.moved = false;
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if !state.asked_tiles && pos.is_some() {
                    state.asked_tiles = true;
                    if state.pressed.is_none() {
                        return Some(Action::publish(wrap(MapMsg::Refresh)));
                    }
                }
                state.pressed?;
                let p = cursor.position_from(bounds.position())?;
                let d = p - state.last;
                state.last = p;
                if !state.moved {
                    let start = state.pressed.unwrap_or(p);
                    if (p.x - start.x).abs() + (p.y - start.y).abs() < 4.0 {
                        return None;
                    }
                    state.moved = true;
                    let total = p - start;
                    return Some(
                        Action::publish(wrap(MapMsg::Pan(total.x, total.y))).and_capture(),
                    );
                }
                Some(Action::publish(wrap(MapMsg::Pan(d.x, d.y))).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let start = state.pressed.take()?;
                if state.moved {
                    return Some(Action::capture());
                }
                let (lat, lon) = self.latlon(bounds.size(), start);
                Some(Action::publish(wrap(MapMsg::Click(lat, lon))).and_capture())
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let p = pos?;
                // Una tacca della rotella vale 1; sul trackpad servono circa 120 pixel
                // di scorrimento per un livello.
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 120.0,
                };
                let now = std::time::Instant::now();
                let cooling = state
                    .last_zoom
                    .is_some_and(|t| now.duration_since(t).as_millis() < 350);
                if cooling {
                    // Il resto del gesto non si accumula: un gesto, un livello.
                    state.scroll = 0.0;
                    return Some(Action::capture());
                }
                if state.scroll.signum() != dy.signum() {
                    state.scroll = 0.0;
                }
                state.scroll += dy;
                if state.scroll.abs() < 1.0 {
                    return Some(Action::capture());
                }
                let dz = if state.scroll > 0.0 { 1 } else { -1 };
                state.scroll = 0.0;
                state.last_zoom = Some(now);
                let (lat, lon) = self.latlon(bounds.size(), p);
                Some(Action::publish(wrap(MapMsg::Zoom(dz, lat, lon))).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Drag,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let size = bounds.size();
        f.fill_rectangle(Point::ORIGIN, size, Color::from_rgb(0.16, 0.18, 0.22));
        let z = self.st.zoom;
        let (ox, oy) = self.origin(size);
        let n = 2u32.pow(z as u32);
        let x0 = (ox / TILE).floor().max(0.0) as u32;
        let y0 = (oy / TILE).floor().max(0.0) as u32;
        let x1 = (((ox + size.width as f64) / TILE).floor() as u32).min(n - 1);
        let y1 = (((oy + size.height as f64) / TILE).floor() as u32).min(n - 1);
        let grid = Color::from_rgba(1.0, 1.0, 1.0, 0.08);
        for x in x0..=x1 {
            for y in y0..=y1 {
                let p = Point::new((x as f64 * TILE - ox) as f32, (y as f64 * TILE - oy) as f32);
                let r = Rectangle::new(p, Size::new(TILE as f32, TILE as f32));
                match self.st.tiles.get(&(z, x, y)) {
                    Some(Slot::Ready(h)) => f.draw_image(r, canvas::Image::new(h.clone())),
                    _ => f.stroke(
                        &Path::rectangle(p, r.size()),
                        Stroke::default().with_color(grid).with_width(1.0),
                    ),
                }
            }
        }

        let accent = Color::from_rgb(0.98, 0.75, 0.2);
        let a = self.st.a.map(|ll| self.screen(size, ll));
        let b = self.st.b.map(|ll| self.screen(size, ll));
        if let (Some(pa), Some(pb)) = (a, b) {
            f.stroke(
                &Path::line(pa, pb),
                Stroke::default()
                    .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.5))
                    .with_width(5.0),
            );
            f.stroke(
                &Path::line(pa, pb),
                Stroke::default().with_color(accent).with_width(2.5),
            );
        }
        let marker = |f: &mut Frame, p: Point, name: &str, az: Option<f64>, tilt: Option<f64>| {
            f.fill(&Path::circle(p, 9.0), Color::from_rgb(0.36, 0.62, 1.0));
            f.stroke(
                &Path::circle(p, 9.0),
                Stroke::default().with_color(Color::WHITE).with_width(2.0),
            );
            f.fill_text(Text {
                content: name.to_string(),
                position: p,
                color: Color::WHITE,
                size: 12.0.into(),
                font: theme::SANS_SEMIBOLD,
                align_x: A::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
            if let Some(az) = az {
                let mut s = format!(
                    "{name}: azimut {}° {}",
                    crate::power::num(az, 1),
                    terrain::compass(az)
                );
                if let Some(t) = tilt {
                    s.push_str(&format!(" · tilt {}°", electron_guide::signed(t, 1)));
                }
                label(f, &s, p + Vector::new(14.0, -18.0), Color::WHITE, A::Left);
            }
        };
        if let Some(p) = a {
            marker(
                &mut f,
                p,
                "A",
                self.azimuth.map(|x| x.0),
                self.tilt.map(|x| x.0),
            );
        }
        if let Some(p) = b {
            marker(
                &mut f,
                p,
                "B",
                self.azimuth.map(|x| x.1),
                self.tilt.map(|x| x.1),
            );
        }

        // Rosa dei venti in alto a destra.
        let c = Point::new(size.width - 30.0, 34.0);
        f.fill(
            &Path::circle(c, 18.0),
            Color::from_rgba(0.08, 0.1, 0.14, 0.8),
        );
        let north = Path::new(|p| {
            p.move_to(c + Vector::new(0.0, -14.0));
            p.line_to(c + Vector::new(5.0, 2.0));
            p.line_to(c + Vector::new(-5.0, 2.0));
            p.close();
        });
        f.fill(&north, Color::from_rgb(0.97, 0.45, 0.45));
        f.fill_text(Text {
            content: "N".into(),
            position: c + Vector::new(0.0, 9.0),
            color: Color::WHITE,
            size: 10.0.into(),
            font: theme::SANS_SEMIBOLD,
            align_x: A::Center,
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        });

        let hint = if self.st.placing_b {
            "clic: posa B · trascina: sposta · rotella: zoom"
        } else {
            "clic: posa A · trascina: sposta · rotella: zoom"
        };
        label(&mut f, hint, Point::new(10.0, 20.0), Color::WHITE, A::Left);
        if let Some(s) = &self.st.status {
            label(&mut f, s, Point::new(10.0, 44.0), accent, A::Left);
        }
        label(
            &mut f,
            "© OpenStreetMap contributors",
            Point::new(size.width - 6.0, size.height - 14.0),
            Color::from_rgba(1.0, 1.0, 1.0, 0.85),
            A::Right,
        );
        vec![f.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Drag,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        if state.moved && state.pressed.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercatore_andata_e_ritorno() {
        for (lat, lon) in [(46.04, 11.18), (0.0, 0.0), (-33.9, 151.2)] {
            let (x, y) = to_world(lat, lon, 12);
            let (la, lo) = from_world(x, y, 12);
            assert!((la - lat).abs() < 1e-9 && (lo - lon).abs() < 1e-9);
        }
        // A zoom 0 il mondo è una piastrella: Greenwich all'equatore è al centro.
        let (x, y) = to_world(0.0, 0.0, 0);
        assert!((x - 128.0).abs() < 1e-9 && (y - 128.0).abs() < 1e-9);
    }

    #[test]
    fn ricerca_dei_luoghi() {
        assert_eq!(
            search_url("Pergine Valsugana"),
            "https://nominatim.openstreetmap.org/search?q=Pergine+Valsugana&format=json&limit=6&accept-language=it"
        );
        assert!(search_url("Sant'Orsola").contains("Sant%27Orsola"));
        let j = r#"[{"place_id":1,"lat":"46.0614","lon":"11.2380","display_name":"Pergine Valsugana, Trentino"}]"#;
        let v = parse_places(j).unwrap();
        assert_eq!(v.len(), 1);
        assert!((v[0].lat - 46.0614).abs() < 1e-9);
        assert!(parse_places("{}").is_err());
    }

    #[test]
    fn due_clic_chiedono_le_quote() {
        let mut m = MapState::default();
        let _ = m.update(MapMsg::Click(46.04, 11.18));
        assert!(m.a.is_some() && m.placing_b && !m.loading);
        let _ = m.update(MapMsg::Click(46.06, 11.24));
        assert!(m.b.is_some() && m.loading);
        let (_, p) = m.update(MapMsg::Profile(Err("x".into())));
        assert!(p.is_none() && !m.loading && m.status.is_some());
    }
}
