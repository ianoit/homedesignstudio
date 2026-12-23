//! Strongly typed identifiers. Each is a UUID serialised as a string.
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Debug,
            Clone,
            Copy,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            Serialize,
            Deserialize,
            ts_rs::TS,
        )]
        #[serde(transparent)]
        #[ts(type = "string")]
        pub struct $name(pub Uuid);
        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(LevelId);
id_type!(WallId);
id_type!(OpeningId);
id_type!(RoomTagId);
id_type!(ColumnId);
id_type!(AnnotationId);
id_type!(StairId);
id_type!(RoofId);
id_type!(BalconyId);
id_type!(FurnitureId);
id_type!(FenceId);
id_type!(StructureId);
id_type!(ViewId);
