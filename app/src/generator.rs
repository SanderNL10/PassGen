use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::OnceLock;

pub const MIN_LENGTH: usize = 8;
pub const MAX_LENGTH: usize = 128;
pub const DEFAULT_LENGTH: usize = 20;
pub const MAX_MINIMUM: usize = 9;

pub const MIN_WORDS: usize = 3;
pub const MAX_WORDS: usize = 8;
pub const DEFAULT_WORDS: usize = 6;

pub const MIN_PIN_LENGTH: usize = 4;
pub const MAX_PIN_LENGTH: usize = 12;
pub const DEFAULT_PIN_LENGTH: usize = 6;

const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
pub const DEFAULT_SYMBOLS: &str = "!@#$%^&*-_+=?";
const AMBIGUOUS: &[u8] = b"0O1lI|";

static WORDLIST_RAW: &str = include_str!("wordlist.txt");
static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();

#[must_use]
pub fn wordlist() -> &'static [&'static str] {
    WORDS.get_or_init(|| WORDLIST_RAW.lines().filter(|w| !w.is_empty()).collect())
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GeneratorMode {
    #[default]
    Random,
    Passphrase,
    Pin,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Separator {
    #[default]
    Hyphen,
    Underscore,
    Space,
    Dot,
}

impl Separator {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hyphen => "-",
            Self::Underscore => "_",
            Self::Space => " ",
            Self::Dot => ".",
        }
    }

    #[must_use]
    pub const fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Underscore,
            2 => Self::Space,
            3 => Self::Dot,
            _ => Self::Hyphen,
        }
    }

    #[must_use]
    pub const fn to_index(self) -> i32 {
        match self {
            Self::Hyphen => 0,
            Self::Underscore => 1,
            Self::Space => 2,
            Self::Dot => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct PassphraseOptions {
    pub word_count: usize,
    pub separator: Separator,
    pub capitalize: bool,
    pub add_number: bool,
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        Self {
            word_count: DEFAULT_WORDS,
            separator: Separator::Hyphen,
            capitalize: true,
            add_number: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct PasswordOptions {
    pub mode: GeneratorMode,
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
    pub symbol_set: String,
    pub never_use: String,
    pub min_digits: usize,
    pub min_symbols: usize,
    pub start_with_letter: bool,
    pub passphrase: PassphraseOptions,
    pub pin_length: usize,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            mode: GeneratorMode::Random,
            length: DEFAULT_LENGTH,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
            symbol_set: DEFAULT_SYMBOLS.to_owned(),
            never_use: String::new(),
            min_digits: 1,
            min_symbols: 1,
            start_with_letter: false,
            passphrase: PassphraseOptions::default(),
            pin_length: DEFAULT_PIN_LENGTH,
        }
    }
}

/// Keeps the first copy of each printable ASCII character that `keep` accepts.
fn unique_ascii(text: &str, keep: impl Fn(char) -> bool) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_graphic() && keep(c) && !out.contains(c) {
            out.push(c);
        }
    }
    out
}

#[must_use]
pub fn clean_symbols(text: &str) -> String {
    unique_ascii(text, |c| c.is_ascii_punctuation())
}

#[must_use]
pub fn clean_never_use(text: &str) -> String {
    unique_ascii(text, |_| true)
}

