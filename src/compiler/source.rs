//! Keep source locations tied to the text that produced them.

use ariadne::{Cache, Source};
use std::{collections::HashMap, fmt, ops::Range, path::PathBuf};

/// Source path and half-open UTF-8 byte range in the original file.
pub type Span = (PathBuf, Range<usize>);

/// A parsed value paired with the location of its original spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spanned<T> {
    /// Decoded value used for name lookup or validation.
    pub value: T,
    /// Byte range in the source, which can differ in length from the decoded value.
    pub span: Span,
}

/// Keep the exact text seen by the parser, even if the file changes later.
#[derive(Default)]
pub struct Sources(HashMap<PathBuf, Source<String>>);

impl Sources {
    /// Cache a file under the exact path used by its spans. Replacing the text
    /// invalidates spans computed from the previous contents.
    pub fn insert(&mut self, path: PathBuf, text: String) {
        self.0.insert(path, Source::from(text));
    }
}

/// Ariadne uses the path both to retrieve a snapshot and to label its snippets.
impl Cache<PathBuf> for Sources {
    type Storage = String;

    /// Serve the snapshot without reopening the file.
    fn fetch(&mut self, id: &PathBuf) -> Result<&Source<String>, impl fmt::Debug> {
        self.0.get(id).ok_or("source not loaded")
    }

    /// Format the path for display while keeping the original path as the cache key.
    fn display<'a>(&self, id: &'a PathBuf) -> Option<impl fmt::Display + 'a> {
        Some(id.display())
    }
}
