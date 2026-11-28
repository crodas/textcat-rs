//! Measures n-gram extraction, where most of this crate's work happens.

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use textcat::ngram::Ngrams;

/// A one-sentence sample, which is the shape a classification extracts from.
const SHORT: &str =
    "hi there, this is a test. Something else needs to be done.";

/// A full document, which is the shape training extracts from. Kept here
/// rather than read from `tests/` so the benchmark does not depend on files
/// the package excludes.
const DOCUMENT: &str = include_str!("fixtures/english.sample");

fn extraction(c: &mut Criterion) {
    let mut group = c.benchmark_group("extract");

    group.bench_function("parse_text/short", |b| {
        b.iter(|| Ngrams::parse_text(black_box(SHORT), 5))
    });
    group.bench_function("parse_text/document", |b| {
        b.iter(|| Ngrams::parse_text(black_box(DOCUMENT), 5))
    });
    group.bench_function("ngrams_new/short", |b| {
        b.iter(|| Ngrams::new(black_box(SHORT), 5))
    });
    group.bench_function("ngrams_new/document", |b| {
        b.iter(|| Ngrams::new(black_box(DOCUMENT), 5))
    });

    group.finish();
}

/// The two shapes a downstream caller uses `split` in.
fn splitting(c: &mut Criterion) {
    let mut group = c.benchmark_group("split");

    group.bench_function("1_5/document", |b| {
        b.iter(|| Ngrams::split(black_box(DOCUMENT), 1, 5))
    });
    group.bench_function("5_6/document", |b| {
        b.iter(|| Ngrams::split(black_box(DOCUMENT), 5, 6))
    });

    group.finish();
}

/// Isolates the index, so a change to how ranks are looked up is visible on
/// its own.
fn lookup(c: &mut Criterion) {
    let ngrams = Ngrams::new(DOCUMENT, 5);
    let present = ngrams
        .get_by_position(100)
        .map(|ngram| ngram.ngram().to_string())
        .unwrap_or_default();

    let mut group = c.benchmark_group("lookup");

    group.bench_function("position/hit", |b| {
        b.iter(|| ngrams.position(black_box(&present)))
    });
    group.bench_function("position/miss", |b| {
        b.iter(|| ngrams.position(black_box("\u{1f980}zzz")))
    });

    group.finish();
}

criterion_group!(benches, extraction, splitting, lookup);
criterion_main!(benches);
