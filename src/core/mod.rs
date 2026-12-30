//! The mutation loop. Knows no database: everything it needs from one is in [`target::Target`].

pub mod command;
pub mod error;
pub mod mutant;
pub mod target;

pub use error::{Error, Result};
