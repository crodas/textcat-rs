//! Pins n-gram extraction to a golden snapshot.
//!
//! The optimizations in this crate are required to leave extraction
//! bit-for-bit identical, and a count or a spot-checked rank is too weak to
//! catch a slicing mistake. The Spanish sample carries the non-ASCII cases, so
//! a change that confuses character positions for byte positions fails here.

use textcat::ngram::Ngrams;

/// Renders a ranking as one `rank`, `score`, n-gram line each, so a failure
/// diffs to the n-grams that moved rather than to a mismatched digest.
fn snapshot(text: &str) -> String {
    let mut rendered = String::new();

    for (rank, ngram) in Ngrams::new(text, 5).iter().enumerate() {
        rendered.push_str(&format!(
            "{rank}\t{}\t{}\n",
            ngram.score(),
            ngram.ngram()
        ));
    }

    rendered
}

#[test]
fn english_extraction_matches_the_golden_snapshot() {
    assert_eq!(
        include_str!("english.golden"),
        snapshot(include_str!("english.sample"))
    );
}

#[test]
fn spanish_extraction_matches_the_golden_snapshot() {
    assert_eq!(
        include_str!("spanish.golden"),
        snapshot(include_str!("spanish.sample"))
    );
}

#[test]
fn every_extracted_ngram_is_distinct() {
    let ngrams = Ngrams::new(include_str!("english.sample"), 5);

    for (rank, ngram) in ngrams.iter().enumerate() {
        assert_eq!(
            Some(rank),
            ngrams.position(ngram.ngram()),
            "{:?} does not resolve to its own rank",
            ngram.ngram()
        );
    }
}
