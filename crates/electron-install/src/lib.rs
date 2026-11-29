//! Schemi degli impianti elettrici: il quadro con i suoi circuiti, le verifiche di ogni
//! linea con la CEI 64-8 e il disegno dello schema unifilare a fogli, con i simboli
//! IEC 60617.
//!
//! Il disegno è una lista di primitive in millimetri ([`drawing::Drawing`]), così
//! l'interfaccia lo mostra a schermo e l'esportazione lo scrive in PDF senza rifare i
//! conti.

pub mod board;
pub mod drawing;
pub mod front;
pub mod multi_line;
pub mod pdf;
pub mod single_line;

pub use board::{Board, Circuit, LoadKind, Phase, Rcd, RcdClass, Supply, System};
