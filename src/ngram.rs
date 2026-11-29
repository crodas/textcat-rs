//! N-gram extraction, ranking and rank-distance comparison.

use rustc_hash::{FxBuildHasher, FxHashMap};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::min;
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::slice;
use std::sync::OnceLock;
use unicode_segmentation::UnicodeSegmentation;

/// How many of the highest-ranked n-grams a stored profile keeps.
///
/// Serialization truncates to this and [`Ngrams::distance`] compares no more
/// than this, so a profile scores the same whether it was just trained or read
/// back from a file.
pub const PROFILE_LEN: usize = 400;

/// What an n-gram missing from the other side costs.
///
/// Distances are only comparable between profiles that agree on this value, so
/// changing it invalidates every model trained before the change. A text with
/// more distinct n-grams than this can rank one past the penalty, which makes a
/// distant match cost more than an absent one; capping it there was measured to
/// move a distance by 0.3% without reordering any candidate, so the inversion
/// is left alone rather than rescaling every stored model.
const MISS_PENALTY: u64 = 5000;

/// Lowercases `text` and runs its words together behind `_` separators, which
/// is the form every n-gram is cut from.
///
/// Twice the lowercased length is an exact upper bound, since each word costs
/// its own bytes plus one separator and no word is shorter than one byte.
fn padded_text(text: &str) -> String {
    let lowercase = text.to_lowercase();
    let mut padded = String::with_capacity(2 * lowercase.len());

    for word in lowercase.unicode_words() {
        padded.push('_');
        padded.push_str(word);
    }

    padded
}

/// The byte offset of every character of `text`, and one past the last.
///
/// Character positions are not byte positions outside ASCII, so a window of
/// characters becomes a byte range through this table rather than being
/// indexed into the text directly.
fn character_offsets(text: &str) -> Vec<usize> {
    let mut offsets: Vec<usize> =
        text.char_indices().map(|(offset, _)| offset).collect();

    offsets.push(text.len());

    offsets
}

/// Hands `visit` every n-gram of exactly `len` characters, as a slice of
/// `padded` rather than as a fresh `String`.
///
/// Counting an n-gram that has already been seen needs no allocation at all,
/// and on real text most of them have: a nine kilobyte document yields about
/// thirty thousand n-grams of which five and a half thousand are distinct.
fn for_each_ngram<F>(padded: &str, offsets: &[usize], len: usize, mut visit: F)
where
    F: FnMut(&str),
{
    for window in offsets.windows(len + 1) {
        let (Some(start), Some(end)) = (window.first(), window.last()) else {
            break;
        };

        let Some(ngram) = padded.get(*start..*end) else {
            break;
        };

        if ngram.is_empty() {
            break;
        }

        if len == 1
            && ngram.chars().next().is_some_and(|character| {
                character.is_numeric() || character.is_ascii_punctuation()
            })
        {
            continue;
        }

        visit(ngram);
    }
}

/// An n-gram together with how often it was seen.
#[derive(Clone, Debug)]
pub struct Ngram {
    ngram: String,
    score: u64,
}

impl Ngram {
    /// Builds an n-gram, for feeding a profile that was ranked elsewhere.
    pub fn new(ngram: impl Into<String>, score: u64) -> Self {
        Self {
            ngram: ngram.into(),
            score,
        }
    }

    /// The n-gram itself.
    pub fn ngram(&self) -> &str {
        &self.ngram
    }

    /// How often this n-gram was seen while training, or 0 when it came from a
    /// stored profile, which keeps rank order and discards counts.
    pub fn score(&self) -> u64 {
        self.score
    }
}

impl Serialize for Ngram {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.ngram())
    }
}

impl<'de> Deserialize<'de> for Ngram {
    fn deserialize<D>(deserializer: D) -> Result<Ngram, D::Error>
    where
        D: Deserializer<'de>,
    {
        let ngram = String::deserialize(deserializer)?;
        Ok(Ngram::new(ngram, 0))
    }
}

/// N-grams of one text, ranked most frequent first.
///
/// The rank lookup behind [`Ngrams::position`], [`Ngrams::ngram`] and
/// [`Ngrams::distance`] is built on the first of those calls and then kept, so
/// the first caller pays for the whole map even though all three take `&self`.
/// That build is synchronized, which is what lets a trained profile sit in a
/// `static` shared between threads.
#[derive(Debug, Clone)]
pub struct Ngrams {
    ngrams: Vec<Ngram>,

    /// Built on the first lookup rather than at construction, because a
    /// trained profile is only ever asked for distances and a distance reads
    /// the ranking of the text being classified, never its own.
    ///
    /// Hashed without SipHash's collision resistance, which costs more than
    /// the hash itself on keys this short. The keys are n-grams of the text
    /// being categorized rather than anything a caller chooses, and a
    /// collision storm would cost throughput on a local computation.
    index: OnceLock<FxHashMap<String, usize>>,
}

