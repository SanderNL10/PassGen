use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::OnceLock;

pub const MIN_LENGTH: usize = 8;
pub const MAX_LENGTH: usize = 64;
pub const DEFAULT_LENGTH: usize = 16;

pub const MIN_WORDS: usize = 3;
pub const MAX_WORDS: usize = 8;
pub const DEFAULT_WORDS: usize = 5;

pub const MIN_PIN_LENGTH: usize = 4;
pub const MAX_PIN_LENGTH: usize = 12;
pub const DEFAULT_PIN_LENGTH: usize = 6;

const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*-_+=?";
const AMBIGUOUS: &[u8] = b"0O1lI";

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

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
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
    pub passphrase: PassphraseOptions,
    pub pin_length: usize,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            mode: GeneratorMode::Random,
            length: DEFAULT_LENGTH,
            lowercase: true,
            uppercase: false,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
            passphrase: PassphraseOptions::default(),
            pin_length: DEFAULT_PIN_LENGTH,
        }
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
    RngFailure,
}

impl fmt::Display for GeneratorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCharset => f.write_str("Enable at least one character set"),
            Self::RngFailure => f.write_str("OS random number generator failed"),
        }
    }
}

impl std::error::Error for GeneratorError {}

fn filter_ambiguous(set: &[u8], exclude: bool) -> Vec<u8> {
    if !exclude {
        return set.to_vec();
    }
    set.iter()
        .copied()
        .filter(|b| !AMBIGUOUS.contains(b))
        .collect()
}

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

/// Unbiased Fisher-Yates shuffle backed by OS CSPRNG.
fn shuffle(slice: &mut [u8]) -> Result<(), GeneratorError> {
    for i in (1..slice.len()).rev() {
        let j = random_index(i + 1)?;
        slice.swap(i, j);
    }
    Ok(())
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
/// Returns `EmptyCharset` if all character sets are disabled in Random mode, or `RngFailure` if the OS RNG fails.
pub fn generate(options: PasswordOptions) -> Result<GeneratedPassword, GeneratorError> {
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
    options: PasswordOptions,
    count: usize,
) -> Result<Vec<GeneratedPassword>, GeneratorError> {
    let n = count.clamp(1, 25);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(generate(options)?);
    }
    Ok(out)
}

fn generate_random(options: PasswordOptions) -> Result<GeneratedPassword, GeneratorError> {
    let length = options.length.clamp(MIN_LENGTH, MAX_LENGTH);
    let mut sets: Vec<Vec<u8>> = Vec::with_capacity(4);
    if options.lowercase {
        sets.push(filter_ambiguous(LOWERCASE, options.exclude_ambiguous));
    }
    if options.uppercase {
        sets.push(filter_ambiguous(UPPERCASE, options.exclude_ambiguous));
    }
    if options.digits {
        sets.push(filter_ambiguous(DIGITS, options.exclude_ambiguous));
    }
    if options.symbols {
        sets.push(filter_ambiguous(SYMBOLS, options.exclude_ambiguous));
    }
    sets.retain(|s| !s.is_empty());
    if sets.is_empty() {
        return Err(GeneratorError::EmptyCharset);
    }

    let pool: Vec<u8> = sets.iter().flat_map(|s| s.iter().copied()).collect();
    let pool_size = pool.len();
    let mut chars: Vec<u8> = Vec::with_capacity(length);
    for set in &sets {
        let idx = random_index(set.len())?;
        chars.push(set[idx]);
    }
    while chars.len() < length {
        let idx = random_index(pool_size)?;
        chars.push(pool[idx]);
    }
    shuffle(&mut chars)?;

    let value = String::from_utf8(chars).map_err(|_| GeneratorError::RngFailure)?;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let entropy_bits = ((length as f64) * (pool_size as f64).log2()).round() as u32;
    let strength = classify_strength(entropy_bits);
    Ok(GeneratedPassword {
        value,
        entropy_bits,
        strength,
        pool_size,
    })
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
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let word_bits = (word_count as f64) * (words.len() as f64).log2();
    #[allow(clippy::cast_precision_loss)]
    let num_bits = if opts.add_number {
        (10.0 * word_count as f64).log2()
    } else {
        0.0
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let entropy_bits = (word_bits + num_bits).round() as u32;
    let strength = classify_strength(entropy_bits);
    Ok(GeneratedPassword {
        value,
        entropy_bits,
        strength,
        pool_size: words.len(),
    })
}

fn generate_pin(pin_length: usize) -> Result<GeneratedPassword, GeneratorError> {
    let len = pin_length.clamp(MIN_PIN_LENGTH, MAX_PIN_LENGTH);
    let mut bytes = Vec::with_capacity(len);
    for _ in 0..len {
        let d = random_index(10)?;
        #[allow(clippy::cast_possible_truncation)]
        bytes.push(b'0' + d as u8);
    }
    let value = String::from_utf8(bytes).map_err(|_| GeneratorError::RngFailure)?;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let entropy_bits = ((len as f64) * 10.0_f64.log2()).round() as u32;
    let strength = classify_strength(entropy_bits);
    Ok(GeneratedPassword {
        value,
        entropy_bits,
        strength,
        pool_size: 10,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn default_generates_alphanumeric_lowercase_and_digits() {
        let pw = generate(PasswordOptions::default()).unwrap();
        assert_eq!(pw.value.len(), DEFAULT_LENGTH);
        assert!(
            pw.value
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        );
        assert_eq!(pw.pool_size, 36);
        assert_eq!(pw.entropy_bits, 83);
        assert_eq!(pw.strength, Strength::Strong);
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
        assert_eq!(generate(opts).unwrap_err(), GeneratorError::EmptyCharset);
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
            let pw = generate(opts).unwrap();
            assert!(pw.value.bytes().any(|b| LOWERCASE.contains(&b)));
            assert!(pw.value.bytes().any(|b| UPPERCASE.contains(&b)));
            assert!(pw.value.bytes().any(|b| DIGITS.contains(&b)));
            assert!(pw.value.bytes().any(|b| SYMBOLS.contains(&b)));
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
            let pw = generate(opts).unwrap();
            assert!(!pw.value.bytes().any(|b| AMBIGUOUS.contains(&b)));
        }
    }

    #[test]
    fn length_clamped_to_bounds() {
        let low = PasswordOptions {
            length: 1,
            ..PasswordOptions::default()
        };
        assert_eq!(generate(low).unwrap().value.len(), MIN_LENGTH);
        let high = PasswordOptions {
            length: 999,
            ..PasswordOptions::default()
        };
        assert_eq!(generate(high).unwrap().value.len(), MAX_LENGTH);
    }

    #[test]
    fn outputs_are_unique() {
        let a = generate(PasswordOptions::default()).unwrap().value;
        let b = generate(PasswordOptions::default()).unwrap().value;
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
        let pw = generate(opts).unwrap();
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
        let batch = generate_batch(opts, 10).unwrap();
        assert_eq!(batch.len(), 10);
        for item in batch {
            assert_eq!(item.value.len(), 6);
            assert!(item.value.chars().all(|c| c.is_ascii_digit()));
            assert_eq!(item.entropy_bits, 20);
        }
    }
}