impl PasswordOptions {
    /// Pulls hand-edited or damaged settings back into the supported ranges.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.length = self.length.clamp(MIN_LENGTH, MAX_LENGTH);
        self.passphrase.word_count = self.passphrase.word_count.clamp(MIN_WORDS, MAX_WORDS);
        self.pin_length = self.pin_length.clamp(MIN_PIN_LENGTH, MAX_PIN_LENGTH);
        self.min_digits = self.min_digits.min(MAX_MINIMUM);
        self.min_symbols = self.min_symbols.min(MAX_MINIMUM);
        self.symbol_set = clean_symbols(&self.symbol_set);
        self.never_use = clean_never_use(&self.never_use);
        self
    }

    /// Replaces the Random settings with a starting point; Passphrase and PIN settings stay.
    pub fn apply_preset(&mut self, preset: i32) {
        let base = Self {
            mode: self.mode,
            passphrase: self.passphrase,
            pin_length: self.pin_length,
            ..Self::default()
        };
        *self = match preset {
            1 => Self {
                symbols: false,
                ..base
            },
            2 => Self {
                symbols: false,
                exclude_ambiguous: true,
                ..base
            },
            3 => Self {
                length: 16,
                symbol_set: "!@#$".to_owned(),
                start_with_letter: true,
                ..base
            },
            _ => base,
        };
    }

    /// The preset these settings match exactly, or -1 for custom settings.
    #[must_use]
    pub fn matching_preset(&self) -> i32 {
        (0..4)
            .find(|&i| {
                let mut other = self.clone();
                other.apply_preset(i);
                other == *self
            })
            .unwrap_or(-1)
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Strength {
    Weak,
    Fair,
    Strong,
    Maximum,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedPassword {
    pub value: String,
    pub entropy_bits: u32,
    pub strength: Strength,
    pub pool_size: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    EmptyCharset,
    /// Every character of an enabled set was excluded.
    EmptySet(&'static str),
    NoLetters,
    TooShort,
    RngFailure,
}

impl fmt::Display for GeneratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCharset => f.write_str("Enable at least one character set"),
            Self::EmptySet(name) => {
                write!(
                    f,
                    "No {name} left to use. Change the rules or turn {name} off"
                )
            }
            Self::NoLetters => f.write_str("Turn on lowercase or uppercase to start with a letter"),
            Self::TooShort => f.write_str("Too short for these rules. Raise the length"),
            Self::RngFailure => f.write_str("OS random number generator failed"),
        }
    }
}

impl std::error::Error for GeneratorError {}

/// Unbiased uniform random index in `0..bound` using the OS CSPRNG.
fn random_index(bound: usize) -> Result<usize, GeneratorError> {
    debug_assert!(bound > 0);
    if bound <= 1 {
        return Ok(0);
    }
    let bound_u64 = bound as u64;
    let limit = u64::MAX - (u64::MAX % bound_u64);
    let mut bytes = [0_u8; 8];
    loop {
        getrandom::fill(&mut bytes).map_err(|_| GeneratorError::RngFailure)?;
        let value = u64::from_le_bytes(bytes);
        if value < limit {
            #[allow(clippy::cast_possible_truncation)]
            return Ok((value % bound_u64) as usize);
        }
    }
}

#[must_use]
pub const fn classify_strength(entropy_bits: u32) -> Strength {
    match entropy_bits {
        0..=49 => Strength::Weak,
        50..=71 => Strength::Fair,
        72..=99 => Strength::Strong,
        _ => Strength::Maximum,
    }
}

/// Generates a password, passphrase, or PIN using the OS CSPRNG.
///
/// # Errors
/// Returns a rule error if no password can satisfy the Random settings, or `RngFailure` if the OS RNG fails.
pub fn generate(options: &PasswordOptions) -> Result<GeneratedPassword, GeneratorError> {
    match options.mode {
        GeneratorMode::Random => generate_random(options),
        GeneratorMode::Passphrase => generate_passphrase(options.passphrase),
        GeneratorMode::Pin => generate_pin(options.pin_length),
    }
}

/// Generates a batch of `1..=25` passwords/passphrases/PINs.
///
/// # Errors
/// Propagates any error from [`generate`].
pub fn generate_batch(
    options: &PasswordOptions,
    count: usize,
) -> Result<Vec<GeneratedPassword>, GeneratorError> {
    let n = count.clamp(1, 25);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(generate(options)?);
    }
    Ok(out)
}

/// One enabled character set and how many of its characters the password must contain.
struct CharClass {
    chars: Vec<u8>,
    min: usize,
    letter: bool,
}