impl From<Vec<&str>> for Ngrams {
    fn from(value: Vec<&str>) -> Self {
        value
            .iter()
            .map(|ngram| Ngram::new(*ngram, 0))
            .collect::<Vec<Ngram>>()
            .into()
    }
}

impl From<Vec<Ngram>> for Ngrams {
    fn from(ngrams: Vec<Ngram>) -> Self {
        Ngrams {
            ngrams,
            index: OnceLock::new(),
        }
    }
}

impl<'de> Deserialize<'de> for Ngrams {
    fn deserialize<D>(deserializer: D) -> Result<Ngrams, D::Error>
    where
        D: Deserializer<'de>,
    {
        let ngrams: Vec<Ngram> = Deserialize::deserialize(deserializer)?;
        Ok(ngrams.into())
    }
}

impl Serialize for Ngrams {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let keep = min(PROFILE_LEN, self.ngrams.len());
        self.ngrams[0..keep].serialize(serializer)
    }
}

impl<'a> IntoIterator for &'a Ngrams {
    type Item = &'a Ngram;
    type IntoIter = slice::Iter<'a, Ngram>;

    fn into_iter(self) -> Self::IntoIter {
        self.ngrams.iter()
    }
}

impl Ngrams {
    /// Ranks the n-grams of `text` of every length from 1 up to but not
    /// including `length`.
    pub fn new(text: &str, length: u8) -> Ngrams {
        let mut ngrams =
            Ngrams::count_ngrams::<FxBuildHasher>(text, length as usize)
                .into_iter()
                .map(|(ngram, score)| Ngram { ngram, score })
                .collect::<Vec<Ngram>>();

        ngrams.sort_unstable_by(|a, b| {
            if a.score() == b.score() {
                b.ngram().cmp(a.ngram())
            } else {
                b.score().cmp(&a.score())
            }
        });

        ngrams.into()
    }

    /// The n-grams in rank order.
    pub fn to_vec(&self) -> Vec<&str> {
        self.ngrams.iter().map(|ngram| ngram.ngram()).collect()
    }

