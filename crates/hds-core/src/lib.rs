//! Core parametric building model for Home Design Studio.
//!
//! The [`Document`] is the single source of truth. Every mutation goes through
//! a typed [`Command`], is executed inside an [`edit::Editor`] transaction and
//! produces a [`ChangeSet`] of per-entity before/after states. Change sets drive
//! undo/redo, incremental 3D regeneration and UI updates.

pub mod commands;
pub mod edit;
pub mod error;
pub mod history;
pub mod ids;
pub mod materials;
pub mod model;
pub mod styles;

pub use commands::{execute, Command};
pub use edit::{Change, ChangeSet};
pub use error::{CoreError, CoreResult};
pub use history::History;
pub use ids::*;
pub use model::*;

pub use glam::DVec2;
