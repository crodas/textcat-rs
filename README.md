# textcat

[![crates.io](https://img.shields.io/crates/v/textcat.svg)](https://crates.io/crates/textcat)
[![docs.rs](https://docs.rs/textcat/badge.svg)](https://docs.rs/textcat)
[![CI](https://github.com/crodas/textcat-rs/actions/workflows/rust.yml/badge.svg)](https://github.com/crodas/textcat-rs/actions/workflows/rust.yml)

N-gram text categorization, after Cavnar and Trenkle. Training ranks the n-grams of a sample by frequency; classifying ranks an unknown text the same way and picks the category whose ranking it displaces least.

This is the low level library. [Lingo](https://github.com/crodas/lingo-rs) is built on it and ships trained profiles for 49 human languages, so reach for that one if detecting a language is all you need.

[docs/algorithm.md](docs/algorithm.md) walks through the method and the constants that decide every outcome.

```sh
cargo add textcat
```

## Classifying text

`get_category` answers only when one category stands out. A sample that is too short, or that two categories explain equally well, gives `None` rather than a guess.

```rust
use textcat::category::Categories;

let mut categories = Categories::new();

categories.add_category(
    "english".to_string(),
    "Everyone has the right to education. Education shall be free, at least \
     in the elementary and fundamental stages. Elementary education shall be \
     compulsory. Technical and professional education shall be made \
     generally available.",
);
categories.add_category(
    "spanish".to_string(),
    "Toda persona tiene derecho a la educación. La educación debe ser \
     gratuita, al menos en lo concerniente a la instrucción elemental y \
     fundamental. La instrucción elemental será obligatoria. El acceso a los \
     estudios técnicos deberá ser generalizado.",
);

assert_eq!(
    Some("english".to_string()),
    categories.get_category("No one shall be held in slavery or servitude"),
);
```

## Seeing the runners-up

`get_categories` returns every candidate inside the threshold, closest first, with its n-gram distance. Lower is closer. The closest candidate is always there, so an empty result means nothing has been trained yet.

```rust
use textcat::category::Categories;

let categories: Categories<String> = Categories::new();
assert!(categories.get_categories("anything").is_empty());
```

## Choosing how strict to be

A candidate counts as a tie when it falls within the threshold of the closest one, and `get_category` stays silent while a tie lasts. Widen it to get fewer answers and more candidates, narrow it to get more single answers. The default is `DEFAULT_THRESHOLD`, three percent.

```rust
use textcat::{DEFAULT_THRESHOLD, InvalidThreshold, category::Categories};

let mut categories: Categories<String> = Categories::new();

assert_eq!(0.03, DEFAULT_THRESHOLD);
assert_eq!(DEFAULT_THRESHOLD, categories.threshold());
assert!(categories.set_threshold(0.0).is_ok());
assert!(categories.set_threshold(1.0).is_ok());
assert_eq!(Err(InvalidThreshold(1.5)), categories.set_threshold(1.5));
assert_eq!(1.0, categories.threshold());
```

## Naming categories with your own type

A category name is whatever type you give it, as long as it is `PartialEq + Serialize + Deserialize + Clone`, so an id or an enum works where a `String` would mean looking the real thing up again.

```rust
use textcat::category::Categories;

let mut categories: Categories<u32> = Categories::new();

categories.add_category(1, "the quick brown fox jumps over the lazy dog");
categories.add_category(2, "el zorro marrón salta sobre el perro perezoso");

assert_eq!(Some(1), categories.get_category("the dog and the fox"));
```

## Training from a directory

Every `*.sample` file in the directory becomes a category named after the file, so `english.sample` trains `"english"`. This repository keeps its two in `tests/`.

```rust,no_run
use textcat::category::learn_from_directory;

let categories = learn_from_directory("tests")?;

println!("{:?}", categories.categories());
# Ok::<(), textcat::Error>(())
```

The `learn` binary does the same from a shell, and writes the result where `load` can read it:

```sh
cargo run --bin learn tests profiles.json
```

## Saving and loading a model

`persist` keeps the closest `PROFILE_LEN` n-grams of each category and drops their counts, since only rank order affects a distance. A model scores the same before and after a round trip.

```rust,no_run
use textcat::category::{Categories, load};

let mut categories = Categories::new();
categories.add_category("english".to_string(), "some sample text");
categories.persist("profiles.json")?;

let categories: Categories<String> = load("profiles.json")?;
# Ok::<(), textcat::Error>(())
```

Every failure names the file it happened on, and a corrupt model is an `Error::Decode` rather than an `Error::Io`, so a caller can tell a missing file from an unparsable one.

```rust
use textcat::{Error, category::load};

let error = load::<String>("no/such/profiles.json").expect_err("no such file");

assert!(matches!(error, Error::Io { .. }));
```

## Reusing profiles without a file

`to_vec` hands back the ranked n-grams of every category, which is the shape `From` takes to build the set again, for callers that keep their profiles somewhere this crate knows nothing about. Truncate each one to `PROFILE_LEN` to get what `persist` would have written. `From` starts at `DEFAULT_THRESHOLD`, so a set that had its threshold changed needs it set again.

```rust
use textcat::{PROFILE_LEN, category::Categories};

let mut trained = Categories::new();
trained.add_category("english".to_string(), "the quick brown fox");
trained.add_category("spanish".to_string(), "el zorro marrón rápido");

let profiles: Vec<(String, Vec<&str>)> = trained
    .to_vec()
    .into_iter()
    .map(|(name, ngrams)| {
        (name, ngrams.into_iter().take(PROFILE_LEN).collect())
    })
    .collect();

let rebuilt = Categories::from(profiles);

assert_eq!(trained.categories(), rebuilt.categories());
assert_eq!(
    trained.get_categories("the brown fox"),
    rebuilt.get_categories("the brown fox"),
);
```

## Working with n-grams directly

`Ngrams` is the layer underneath, for callers that want the n-grams of a text rather than a category for it. Words are prefixed with `_` so an n-gram spanning a word boundary stays distinguishable from the same letters inside a word.

```rust
use textcat::ngram::Ngrams;

let ngrams = Ngrams::new("the quick brown fox", 3);

assert_eq!(Some(0), ngrams.position("o"));
assert_eq!(2, ngrams.ngram("o").expect("o was seen twice").score());
assert!(ngrams.ngram("qu").is_some());
assert!(ngrams.ngram("zz").is_none());
```

## Walking and scoring a profile

`iter` walks a profile in rank order without the allocation `to_vec` costs. `distance` is the comparison every classification is built out of, and a profile ranked somewhere else goes in through `Ngram::new`.

```rust
use textcat::ngram::{Ngram, Ngrams};

let english = Ngrams::new("the quick brown fox jumps over the lazy dog", 3);
let spanish = Ngrams::new("el zorro marrón salta sobre el perro perezoso", 3);

let top: Vec<&str> = english.iter().take(3).map(Ngram::ngram).collect();
assert_eq!(3, top.len());

assert!(english.distance(&english) < english.distance(&spanish));

let handmade = Ngrams::from(vec![Ngram::new("_t", 0), Ngram::new("th", 0)]);

assert_eq!(Some(1), handmade.position("th"));
assert_eq!(2, handmade.len());
```

## License

MIT
