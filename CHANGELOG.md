# Changelog

## 0.4.0 - 2026-11-28

### Fixed

- `Ngrams::distance` summed over a profile's whole n-gram list while serialization kept only the first 400, so a category trained on a longer sample carried a longer tail of penalties and lost to one trained on a shorter sample. With the two samples in this repository, English text was reported as `spanish`. Distance now compares at most `PROFILE_LEN` n-grams, which also makes a model score the same in memory as it does after `persist` and `load`.
- `Categories::set_threshold` accepted every value, including negative ones and values above 1. Its guard read `threshold <= 0.0 && 1.0 <= threshold`, which no value satisfies. `NaN` is rejected too.
- A threshold of 0 made the candidate filter drop every category including the closest, so `get_categories` returned nothing and `get_category` answered `None` for any text. The closest candidate now always survives, and a threshold of 0 means exact ties only.
- `learn_from_directory` silently skipped any sample whose filename was not UTF-8, and reported success having learned nothing from it. It now fails with `Error::UnnamedCategory`.
- `cargo clippy` did not compile the crate at all, because the `set_threshold` guard trips the deny-by-default `impossible_comparisons` lint.

### Added

- `Error`, a concrete error type carrying the path or pattern each failure happened on, and `InvalidThreshold`, kept separate so setting a threshold does not make the caller match on file and parse failures.
- `PROFILE_LEN`, the number of n-grams a stored profile keeps, which callers previously had to hardcode to match.
- `DEFAULT_THRESHOLD`, the threshold `Categories::new` starts with.
- `Ngram::new`, without which the public `From<Vec<Ngram>> for Ngrams` could not be called from outside this crate.
- `Ngrams::iter` and `IntoIterator for &Ngrams`, for walking a profile without the allocation `to_vec` costs.
- `Categories::threshold`, `Default for Categories` and `Debug for Categories`.
- `Ngrams::ngram`, which looks an n-gram up by value, as the counterpart to `position`. It existed but was private.
- Tests for classification, persistence round-tripping and threshold handling, none of which had any, plus a golden snapshot of n-gram extraction and benchmarks under `benches/`.
- `#![forbid(unsafe_code)]`, since nothing in here needs it.
- A changelog, a README whose examples are compiled as doctests, and `docs/algorithm.md`, which puts the method and the constants that decide every outcome in one place, next to a copy of the paper it is checked against.

### Performance

Measured with the benchmarks this release adds, against the same code before any of it landed.

- Assembling a set of fifty four-hundred-n-gram profiles, which is what a consumer with pre-trained profiles pays at startup, is 81% faster. A profile's ranking map is now built on the first lookup rather than at construction, and a trained profile is only ever asked for distances, which read the ranking of the text being classified and never its own.
- Classifying a sentence against fifty profiles is 60% faster, and against two profiles 52% faster.
- Extracting and ranking the n-grams of a document is 58% faster, and of a sentence 63% faster. An n-gram is now cut as a slice of the padded text rather than allocated, so only a first sighting allocates: a nine kilobyte document yields about thirty thousand n-grams of which five and a half thousand are distinct.
- `Ngrams::split` and `split_and_group_by_ngrams` are 13% to 20% faster, with the same output.
- A rank lookup is 42% faster on a hit and 63% on a miss.

Extraction is unchanged to the byte. A golden snapshot of both sample files guards it, and the fifty language profiles of the main downstream consumer regenerate identically.

### Changed

- Edition 2024, with a minimum supported Rust version of 1.86.
- `persist`, `load` and `learn_from_directory` return `Result<_, Error>` instead of forcing JSON and glob failures into an `io::Error` that never said which file it was about.
- `set_threshold` returns `Result<(), InvalidThreshold>` instead of `Result<(), &str>`.
- `get_categories` returns `Vec<(T, u64)>`. Its `Option` was `None` only when nothing had been trained, which was indistinguishable from the empty `Vec` an unmatched sample produced.
- `Ngram::ngram` returns `&str` instead of `&String`.
- `load` reads the model into memory and parses it from the slice rather than streaming it, which the parser can do without looking ahead one byte at a time. A file that is not UTF-8 is reported as `Error::Decode` rather than as `Error::Io`.
- `Ngram` holds named fields instead of a tuple.
- `thiserror` and `rustc-hash` are new dependencies, neither of which pulls in anything of its own. `rustc-hash` gives up collision resistance on the n-gram maps, where the keys are n-grams of the text being categorized rather than anything a caller chooses. The `glob` and `unicode-segmentation` floors moved to 0.3.4 and 1.13.
- The sample files are no longer published to crates.io.

### Removed

- `IoResult`, which named a `std::io::Error` that no function returns any more.
- `#![allow(warnings)]`, which sat one line below `#![deny(missing_docs)]` and had been suppressing every rustc and clippy diagnostic in the crate. `missing_docs` is denied from the manifest instead, so it covers the `learn` binary too.

## 0.3.2 - 2022-01-05

### Fixed

- A packaging problem in 0.3.1.

### Added

- `From<Vec<(T, Vec<&str>)>> for Categories<T>`, for building a set from profiles trained elsewhere.

## 0.3.0 - 2022-01-05

### Changed

- Categories are typed by the caller's own name type rather than always by `String`.

## 0.1.5 - 2021-08-10

### Added

- `Categories::set_threshold`.
- `Ngram` is public, so a profile's entries can be named.
- `Display for Language`.

### Removed

- The `embed/` sub-crate and its generated code, along with the 33 language samples it trained from. Trained language profiles live in [lingo](https://github.com/crodas/lingo-rs).