fn char_classes(options: &PasswordOptions) -> Result<Vec<CharClass>, GeneratorError> {
    let symbols = clean_symbols(&options.symbol_set);
    let min_digits = options.min_digits.min(MAX_MINIMUM);
    let min_symbols = options.min_symbols.min(MAX_MINIMUM);
    let sets = [
        (options.lowercase, LOWERCASE, 1, "lowercase"),
        (options.uppercase, UPPERCASE, 1, "uppercase"),
        (options.digits, DIGITS, min_digits, "numbers"),
        (options.symbols, symbols.as_bytes(), min_symbols, "symbols"),
    ];
    let mut out = Vec::with_capacity(sets.len());
    for (_, set, min, name) in sets.into_iter().filter(|s| s.0) {
        let chars: Vec<u8> = set
            .iter()
            .copied()
            .filter(|b| !(options.exclude_ambiguous && AMBIGUOUS.contains(b)))
            .filter(|b| !options.never_use.as_bytes().contains(b))
            .collect();
        if chars.is_empty() {
            return Err(GeneratorError::EmptySet(name));
        }
        out.push(CharClass {
            chars,
            min,
            letter: matches!(name, "lowercase" | "uppercase"),
        });
    }
    if out.is_empty() {
        return Err(GeneratorError::EmptyCharset);
    }
    Ok(out)
}

/// How many strings of each length satisfy the minimums still owed.
///
/// `rows[n][state]` counts strings of length `n`; `state` packs the owed characters per class
/// in mixed radix. The largest value, 95^128, fits an `f64`.
struct ValidCounts {
    rows: Vec<Vec<f64>>,
    strides: Vec<usize>,
}

impl ValidCounts {
    fn new(classes: &[CharClass], length: usize) -> Self {
        let mut strides = Vec::with_capacity(classes.len());
        let mut states = 1;
        for class in classes {
            strides.push(states);
            states *= class.min + 1;
        }
        let mut counts = Self {
            rows: Vec::with_capacity(length + 1),
            strides,
        };
        let mut empty = vec![0.0; states];
        empty[0] = 1.0;
        counts.rows.push(empty);
        for n in 1..=length {
            let row = (0..states)
                .map(|state| {
                    (0..classes.len())
                        .map(|c| counts.weight(classes, n, state, c))
                        .sum()
                })
                .collect();
            counts.rows.push(row);
        }
        counts
    }

    fn after(&self, classes: &[CharClass], state: usize, class: usize) -> usize {
        let stride = self.strides[class];
        if (state / stride).is_multiple_of(classes[class].min + 1) {
            state
        } else {
            state - stride
        }
    }

    /// Valid strings of length `n` whose first character comes from `class`.
    fn weight(&self, classes: &[CharClass], n: usize, state: usize, class: usize) -> f64 {
        classes[class].chars.len() as f64 * self.rows[n - 1][self.after(classes, state, class)]
    }
}

/// Uniform `f64` in `0..1` with 53 random bits.
fn random_unit() -> Result<f64, GeneratorError> {
    const STEPS: usize = 1 << 53;
    Ok(random_index(STEPS)? as f64 / STEPS as f64)
}

/// Every password that satisfies the rules is equally likely, so the entropy is `log2` of their count.
fn generate_random(options: &PasswordOptions) -> Result<GeneratedPassword, GeneratorError> {
    let length = options.length.clamp(MIN_LENGTH, MAX_LENGTH);
    let classes = char_classes(options)?;
    if options.start_with_letter && !classes.iter().any(|c| c.letter) {
        return Err(GeneratorError::NoLetters);
    }
    let counts = ValidCounts::new(&classes, length);
    let mut state: usize = classes
        .iter()
        .zip(&counts.strides)
        .map(|(c, stride)| c.min * stride)
        .sum();
    let mut value = String::with_capacity(length);
    let mut valid_total = 0.0;
    for position in 0..length {
        let weights: Vec<f64> = (0..classes.len())
            .map(|c| {
                if position == 0 && options.start_with_letter && !classes[c].letter {
                    0.0
                } else {
                    counts.weight(&classes, length - position, state, c)
                }
            })
            .collect();
        let total: f64 = weights.iter().sum();
        if position == 0 {
            valid_total = total;
        }
        let mut target = random_unit()? * total;
        // Rounding can push `target` past the end, so the last usable class is the fallback.
        let mut chosen = weights
            .iter()
            .rposition(|&w| w > 0.0)
            .ok_or(GeneratorError::TooShort)?;
        for (c, &w) in weights.iter().enumerate() {
            if target < w {
                chosen = c;
                break;
            }
            target -= w;
        }
        let set = &classes[chosen].chars;
        value.push(char::from(set[random_index(set.len())?]));
        state = counts.after(&classes, state, chosen);
    }
    Ok(finish(
        value,
        valid_total.log2(),
        classes.iter().map(|c| c.chars.len()).sum(),
    ))
}