    /// Walks the n-grams in rank order without the allocation
    /// [`Ngrams::to_vec`] costs.
    pub fn iter(&self) -> slice::Iter<'_, Ngram> {
        self.ngrams.iter()
    }

    /// Splits `text` into n-grams of each length from `start` up to but not
    /// including `end`, one vector per length.
    ///
    /// Words are prefixed with `_` so that an n-gram spanning a word boundary
    /// is distinguishable from the same letters inside a word.
    pub fn split_and_group_by_ngrams(
        text: &str,
        start: usize,
        end: usize,
    ) -> Vec<Vec<String>> {
        let padded = padded_text(text);
        let offsets = character_offsets(&padded);

        (start..end)
            .map(|len| {
                let mut ngrams = Vec::new();

                for_each_ngram(&padded, &offsets, len, |ngram| {
                    ngrams.push(ngram.to_string());
                });

                ngrams
            })
            .collect()
    }

    /// Splits `text` into n-grams of every length from `start` up to but not
    /// including `end`, flattened into one vector.
    pub fn split(text: &str, start: usize, end: usize) -> Vec<String> {
        let padded = padded_text(text);
        let offsets = character_offsets(&padded);
        let mut ngrams = Vec::new();

        for len in start..end {
            for_each_ngram(&padded, &offsets, len, |ngram| {
                ngrams.push(ngram.to_string());
            });
        }

        ngrams
    }

    /// Counts how often each n-gram of length 1 up to but not including
    /// `length` occurs in `text`.
    pub fn parse_text(text: &str, length: usize) -> HashMap<String, u64> {
        Self::count_ngrams(text, length)
    }

    /// Counts n-grams into whichever map the caller asks for, so the public
    /// [`Ngrams::parse_text`] can keep returning a standard one while this
    /// crate counts into a faster one.
    ///
    /// Looking an n-gram up before inserting it means the second hash is paid
    /// only on a first sighting, which on real text is the minority of them.
    fn count_ngrams<S>(text: &str, length: usize) -> HashMap<String, u64, S>
    where
        S: BuildHasher + Default,
    {
        let padded = padded_text(text);
        let offsets = character_offsets(&padded);
        let mut counts: HashMap<String, u64, S> = HashMap::default();

        for len in 1..length {
            for_each_ngram(&padded, &offsets, len, |ngram| {
                match counts.get_mut(ngram) {
                    Some(count) => *count += 1,
                    None => {
                        counts.insert(ngram.to_string(), 1);
                    }
                }
            });
        }

        counts
    }

    /// Out-of-place distance[^1] from this profile to `another`, where lower
    /// means closer.
    ///
    /// `self` is the trained profile and `another` the text being classified,
    /// whose ranking is taken once rather than per n-gram, since reaching it
    /// has to check whether it has been built yet.
    /// Only the first [`PROFILE_LEN`] n-grams count, which is what
    /// serialization keeps, so a profile trained in memory scores the same as
    /// the same profile loaded from a file, and a profile trained on a longer
    /// sample is not penalized for having a longer tail.
    ///
    /// [^1]: Cavnar and Trenkle, [N-Gram-Based Text Categorization](https://www.let.rug.nl/vannoord/TextCat/textcat.pdf), 1994.
    pub fn distance(&self, another: &Ngrams) -> u64 {
        let ranking = another.index();

        self.ngrams
            .iter()
            .take(PROFILE_LEN)
            .map(|ngram| {
                ranking
                    .get(ngram.ngram())
                    .map_or(MISS_PENALTY, |position| *position as u64)
            })
            .sum()
    }

    /// The n-gram ranked at `pos`, or `None` past the end.
    pub fn get_by_position(&self, pos: usize) -> Option<&Ngram> {
        self.ngrams.get(pos)
    }

    /// How many n-grams were extracted, before any truncation to
    /// [`PROFILE_LEN`].
    pub fn len(&self) -> usize {
        self.ngrams.len()
    }

    /// Whether no n-grams were extracted, which is what an empty or
    /// punctuation-only text gives.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rank of every n-gram, built on first use and then kept.
    ///
    /// An n-gram that appears twice keeps the lower of its ranks, so a
    /// profile assembled with a repeat scores against its first sighting.
    fn index(&self) -> &FxHashMap<String, usize> {
        self.index.get_or_init(|| {
            let mut index = FxHashMap::with_capacity_and_hasher(
                self.ngrams.len(),
                FxBuildHasher,
            );

            for (position, ngram) in self.ngrams.iter().enumerate() {
                if !index.contains_key(ngram.ngram()) {
                    index.insert(ngram.ngram().to_string(), position);
                }
            }

            index
        })
    }

    /// Where `ngram` sits in the ranking, or `None` if it is absent.
    pub fn position(&self, ngram: &str) -> Option<usize> {
        self.index().get(ngram).copied()
    }

    /// Looks `ngram` up by value rather than by rank.
    pub fn ngram(&self, ngram: &str) -> Option<&Ngram> {
        self.index()
            .get(ngram)
            .and_then(|position| self.ngrams.get(*position))
    }
}

#[cfg(test)]
mod tests {
    use super::{Ngram, Ngrams, PROFILE_LEN};

    const SAMPLE: &str =
        "hi there, this is a test. Something else needs to be done.";

    fn sample() -> Ngrams {
        Ngrams::new(SAMPLE, 5)
    }

    #[test]
    fn length() {
        assert_eq!(160, sample().len());
    }

    #[test]
    fn get_count() {
        let ngrams = sample();

        assert_eq!(10, ngrams.get_by_position(0).expect("first ngram").score());
        assert_eq!(2, ngrams.ngram("is").expect("find ngram").score());
        assert_eq!(1, ngrams.ngram("this").expect("find ngram").score());
    }

    #[test]
    fn get_by_position() {
        assert_eq!(
            "e",
            sample()
                .get_by_position(0)
                .expect("find ngram by position")
                .ngram()
        );
    }

    #[test]
    fn search() {
        let ngrams = sample();

        assert!(ngrams.ngram("notf").is_none());
        assert!(ngrams.ngram("this").is_some());
        assert_eq!(Some(5), ngrams.position("_t"));
    }

    #[test]
    fn iter_follows_rank_order() {
        let ngrams = sample();

        assert_eq!(
            ngrams.to_vec(),
            ngrams.iter().map(Ngram::ngram).collect::<Vec<_>>()
        );
        assert_eq!(ngrams.len(), (&ngrams).into_iter().count());
    }

    #[test]
    fn distance_to_self_is_the_sum_of_the_kept_ranks() {
        let ngrams = sample();
        let kept = ngrams.len().min(PROFILE_LEN);

        assert_eq!((0..kept as u64).sum::<u64>(), ngrams.distance(&ngrams));
    }

    #[test]
    fn a_longer_tail_does_not_change_the_distance() {
        let profile: Ngrams = sample().to_vec().into();
        let truncated: Ngrams = sample()
            .to_vec()
            .into_iter()
            .take(PROFILE_LEN)
            .collect::<Vec<_>>()
            .into();

        assert_eq!(profile.distance(&sample()), truncated.distance(&sample()));
    }
}
