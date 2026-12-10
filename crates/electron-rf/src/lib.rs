//! # electron-rf
//!
//! I calcoli a radiofrequenza di ElectrON, separati dall'interfaccia perché si possano
//! provare con i test:
//!
//! - [`Complex`]: i numeri complessi con cui si scrivono impedenze e coefficienti di
//!   riflessione;
//! - [`smith`]: passaggio tra impedenza e coefficiente di riflessione Γ, VSWR, return loss;
//! - [`network`]: una catena di elementi (in serie, in parallelo, tratti di linea) davanti
//!   a un carico, con il percorso che ciascuno disegna sulla carta di Smith;
//! - [`matching`]: le reti di adattamento a L calcolate in modo esatto, con i valori reali
//!   più vicini delle serie di componenti in commercio;
//! - [`twoport`]: parametri S e di rumore di un transistor: stabilità, guadagni, cerchi;
//! - [`touchstone`]: lettura dei file .s1p e .s2p dei costruttori;
//! - [`equivalent`]: il circuito RLC equivalente di un'impedanza attorno a una frequenza;
//! - [`propagation`]: attenuazione del percorso (Friis, due raggi, interni, Hata), zona di
//!   Fresnel e margini di evanescenza;
//! - [`modulation`]: BER delle modulazioni digitali, SNR delle analogiche, capacità di
//!   Shannon;
//! - [`cascade`]: guadagno, cifra di rumore e IIP3 di una catena (formula di Friis);
//! - [`tline`]: linee di trasmissione: Z0 dalla geometria, perdite, riflessioni, onda
//!   stazionaria e risposta al gradino.

pub mod antenna;
pub mod cascade;
mod complex;
pub mod equivalent;
pub mod matching;
pub mod modulation;
pub mod network;
pub mod propagation;
pub mod smith;
pub mod spectrum;
pub mod tline;
pub mod touchstone;
pub mod twoport;

pub use complex::Complex;