/// Rounds entropy down so the app never claims more than it generated.
const fn finish(value: String, bits: f64, pool_size: usize) -> GeneratedPassword {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let entropy_bits = bits.floor() as u32;
    GeneratedPassword {
        value,
        entropy_bits,
        strength: classify_strength(entropy_bits),
        pool_size,
    }
}

fn generate_passphrase(opts: PassphraseOptions) -> Result<GeneratedPassword, GeneratorError> {
    let words = wordlist();
    if words.is_empty() {
        return Err(GeneratorError::EmptyCharset);
    }
    let word_count = opts.word_count.clamp(MIN_WORDS, MAX_WORDS);
    let mut picked: Vec<String> = Vec::with_capacity(word_count);
    for _ in 0..word_count {
        let idx = random_index(words.len())?;
        let w = words[idx];
        if opts.capitalize {
            let mut s = String::with_capacity(w.len() + 1);
            let mut chars = w.chars();
            if let Some(first) = chars.next() {
                s.push(first.to_ascii_uppercase());
                s.push_str(chars.as_str());
            }
            picked.push(s);
        } else {
            picked.push(w.to_string());
        }
    }
    if opts.add_number {
        let digit = random_index(10)?;
        let slot = random_index(word_count)?;
        #[allow(clippy::cast_possible_truncation)]
        picked[slot].push(char::from(b'0' + digit as u8));
    }

    let value = picked.join(opts.separator.as_str());
    let word_bits = (word_count as f64) * (words.len() as f64).log2();
    let num_bits = if opts.add_number {
        (10.0 * word_count as f64).log2()
    } else {
        0.0
    };
    Ok(finish(value, word_bits + num_bits, words.len()))
}

/// PINs people try first: one repeated digit, a repeated pair, a straight run, or a birth year.
fn is_obvious_pin(pin: &[u8]) -> bool {
    let steps_by = |d: i16| {
        pin.windows(2)
            .all(|w| i16::from(w[1]) - i16::from(w[0]) == d)
    };
    let repeated_pair = pin.len() >= 4 && pin.iter().skip(2).zip(pin).all(|(a, b)| a == b);
    let year = pin.len() == 4 && (pin.starts_with(b"19") || pin.starts_with(b"20"));
    steps_by(0) || steps_by(1) || steps_by(-1) || repeated_pair || year
}

