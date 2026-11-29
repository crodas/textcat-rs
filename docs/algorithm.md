# How textcat classifies text

textcat implements the out-of-place n-gram method of Cavnar and Trenkle, [N-Gram-Based Text Categorization](https://www.let.rug.nl/vannoord/TextCat/textcat.pdf) (1994), a copy of which is kept beside this file as [cavnar-trenkle-1994.pdf](cavnar-trenkle-1994.pdf) so the reasons below can be checked against it. A category is nothing but a list of n-grams in frequency order, and classifying is nothing but asking which of those lists the unknown text reorders least.

```mermaid
flowchart LR
    T[sample text] --> P[lowercase, _word_word]
    P --> C[cut n-grams of length 1 to 4]
    C --> R[count, sort by count]
    R --> F[profile: ranked n-grams]
    U[unknown text] --> P2[same extraction] --> R2[ranking: n-gram to rank]
    F --> D[out-of-place distance]
    R2 --> D
    D --> W[keep candidates inside the tie window]
    W --> A[one survivor, or no answer]
```

## Building a profile

`padded_text` lowercases the text and rebuilds it as `_word_word_word` from `unicode_words`, so an n-gram spanning a word boundary is distinguishable from the same letters inside a word, and so punctuation never ends up in one. Character positions are not byte positions outside ASCII, so `character_offsets` records the byte offset of every character and a window of characters becomes a byte range through that table.

`Ngrams::new(text, length)` counts every n-gram of length 1 up to but not including `length`. `Categories` passes `NGRAM_LENGTHS`, which is 5, so a category profile is built from 1-grams through 4-grams mixed into one ranking. Profiles are only comparable when they were trained with the same value.

Counts are then sorted descending, with the n-gram itself breaking a tie, so the same text always yields the same ranking and a model is reproducible.

## Out-of-place distance

`Ngrams::distance` walks the trained profile's first `PROFILE_LEN` n-grams and, for each, adds where that n-gram sits in the unknown text's ranking, or `MISS_PENALTY` when the text does not contain it at all. Lower is closer. An n-gram both sides rank first costs nothing; one the text ranks late costs what it costs to move it.

The direction matters for cost: the sum is over the trained profile, and the unknown text is only ever looked up, so its ranking is built once per classification and reused for every category, while each category costs `PROFILE_LEN` hash lookups.

Two constants decide everything else.

`PROFILE_LEN` caps how much of a profile counts. Without the cap, a category trained on a longer sample carried a longer tail of penalties and lost to one trained on a shorter sample, which is the bug 0.4.0 fixed. The cap is also what serialization keeps, so a profile scores the same in memory as it does after a round trip through a file.

`MISS_PENALTY` is 5000, the cost of an n-gram the text does not have. A text with more than 5000 distinct n-grams can rank one past that, which makes a distant match cost more than an absent one. Capping the rank there was measured to move a distance by 0.3% without reordering any candidate, so the inversion is left alone rather than invalidating every stored model.

## Answering, or not

`get_categories` sorts the candidates and keeps every one inside `(1 + threshold) * best`, the closest always surviving. `get_category` returns a name only when exactly one candidate survives.

So the threshold is the whole knob. Widen it and more candidates tie, which means fewer single answers. Narrow it and more texts get an answer, with more of them wrong. At 0 only exact ties survive together. The default is `DEFAULT_THRESHOLD`, three percent.

This is where a `None` comes from: a text too short to rank anything distinctive, or two categories that explain it equally well, leaves more than one survivor. There is no notion of a hard match or a hard miss anywhere in the method, only closer and further, which is why a cutoff has to exist.

## Storage

`persist` writes each profile truncated to `PROFILE_LEN` as a list of n-grams in rank order, dropping the counts, since only rank order affects a distance. `Ngram::score` is therefore 0 on everything read back by `load`, and a model scores identically before and after.

## Where this departs from the paper

| | Paper (section 3.1 and 3.2) | Here |
|---|---|---|
| Tokens | letters and apostrophes; digits and punctuation discarded outright | Unicode words, lowercased, so a number is a token and only a single-character n-gram that is a digit or ASCII punctuation is dropped |
| Padding | blanks before and after each token, with n-grams spanning them, so a `k`-character token yields `k + 1` n-grams of each length | one `_` before each word and none after, so the next word's separator closes the previous one and the last word has no trailing boundary |
| N-gram lengths | 1 to 5 | 1 to 4 |
| Cost of a missing n-gram | "some maximum out-of-place value", left unspecified | `MISS_PENALTY`, 5000, which a rank can exceed |
| Answering | the minimum distance wins, always | a tie window, which can leave no single answer |

`PROFILE_LEN` is not a departure. The paper measures profile lengths of 100, 200, 300 and 400, observes that the first 300 or so n-grams are the ones correlated with language rather than with subject, and reports language classification as almost perfect at 400, which is the length used here.
