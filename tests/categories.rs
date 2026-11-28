//! Exercises the crate as an external consumer would, training from the
//! `*.sample` files alongside this file.

use std::{env, fs, path::PathBuf, process};
use textcat::{
    Error, InvalidThreshold,
    category::{Categories, learn_from_directory, load},
};

/// Held-out text, so a passing test says the profile generalizes rather than
/// that it memorized the sample.
const ENGLISH: &str = "No one shall be subjected to torture or to cruel, \
                       inhuman or degrading treatment or punishment.";
const SPANISH: &str = "Nadie será sometido a torturas ni a penas o tratos \
                       crueles, inhumanos o degradantes.";

fn trained() -> Categories<String> {
    learn_from_directory("tests").expect("train from the sample directory")
}

/// Names a path under the system temp directory that no other test in this
/// binary will collide with.
fn scratch(name: &str) -> PathBuf {
    let path =
        env::temp_dir().join(format!("textcat-{}-{name}", process::id()));

    let _ = fs::remove_dir_all(&path);
    let _ = fs::remove_file(&path);

    path
}

#[test]
fn held_out_text_identifies_as_its_own_category() {
    let categories = trained();

    assert_eq!(
        Some("english".to_string()),
        categories.get_category(ENGLISH)
    );
    assert_eq!(
        Some("spanish".to_string()),
        categories.get_category(SPANISH)
    );
}

#[test]
fn a_persisted_model_scores_the_same_as_the_one_it_came_from() {
    let path = scratch("roundtrip.json");
    let trained = trained();

    trained
        .persist(&path.to_string_lossy())
        .expect("write the model");

    let loaded: Categories<String> =
        load(&path.to_string_lossy()).expect("read the model back");

    for sample in [ENGLISH, SPANISH] {
        assert_eq!(
            trained.get_categories(sample),
            loaded.get_categories(sample),
            "scores diverged for {sample:?}"
        );
    }

    assert_eq!(trained.categories(), loaded.categories());

    fs::remove_file(&path).expect("clean up the model");
}

#[test]
fn a_threshold_outside_zero_to_one_is_rejected() {
    let mut categories = trained();

    assert_eq!(Err(InvalidThreshold(-0.1)), categories.set_threshold(-0.1));
    assert_eq!(Err(InvalidThreshold(1.1)), categories.set_threshold(1.1));
    assert!(categories.set_threshold(f32::NAN).is_err());

    assert!(categories.set_threshold(0.0).is_ok());
    assert!(categories.set_threshold(1.0).is_ok());
    assert_eq!(1.0, categories.threshold());
}

#[test]
fn the_closest_candidate_survives_the_narrowest_threshold() {
    let mut categories = trained();
    categories.set_threshold(0.0).expect("zero is in range");

    assert_eq!(1, categories.get_categories(ENGLISH).len());
    assert_eq!(
        Some("english".to_string()),
        categories.get_category(ENGLISH)
    );
}

#[test]
fn a_wider_threshold_keeps_at_least_as_many_candidates() {
    let mut categories = trained();

    categories.set_threshold(0.0).expect("zero is in range");
    let narrow = categories.get_categories(ENGLISH).len();

    categories.set_threshold(1.0).expect("one is in range");
    let wide = categories.get_categories(ENGLISH).len();

    assert!(wide >= narrow, "{wide} candidates is fewer than {narrow}");
}

#[test]
fn an_untrained_set_has_no_candidates() {
    let categories: Categories<String> = Categories::default();

    assert!(categories.get_categories(ENGLISH).is_empty());
    assert_eq!(None, categories.get_category(ENGLISH));
}

#[test]
fn a_directory_with_no_samples_trains_nothing() {
    let path = scratch("empty");
    fs::create_dir_all(&path).expect("create an empty directory");

    let categories = learn_from_directory(&path.to_string_lossy())
        .expect("an empty directory is not an error");

    assert!(categories.categories().is_empty());

    fs::remove_dir_all(&path).expect("clean up the directory");
}

#[test]
fn loading_a_missing_file_reports_the_path() {
    let path = scratch("absent.json");

    match load::<String>(&path.to_string_lossy()) {
        Err(Error::Io { path: reported, .. }) => assert_eq!(path, reported),
        other => panic!("expected an Io error, got {other:?}"),
    }
}

#[test]
fn loading_a_file_that_is_not_a_model_reports_a_decode_error() {
    let path = scratch("garbage.json");
    fs::write(&path, "this is not JSON").expect("write the garbage file");

    match load::<String>(&path.to_string_lossy()) {
        Err(Error::Decode { path: reported, .. }) => {
            assert_eq!(path, reported)
        }
        other => panic!("expected a Decode error, got {other:?}"),
    }

    fs::remove_file(&path).expect("clean up the garbage file");
}
