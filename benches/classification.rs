//! Measures the two shapes a consumer with many categories runs: building the
//! category set once, then classifying repeatedly against it.

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use textcat::{
    PROFILE_LEN,
    category::Categories,
    ngram::Ngrams,
};

/// Matches the number of languages the main downstream consumer carries, so
/// the per-classification lookup count is realistic.
const PROFILES: usize = 50;

const DOCUMENT: &str = include_str!("fixtures/english.sample");

const SHORT: &str =
    "No one shall be subjected to torture or to cruel, inhuman or degrading \
     treatment or punishment.";

/// Profiles that differ from one another, by rotating one ranking, so the
/// distances spread out and the sort and threshold filter do real work rather
/// than seeing one repeated value.
fn profile_table(ngrams: &Ngrams) -> Vec<(String, Vec<&str>)> {
    let ranked = ngrams.to_vec();

    (0..PROFILES)
        .map(|index| {
            let offset = (index * 7) % ranked.len();
            let rotated = ranked[offset..]
                .iter()
                .chain(ranked[..offset].iter())
                .take(PROFILE_LEN)
                .copied()
                .collect();

            (format!("category{index}"), rotated)
        })
        .collect()
}

fn building(c: &mut Criterion) {
    let ngrams = Ngrams::new(DOCUMENT, 5);
    let table = profile_table(&ngrams);

    c.bench_function("categories/build/50x400", |b| {
        b.iter_batched(
            || table.clone(),
            |table| Categories::from(black_box(table)),
            BatchSize::SmallInput,
        )
    });
}

fn classifying(c: &mut Criterion) {
    let ngrams = Ngrams::new(DOCUMENT, 5);
    let categories = Categories::from(profile_table(&ngrams));

    let mut group = c.benchmark_group("classify");

    group.bench_function("short/50_profiles", |b| {
        b.iter(|| categories.get_categories(black_box(SHORT)))
    });
    group.bench_function("document/50_profiles", |b| {
        b.iter(|| categories.get_categories(black_box(DOCUMENT)))
    });

    let mut pair: Categories<String> = Categories::new();
    pair.add_category("english".to_string(), DOCUMENT);
    pair.add_category("short".to_string(), SHORT);

    group.bench_function("short/2_profiles", |b| {
        b.iter(|| pair.get_categories(black_box(SHORT)))
    });

    group.finish();
}

criterion_group!(benches, building, classifying);
criterion_main!(benches);
