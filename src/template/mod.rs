//! The template manifest, its questions, and the values they produce.

mod choice;
mod manifest;
mod question;
#[cfg(test)]
mod schema;
mod value;

pub use choice::{Choice, ChoiceError};
pub use manifest::{
    ComposeDecl, DEFAULT_ROOT, DataSourceDecl, ExtendsDecl, FileDecl, MANIFEST_NAME, Manifest,
    ManifestError, TOP_LEVEL_KEYS, computed_expression,
};
pub use question::{GIT_PREFIX, NumericBound, Question, QuestionKind, is_expression};
pub use value::{Value, ValueError};
