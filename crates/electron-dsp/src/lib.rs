//! # electron-dsp
//!
//! Elaborazione numerica dei segnali per l'area "Segnali" di ElectrON.
//!
//! Tutte le frequenze sono **normalizzate**: cicli per campione, da 0 a 0,5 (la metà
//! della frequenza di campionamento, il limite di Nyquist). L'interfaccia le converte in
//! hertz moltiplicando per la frequenza di campionamento.
//!
//! - [`window`]: finestre (rettangolare, Hann, Hamming, Blackman, Kaiser…).
//! - [`fir`]: progetto FIR con il metodo delle finestre e con Parks-McClellan ([`remez`]).
//! - [`iir`]: Butterworth, Chebyshev I e II, ellittici, con la trasformazione bilineare.
//! - [`filter`]: la risposta in frequenza, il ritardo di gruppo, la risposta all'impulso.
//! - [`export`]: i coefficienti come codice C per un microcontrollore.

pub mod cplx;
pub mod design;

pub mod export;
pub mod filter;
pub mod fir;
pub mod iir;
pub mod remez;
pub mod roots;
pub mod window;

pub use electron_rf::Complex;
pub use filter::{Biquad, Filter, Zpk};
