//! # electron-power
//!
//! I calcoli di elettrotecnica di ElectrON, separati dall'interfaccia perché si possano
//! provare con i test. Si lavora con i fasori: numeri complessi con il valore efficace
//! come modulo e la fase come argomento.
//!
//! - [`single`]: circuito monofase con più carichi in parallelo, potenze attiva,
//!   reattiva e apparente (teorema di Boucherot) e forme d'onda istantanee;
//! - [`three`]: sistema trifase simmetrico su carichi a stella (con o senza neutro) o a
//!   triangolo, anche squilibrati, con lo spostamento del centro stella e l'inserzione
//!   Aron;
//! - [`correction`]: rifasamento, con la capacità che serve e i condensatori in commercio;
//! - [`transformer`]: circuito equivalente dalle prove a vuoto e in corto, caduta di
//!   tensione, perdite e rendimento;
//! - [`motor`]: motore asincrono (Steinmetz) e in corrente continua, con le curve
//!   coppia-velocità e il punto di lavoro con un carico.

pub mod cable;
pub mod correction;
pub mod motor;
pub mod protection;
pub mod single;
pub mod three;
pub mod transformer;

pub use electron_rf::Complex;

/// Pulsazione ω = 2πf.
pub fn omega(f: f64) -> f64 {
    2.0 * std::f64::consts::PI * f
}

/// Il fattore di potenza di una potenza complessa S = P + jQ (cos φ, sempre positivo).
pub fn power_factor(s: Complex) -> f64 {
    let a = s.abs();
    if a < 1e-12 {
        1.0
    } else {
        (s.re.abs() / a).min(1.0)
    }
}
