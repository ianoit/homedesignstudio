use thiserror::Error;

/// User-facing validation and command errors. Messages are written for
/// non-technical users because they are shown directly in the UI.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum CoreError {
    #[error("The {kind} you selected no longer exists.")]
    NotFound { kind: &'static str },
    #[error("Walls must be at least {min_cm} cm long.")]
    WallTooShort { min_cm: f64 },
    #[error("{0}")]
    InvalidValue(String),
    #[error("The {0} does not fit on this wall. Try a smaller size or a longer wall.")]
    OpeningDoesNotFit(&'static str),
    #[error("The {0} overlaps another door or window on this wall.")]
    OpeningOverlap(&'static str),
    #[error("A building needs at least one floor.")]
    LastLevel,
    #[error("Nothing to do.")]
    NoOp,
    /// A bug stopped the command; the document was left as it was.
    #[error("Something went wrong while trying to \"{0}\". Nothing was changed and your work is safe. Please report this problem.")]
    Internal(&'static str),
}

pub type CoreResult<T> = Result<T, CoreError>;
