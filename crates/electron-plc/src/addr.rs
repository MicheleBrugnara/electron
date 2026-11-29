//! Gli indirizzi del PLC, scritti come nei PLC più diffusi nelle scuole: I0.0 per gli
//! ingressi, Q0.0 per le uscite, M0.0 per i merker, T1 per i temporizzatori e C1 per i
//! contatori.

use std::fmt;

/// Numero di ingressi, uscite e merker disponibili.
pub const INPUTS: usize = 16;
pub const OUTPUTS: usize = 16;
pub const MARKERS: usize = 32;
pub const TIMERS: usize = 8;
pub const COUNTERS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Addr {
    I(u8),
    Q(u8),
    M(u8),
    T(u8),
    C(u8),
}

impl Addr {
    /// Il numero massimo per ogni area.
    pub fn limit(&self) -> usize {
        match self {
            Addr::I(_) => INPUTS,
            Addr::Q(_) => OUTPUTS,
            Addr::M(_) => MARKERS,
            Addr::T(_) => TIMERS,
            Addr::C(_) => COUNTERS,
        }
    }

    pub fn index(&self) -> usize {
        match *self {
            Addr::I(n) | Addr::Q(n) | Addr::M(n) | Addr::T(n) | Addr::C(n) => n as usize,
        }
    }

    /// Lo stesso numero in un'altra area.
    pub fn with_index(&self, n: usize) -> Addr {
        let n = n.min(self.limit() - 1) as u8;
        match self {
            Addr::I(_) => Addr::I(n),
            Addr::Q(_) => Addr::Q(n),
            Addr::M(_) => Addr::M(n),
            Addr::T(_) => Addr::T(n),
            Addr::C(_) => Addr::C(n),
        }
    }

    /// Legge un indirizzo scritto a mano: "I0.3", "q1.0", "M2.7", "T1", "C3".
    pub fn parse(s: &str) -> Option<Addr> {
        let s = s.trim().trim_start_matches('%').to_ascii_uppercase();
        let (area, rest) = s.split_at(s.char_indices().nth(1)?.0);
        let bit = |rest: &str| -> Option<u8> {
            let (byte, bit) = rest.split_once('.')?;
            let byte: u8 = byte.parse().ok()?;
            let bit: u8 = bit.parse().ok()?;
            (bit < 8).then_some(byte * 8 + bit)
        };
        let a = match area {
            "I" | "E" => Addr::I(bit(rest)?),
            "Q" | "A" => Addr::Q(bit(rest)?),
            "M" => Addr::M(bit(rest)?),
            "T" => Addr::T(rest.parse::<u8>().ok()?.checked_sub(1)?),
            "C" | "Z" => Addr::C(rest.parse::<u8>().ok()?.checked_sub(1)?),
            _ => return None,
        };
        (a.index() < a.limit()).then_some(a)
    }
}

impl fmt::Display for Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Addr::I(n) => write!(f, "I{}.{}", n / 8, n % 8),
            Addr::Q(n) => write!(f, "Q{}.{}", n / 8, n % 8),
            Addr::M(n) => write!(f, "M{}.{}", n / 8, n % 8),
            Addr::T(n) => write!(f, "T{}", n + 1),
            Addr::C(n) => write!(f, "C{}", n + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        for a in [
            Addr::I(0),
            Addr::I(9),
            Addr::Q(15),
            Addr::M(31),
            Addr::T(0),
            Addr::C(7),
        ] {
            assert_eq!(Addr::parse(&a.to_string()), Some(a));
        }
        assert_eq!(Addr::parse("%i1.2"), Some(Addr::I(10)));
        assert_eq!(Addr::parse("I0.8"), None);
        assert_eq!(Addr::parse("T0"), None);
        assert_eq!(Addr::parse("Q2.0"), None);
    }
}
