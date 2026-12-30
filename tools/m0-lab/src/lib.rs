//! M0 prototypes. Ownership and every function are documented under docs/code.

pub mod assets;
#[cfg(all(feature = "editor", windows))]
pub mod editor;
pub mod metrics;
#[cfg(feature = "gpu")]
pub mod renderer;
pub mod runtime;
#[cfg(feature = "player")]
pub mod standalone;
