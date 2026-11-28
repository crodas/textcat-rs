//! Named n-gram profiles, and matching unknown text against them.

use crate::{
    error::{Error, InvalidThreshold},
    ngram::Ngrams,
};
use glob::{Paths, glob};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fmt,
    fs::File,
    io::{Read, Write},
};

/// How much worse than the closest candidate a category may score and still
/// count as a tie.
pub const DEFAULT_THRESHOLD: f32 = 0.03;

/// Stored profiles predate the threshold being configurable, so a file that
/// has no threshold in it loads with this one.
fn default_threshold() -> f32 {
    DEFAULT_THRESHOLD
}

/// How many n-gram lengths to extract. Profiles are only comparable when they
/// were trained with the same value.
const NGRAM_LENGTHS: u8 = 5;

/// One category: a name and the n-grams that characterize it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(bound = "T: Serialize, for<'a> T: Deserialize<'a>")]
struct Category<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    name: T,
    ngrams: Ngrams,
}

impl<T> From<(T, Vec<&str>)> for Category<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    fn from(value: (T, Vec<&str>)) -> Category<T> {
        Self {
            name: value.0,
            ngrams: value.1.into(),
        }
    }
}

impl<T> Category<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    fn distance(&self, ngrams: &Ngrams) -> u64 {
        self.ngrams.distance(ngrams)
    }

    fn to_vec(&self) -> Vec<&str> {
        self.ngrams.to_vec()
    }
}

/// A set of trained categories, ready to classify text or be written to a
/// file.
#[derive(Clone, Serialize, Deserialize)]
#[serde(bound = "T: Serialize, for<'a> T: Deserialize<'a>")]
pub struct Categories<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    /// Version of this crate that wrote the file. Informational: nothing reads
    /// it back.
    version: String,

    /// The categories with their n-grams.
    categories: Vec<Category<T>>,

    /// Not serialized, because it is how a caller wants results filtered
    /// rather than anything about the training.
    #[serde(
        skip_deserializing,
        skip_serializing,
        default = "default_threshold"
    )]
    threshold: f32,
}

impl<T> From<Vec<(T, Vec<&str>)>> for Categories<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    fn from(categories: Vec<(T, Vec<&str>)>) -> Self {
        Self {
            categories: categories.into_iter().map(Into::into).collect(),
            ..Self::new()
        }
    }
}

impl<T> fmt::Debug for Categories<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone + fmt::Debug,
{
    /// Prints the category names rather than their n-grams, of which a trained
    /// set holds thousands.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Categories")
            .field("version", &self.version)
            .field("categories", &self.categories())
            .field("threshold", &self.threshold)
            .finish()
    }
}