fn generate_pin(pin_length: usize) -> Result<GeneratedPassword, GeneratorError> {
    let len = pin_length.clamp(MIN_PIN_LENGTH, MAX_PIN_LENGTH);
    let pin = loop {
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(DIGITS[random_index(10)?]);
        }
        if !is_obvious_pin(&bytes) {
            break bytes;
        }
    };
    // At most 100 repeated pairs, 14 runs and 200 years are skipped.
    let bits = (len as f64).mul_add(10.0_f64.log2(), (1.0 - 314.0 / 10_000.0_f64).log2());
    let value = String::from_utf8(pin).map_err(|_| GeneratorError::RngFailure)?;
    Ok(finish(value, bits, 10))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn default_uses_every_set() {
        let pw = generate(&PasswordOptions::default()).unwrap();
        assert_eq!(pw.value.len(), DEFAULT_LENGTH);
        assert_eq!(pw.pool_size, 75);
        assert_eq!(pw.entropy_bits, 124);
        assert_eq!(pw.strength, Strength::Maximum);
    }

    fn class(chars: &str, min: usize) -> CharClass {
        CharClass {
            chars: chars.as_bytes().to_vec(),
            min,
            letter: false,
        }
    }

    #[test]
    fn valid_counts_match_brute_force() {
        let classes = [class("ab", 1), class("XYZ", 0), class("12", 2)];
        let all: Vec<(usize, u8)> = classes
            .iter()
            .enumerate()
            .flat_map(|(i, c)| c.chars.iter().map(move |&b| (i, b)))
            .collect();
        let mut expected = 0_u32;
        for n in 0..all.len().pow(5) {
            let mut rest = n;
            let mut seen = [0; 3];
            for _ in 0..5 {
                seen[all[rest % all.len()].0] += 1;
                rest /= all.len();
            }
            expected += u32::from(classes.iter().zip(seen).all(|(c, s)| s >= c.min));
        }
        let counts = ValidCounts::new(&classes, 5);
        let start: usize = classes
            .iter()
            .zip(&counts.strides)
            .map(|(c, s)| c.min * s)
            .sum();
        assert!((counts.rows[5][start] - f64::from(expected)).abs() < 1e-6);
    }

    #[test]
    fn strict_rules_are_always_met() {
        let opts = PasswordOptions {
            length: 20,
            min_digits: 9,
            min_symbols: 8,
            symbol_set: "#!".to_owned(),
            never_use: "aZ019!".to_owned(),
            start_with_letter: true,
            ..PasswordOptions::default()
        };
        for _ in 0..200 {
            let v = generate(&opts).unwrap().value;
            assert_eq!(v.len(), 20);
            assert!(v.starts_with(|c: char| c.is_ascii_alphabetic()), "{v}");
            assert!(v.bytes().filter(u8::is_ascii_digit).count() >= 9);
            assert!(v.bytes().filter(|&b| b == b'#').count() >= 8);
            assert!(!v.contains(['a', 'Z', '0', '1', '9', '!']));
        }
    }

    #[test]
    fn output_is_uniform_over_valid_passwords() {
        // Eight characters, at least one `2` and one `!`, from a pool of two: 254 valid strings.
        let opts = PasswordOptions {
            length: 8,
            lowercase: false,
            uppercase: false,
            symbol_set: "!".to_owned(),
            never_use: "013456789".to_owned(),
            ..PasswordOptions::default()
        };
        assert_eq!(generate(&opts).unwrap().entropy_bits, 7);
        let mut seen = std::collections::HashMap::<String, u32>::new();
        for _ in 0..25_400 {
            *seen.entry(generate(&opts).unwrap().value).or_default() += 1;
        }
        assert_eq!(seen.len(), 254);
        // Expected 100 each; 50..=150 is five standard deviations.
        assert!(seen.values().all(|n| (45..=160).contains(n)), "{seen:?}");
    }

    #[test]
    fn impossible_rules_explain_themselves() {
        let base = PasswordOptions::default();
        let short = PasswordOptions {
            length: 8,
            min_digits: 9,
            ..base.clone()
        };
        assert_eq!(generate(&short).unwrap_err(), GeneratorError::TooShort);
        let no_symbols = PasswordOptions {
            symbol_set: String::new(),
            ..base.clone()
        };
        assert_eq!(
            generate(&no_symbols).unwrap_err(),
            GeneratorError::EmptySet("symbols")
        );
        let no_letters = PasswordOptions {
            lowercase: false,
            uppercase: false,
            start_with_letter: true,
            ..base
        };
        assert_eq!(
            generate(&no_letters).unwrap_err(),
            GeneratorError::NoLetters
        );
    }

    #[test]
    fn presets_round_trip_and_settings_are_cleaned() {
        let mut opts = PasswordOptions::default();
        for i in 0..4 {
            opts.apply_preset(i);
            assert_eq!(opts.matching_preset(), i);
            assert!(generate(&opts).is_ok());
        }
        opts.length = 999;
        opts.passphrase.word_count = 99;
        opts.symbol_set = "!!a #é".to_owned();
        let clean = opts.sanitized();
        assert_eq!(clean.length, MAX_LENGTH);
        assert_eq!(clean.passphrase.word_count, MAX_WORDS);
        assert_eq!(clean.symbol_set, "!#");
        assert_eq!(clean.matching_preset(), -1);
    }

    #[test]
    fn obvious_pins_are_rejected() {
        for pin in ["0000", "1234", "9876", "1212", "1987", "2024", "123456"] {
            assert!(is_obvious_pin(pin.as_bytes()), "{pin}");
        }
        for pin in ["4071", "830264", "198734"] {
            assert!(!is_obvious_pin(pin.as_bytes()), "{pin}");
        }
    }

    #[test]
    fn empty_charset_returns_error() {
        let opts = PasswordOptions {
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
            ..PasswordOptions::default()
        };
        assert_eq!(generate(&opts).unwrap_err(), GeneratorError::EmptyCharset);
    }

    #[test]
    fn all_classes_guaranteed_present() {
        let opts = PasswordOptions {
            length: 12,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            ..PasswordOptions::default()
        };
        for _ in 0..32 {
            let pw = generate(&opts).unwrap();
            assert!(pw.value.bytes().any(|b| LOWERCASE.contains(&b)));
            assert!(pw.value.bytes().any(|b| UPPERCASE.contains(&b)));
            assert!(pw.value.bytes().any(|b| DIGITS.contains(&b)));
            assert!(
                pw.value
                    .bytes()
                    .any(|b| DEFAULT_SYMBOLS.as_bytes().contains(&b))
            );
        }
    }

    #[test]
    fn exclude_ambiguous_removes_confusable_chars() {
        let opts = PasswordOptions {
            length: 64,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: true,
            ..PasswordOptions::default()
        };
        for _ in 0..16 {
            let pw = generate(&opts).unwrap();
            assert!(!pw.value.bytes().any(|b| AMBIGUOUS.contains(&b)));
        }
    }

    #[test]
    fn length_clamped_to_bounds() {
        let low = PasswordOptions {
            length: 1,
            ..PasswordOptions::default()
        };
        assert_eq!(generate(&low).unwrap().value.len(), MIN_LENGTH);
        let high = PasswordOptions {
            length: 999,
            ..PasswordOptions::default()
        };
        assert_eq!(generate(&high).unwrap().value.len(), MAX_LENGTH);
    }

    #[test]
    fn outputs_are_unique() {
        let a = generate(&PasswordOptions::default()).unwrap().value;
        let b = generate(&PasswordOptions::default()).unwrap().value;
        assert_ne!(a, b);
    }

    #[test]
    fn wordlist_invariants_hold() {
        let words = wordlist();
        assert_eq!(words.len(), 1296);
        assert!(words.windows(2).all(|w| w[0] < w[1]));
        assert!(
            words
                .iter()
                .all(|w| (3..=8).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase()))
        );
        for w in words {
            assert!(
                !crate::checker::is_weak_root(w),
                "wordlist overlaps weak root: {w}"
            );
        }
    }

    #[test]
    fn passphrase_respects_options_and_entropy() {
        let opts = PasswordOptions {
            mode: GeneratorMode::Passphrase,
            passphrase: PassphraseOptions {
                word_count: 5,
                separator: Separator::Hyphen,
                capitalize: true,
                add_number: true,
            },
            ..PasswordOptions::default()
        };
        let pw = generate(&opts).unwrap();
        let parts: Vec<&str> = pw.value.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert!(
            parts
                .iter()
                .all(|p| p.chars().next().unwrap().is_ascii_uppercase())
        );
        assert_eq!(pw.value.chars().filter(char::is_ascii_digit).count(), 1);
        assert_eq!(pw.entropy_bits, 57);
    }

    #[test]
    fn pin_and_batch_generation_work() {
        let opts = PasswordOptions {
            mode: GeneratorMode::Pin,
            pin_length: 6,
            ..PasswordOptions::default()
        };
        let batch = generate_batch(&opts, 10).unwrap();
        assert_eq!(batch.len(), 10);
        for item in batch {
            assert_eq!(item.value.len(), 6);
            assert!(item.value.chars().all(|c| c.is_ascii_digit()));
            assert_eq!(item.entropy_bits, 19);
        }
    }
}
