//! Errors returned by this crate.

use std::{
    io,
    path::{Path, PathBuf},
};
use thiserror::Error;

/// Anything that can go wrong reading, writing or training categories.
#[derive(Debug, Error)]
pub enum Error {
    /// An `io::Error` never says which file it was about, so the path travels
    /// with it.
    #[error("{}: {source}", path.display())]
    Io {
        /// File being opened, read or written.
        path: PathBuf,
        /// Failure reported by the operating system.
        source: io::Error,
    },

    /// Kept apart from [`Error::Encode`] because a corrupt file is the
    /// caller's input while a failed encode is this crate's bug.
    #[error("{} is not a valid categories file: {source}", path.display())]
    Decode {
        /// File whose contents could not be parsed.
        path: PathBuf,
        /// Position and reason reported by `serde_json`.
        source: serde_json::Error,
    },

    /// Carries no path because the file is never touched until encoding has
    /// succeeded.
    #[error("the categories could not be serialized: {0}")]
    Encode(#[source] serde_json::Error),

    /// Carries the pattern because `glob::PatternError` only reports an offset
    /// into it.
    #[error("{pattern} is not a valid glob pattern: {source}")]
    Pattern {
        /// Pattern built from the directory the caller asked for.
        pattern: String,
        /// Offset and reason reported by `glob`.
        source: glob::PatternError,
    },

    /// Transparent because `glob::GlobError` already names the entry it could
    /// not read.
    #[error(transparent)]
    Entry(#[from] glob::GlobError),

    /// A category is named after its file, so a stem that is not UTF-8 would
    /// leave one nameless.
    #[error("{} has no UTF-8 file stem to name a category after", _0.display())]
    UnnamedCategory(PathBuf),
}

impl Error {
    /// Builds a `map_err` closure, because every I/O failure in this crate
    /// owes the caller the path it happened on.
    pub(crate) fn io<P: AsRef<Path>>(
        path: P,
    ) -> impl FnOnce(io::Error) -> Self {
        let path = path.as_ref().to_path_buf();
        move |source| Self::Io { path, source }
    }
}

/// A threshold outside the range [`Categories::set_threshold`] accepts.
///
/// Separate from [`enum@Error`] so setting a threshold does not make the caller
/// match on file and parse failures that cannot happen.
///
/// [`Categories::set_threshold`]: crate::category::Categories::set_threshold
#[derive(Clone, Copy, Debug, Error, PartialEq)]
#[error("threshold {0} is not between 0 and 1")]
pub struct InvalidThreshold(
    /// The value offered, kept so the caller can name it in its own message.
    pub f32,
);