impl<T> Default for Categories<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Categories<T>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    /// Creates an empty set, with [`DEFAULT_THRESHOLD`].
    pub fn new() -> Categories<T> {
        Categories {
            categories: Vec::new(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            threshold: DEFAULT_THRESHOLD,
        }
    }

    /// Converts the categories into name and n-gram pairs, which is the shape
    /// [`From`] takes to build them back.
    pub fn to_vec(&self) -> Vec<(T, Vec<&str>)> {
        self.categories
            .iter()
            .map(|category| (category.name.clone(), category.to_vec()))
            .collect()
    }

    /// The window within which runners-up still count as a tie.
    pub fn threshold(&self) -> f32 {
        self.threshold
    }

    /// Sets the window within which runners-up still count as a tie.
    ///
    /// Widening it means more ties, so [`Categories::get_category`] answers
    /// `None` more often and [`Categories::get_categories`] returns more
    /// candidates.
    ///
    /// # Errors
    ///
    /// A threshold outside 0 to 1 inclusive, `NaN` included, is rejected
    /// rather than clamped, since either bound would silently be the opposite
    /// of what the caller asked for.
    pub fn set_threshold(
        &mut self,
        threshold: f32,
    ) -> Result<(), InvalidThreshold> {
        if !(0.0..=1.0).contains(&threshold) {
            return Err(InvalidThreshold(threshold));
        }

        self.threshold = threshold;

        Ok(())
    }

    /// The category of `sample`, or `None` when no single one stands out.
    pub fn get_category(&self, sample: &str) -> Option<T> {
        match self.get_categories(sample).as_slice() {
            [(name, _)] => Some(name.clone()),
            _ => None,
        }
    }

    /// Every candidate within the threshold, closest first, each with its
    /// n-gram distance, where lower is closer.
    ///
    /// The closest candidate is always included, so an empty result means no
    /// categories have been trained.
    pub fn get_categories(&self, sample: &str) -> Vec<(T, u64)> {
        let ngrams = Ngrams::new(sample, NGRAM_LENGTHS);

        let mut candidates = self
            .categories
            .iter()
            .map(|category| (category.distance(&ngrams), category))
            .collect::<Vec<(u64, &Category<T>)>>();

        candidates.sort_by_key(|(distance, _)| *distance);

        let best = match candidates.first() {
            Some((distance, _)) => *distance,
            None => return Vec::new(),
        };

        let window = (((1.0 + self.threshold) * best as f32) as u64)
            .max(best.saturating_add(1));

        candidates
            .iter()
            .filter(|(distance, _)| window > *distance)
            .map(|(distance, category)| (category.name.clone(), *distance))
            .collect()
    }

    /// Writes the categories to `output` as JSON, keeping the closest
    /// [`PROFILE_LEN`](crate::ngram::PROFILE_LEN) n-grams of each.
    pub fn persist(&self, output: &str) -> Result<(), Error> {
        let json = serde_json::to_string(&self).map_err(Error::Encode)?;

        File::create(output)
            .map_err(Error::io(output))?
            .write_all(json.as_bytes())
            .map_err(Error::io(output))?;

        Ok(())
    }

    /// Trains a category called `name` from `sample`.
    pub fn add_category(&mut self, name: T, sample: &str) {
        self.categories.push(Category {
            name,
            ngrams: Ngrams::new(sample, NGRAM_LENGTHS),
        });
    }

    /// The names of every trained category.
    pub fn categories(&self) -> Vec<T> {
        self.categories
            .iter()
            .map(|category| category.name.clone())
            .collect()
    }
}

/// Reads categories written by [`Categories::persist`].
pub fn load<T>(path: &str) -> Result<Categories<T>, Error>
where
    for<'a> T: PartialEq<T> + Serialize + Deserialize<'a> + Clone,
{
    let mut file = File::open(path).map_err(Error::io(path))?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).map_err(Error::io(path))?;

    serde_json::from_slice(&buf).map_err(|source| Error::Decode {
        path: path.into(),
        source,
    })
}

/// Trains one category per `*.sample` file in `path`, named after the file.
///
/// Sample contents are read lossily, so a stray non-UTF-8 byte costs one
/// replacement character rather than the whole category.
pub fn learn_from_directory(path: &str) -> Result<Categories<String>, Error> {
    let mut content = Categories::new();

    for entry in get_files_from_directory(path)? {
        let sample = entry?;

        let name = sample
            .file_stem()
            .and_then(OsStr::to_str)
            .ok_or_else(|| Error::UnnamedCategory(sample.clone()))?
            .to_string();

        let mut buf: Vec<u8> = Vec::new();
        File::open(&sample)
            .map_err(Error::io(&sample))?
            .read_to_end(&mut buf)
            .map_err(Error::io(&sample))?;

        content.add_category(name, &String::from_utf8_lossy(&buf));
    }

    Ok(content)
}

/// Lists the sample files in `path`.
fn get_files_from_directory(path: &str) -> Result<Paths, Error> {
    let pattern = format!("{path}/*.sample");

    match glob(&pattern) {
        Ok(paths) => Ok(paths),
        Err(source) => Err(Error::Pattern { pattern, source }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_files_listing_in_path() {
        let mut found: Vec<PathBuf> = get_files_from_directory("tests")
            .expect("tests is a valid glob pattern")
            .map(|path| path.expect("read directory entry"))
            .collect();

        found.sort();

        assert_eq!(
            vec![
                ["tests", "english.sample"].iter().collect::<PathBuf>(),
                ["tests", "spanish.sample"].iter().collect::<PathBuf>(),
            ],
            found
        );
    }

    #[test]
    fn test_learn_from_directory() {
        let mut learned = learn_from_directory("tests")
            .expect("train from tests")
            .categories();

        learned.sort();

        assert_eq!(vec!["english", "spanish"], learned);
    }
}
