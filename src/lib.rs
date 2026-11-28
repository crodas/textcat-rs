//! N-gram text categorization, after Cavnar and Trenkle.
//!
//! Training ranks the n-grams of a sample text by frequency. Classifying ranks
//! the n-grams of an unknown text the same way and picks the category whose
//! ranking it displaces least, so no category is ever a hard match or a hard
//! miss, only closer or further.
//!
//! [`Categories::get_category`](crate::category::Categories::get_category) answers only when one category stands out, so
//! a sample that is too short, or that two categories explain equally well,
//! gives `None` rather than a guess. [`Categories::get_categories`](crate::category::Categories::get_categories) shows the
//! runners-up and their distances when it does.
//!
//! ```
//! use textcat::category::Categories;
//!
//! let mut categories = Categories::new();
//!
//! categories.add_category(
//!     "english".to_string(),
//!     "Everyone has the right to education. Education shall be free, at \
//!      least in the elementary and fundamental stages. Elementary education \
//!      shall be compulsory. Technical and professional education shall be \
//!      made generally available.",
//! );
//! categories.add_category(
//!     "spanish".to_string(),
//!     "Toda persona tiene derecho a la educación. La educación debe ser \
//!      gratuita, al menos en lo concerniente a la instrucción elemental y \
//!      fundamental. La instrucción elemental será obligatoria. El acceso a \
//!      los estudios técnicos deberá ser generalizado.",
//! );
//!
//! assert_eq!(
//!     Some("spanish".to_string()),
//!     categories.get_category("Nadie será sometido a torturas ni a penas"),
//! );
//! ```
//!
//! [`Ngrams`](crate::ngram::Ngrams) is the layer underneath, for callers that
//! want the n-grams of a text rather than a category for it.

#![forbid(unsafe_code)]

pub mod category;
mod error;
pub mod ngram;

pub use crate::category::DEFAULT_THRESHOLD;
pub use crate::error::{Error, InvalidThreshold};
pub use crate::ngram::PROFILE_LEN;

/// Compiles the README's examples as doctests so they cannot drift from the
/// API.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct Readme;
