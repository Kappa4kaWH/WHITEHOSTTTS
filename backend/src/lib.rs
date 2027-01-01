//! Ядро Stream Assistant. Не залежить від вікна програми, тому працює й тестується окремо.

pub mod bus;
pub mod error;
pub mod metrics;
pub mod model;
pub mod settings;
pub mod storage;

pub use error::{Error, Result};
