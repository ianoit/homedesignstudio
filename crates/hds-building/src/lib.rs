//! Building engine.
//!
//! - [`rooms`]: derives rooms from walls and attaches persistent room tags.
//! - [`scene`]: turns the parametric model into renderable meshes, as a set
//!   of independent elements with content hashes.
//! - [`engine`]: owns the document + history and produces incremental
//!   [`scene::ScenePatch`]es after every command.

pub mod assets;
pub mod engine;
pub mod furnishing;
pub mod rooms;
pub mod scene;
pub mod stairs;
pub mod sun;

pub use engine::{Batch, Engine, Snapshot, Update};
pub use furnishing::{Assets, LightInfo, LightKind, PlanItem, PlanItemKind};
pub use rooms::Room;
pub use scene::{ElementKind, RoofInfo, SceneElement, ScenePatch};
pub use stairs::StairInfo;
pub use sun::SunInfo;
