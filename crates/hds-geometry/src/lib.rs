//! Geometry kernel for Home Design Studio.
//!
//! Conventions:
//! - Plan coordinates are metres, `DVec2 { x, y }`, with +y pointing "down" on
//!   screen (same as SVG). 3D coordinates are Y-up: plan `(x, y)` at height `h`
//!   maps to 3D `(x, h, y)`. Viewed from +Y looking down, the 3D scene matches
//!   the 2D plan exactly.
//! - All functions are pure and deterministic so results can be cached by
//!   hashing their inputs.

pub mod mesh;
pub mod polygon;
pub mod roof;
pub mod segment;
pub mod solids;
pub mod furniture;
pub mod exterior;
pub mod triangulate;
pub mod wall;

pub use glam::{DVec2, DVec3};

/// Default geometric tolerance in metres (0.1 mm).
pub const EPS: f64 = 1e-4;

/// Map a plan point at a given height to a 3D point.
#[inline]
pub fn to3(p: DVec2, h: f64) -> DVec3 {
    DVec3::new(p.x, h, p.y)
}
