//! # electron-core
//!
//! Il modello del circuito di ElectrON: i componenti con i loro parametri, lo schema
//! disegnato sulla griglia, l'estrazione della netlist e il salvataggio su file.
//! Non dipende né dall'interfaccia né dal simulatore.

pub mod catalog;
pub mod component;
pub mod export;
pub mod file;
pub mod netlist;
pub mod schematic;
pub mod titleblock;
pub mod units;

pub use component::{
    BjtModel, BjtPolarity, ComponentKind, Darlington, DiodeModel, DriverModel, GateFunction,
    LogicFamily, LogicModel, MosChannel, MosfetModel, OpAmpModel, RegulatorModel, TimerModel,
    Waveform,
};
pub use netlist::{Element, Netlist, NetlistError, NodeId, GROUND};
pub use schematic::{Component, ComponentId, Point, Rotation, Schematic, Wire};
pub use titleblock::TitleBlock;
