use serde::{Deserialize, Serialize};
use std::fmt;

pub const MIN_LENGTH: usize = 8;
pub const MAX_LENGTH: usize = 64;
pub const DEFAULT_LENGTH: usize = 16;

const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*-_+=?";
const AMBIGUOUS: &[u8] = b"0O1lI";

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct PasswordOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: DEFAULT_LENGTH,
            lowercase: true,
            uppercase: false,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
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

/// Generate a cryptographically secure password matching `options`.
///
/// # Errors
/// Returns `GeneratorError::EmptyCharset` if all character sets are disabled,
/// or `GeneratorError::RngFailure` if the OS CSPRNG returns an error.
pub fn generate(options: PasswordOptions) -> Result<GeneratedPassword, GeneratorError> {
    let length = options.length.clamp(MIN_LENGTH, MAX_LENGTH);
    let mut classes: Vec<Vec<u8>> = Vec::with_capacity(4);

    if options.lowercase {
        classes.push(filter_ambiguous(LOWERCASE, options.exclude_ambiguous));
    }
    if options.uppercase {
        classes.push(filter_ambiguous(UPPERCASE, options.exclude_ambiguous));
    }
    if options.digits {
        classes.push(filter_ambiguous(DIGITS, options.exclude_ambiguous));
    }
    if options.symbols {
        classes.push(filter_ambiguous(SYMBOLS, options.exclude_ambiguous));
    }

    classes.retain(|c| !c.is_empty());
    if classes.is_empty() {
        return Err(GeneratorError::EmptyCharset);
    }

    let pool: Vec<u8> = classes.iter().flat_map(|c| c.iter().copied()).collect();
    let pool_size = pool.len();

    let mut out = Vec::with_capacity(length);
    // Guarantee at least one character from each enabled class.
    for class in &classes {
        if out.len() < length {
            let idx = random_index(class.len())?;
            out.push(class[idx]);
        }
    }

    while out.len() < length {
        let idx = random_index(pool_size)?;
        out.push(pool[idx]);
    }

    shuffle(&mut out)?;

    let value = String::from_utf8(out).map_err(|_| GeneratorError::RngFailure)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let entropy_bits = ((length as f64) * (pool_size as f64).log2()).round() as u32;
    let strength = classify_strength(entropy_bits);

    Ok(GeneratedPassword {
        value,
        entropy_bits,
        strength,
        pool_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_generates_alphanumeric_lowercase_and_digits() {
        let opts = PasswordOptions::default();
        let res = generate(opts);
        assert!(res.is_ok());
        if let Ok(pw) = res {
            assert_eq!(pw.value.len(), DEFAULT_LENGTH);
            assert!(
                pw.value
                    .bytes()
                    .all(|b| LOWERCASE.contains(&b) || DIGITS.contains(&b))
            );
            assert!(pw.value.bytes().any(|b| LOWERCASE.contains(&b)));
            assert!(pw.value.bytes().any(|b| DIGITS.contains(&b)));
            assert_eq!(pw.pool_size, 36);
            assert_eq!(pw.entropy_bits, 83);
            assert_eq!(pw.strength, Strength::Strong);
        }
    }

    #[test]
    fn all_classes_guaranteed_present() {
        let opts = PasswordOptions {
            length: 12,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
        };
        for _ in 0..50 {
            let res = generate(opts);
            assert!(res.is_ok());
            if let Ok(pw) = res {
                assert_eq!(pw.value.len(), 12);
                assert!(pw.value.bytes().any(|b| LOWERCASE.contains(&b)));
                assert!(pw.value.bytes().any(|b| UPPERCASE.contains(&b)));
                assert!(pw.value.bytes().any(|b| DIGITS.contains(&b)));
                assert!(pw.value.bytes().any(|b| SYMBOLS.contains(&b)));
            }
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
        };
        for _ in 0..25 {
            let res = generate(opts);
            assert!(res.is_ok());
            if let Ok(pw) = res {
                assert!(!pw.value.bytes().any(|b| AMBIGUOUS.contains(&b)));
            }
        }
    }

    #[test]
    fn empty_charset_returns_error() {
        let opts = PasswordOptions {
            length: 16,
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
            exclude_ambiguous: false,
        };
        assert_eq!(generate(opts).err(), Some(GeneratorError::EmptyCharset));
    }

    #[test]
    fn length_clamped_to_bounds() {
        let short = PasswordOptions {
            length: 2,
            ..PasswordOptions::default()
        };
        let long = PasswordOptions {
            length: 999,
            ..PasswordOptions::default()
        };
        assert_eq!(generate(short).map(|p| p.value.len()), Ok(MIN_LENGTH));
        assert_eq!(generate(long).map(|p| p.value.len()), Ok(MAX_LENGTH));
    }

    #[test]
    fn outputs_are_unique() {
        let opts = PasswordOptions::default();
        let a = generate(opts).map(|p| p.value);
        let b = generate(opts).map(|p| p.value);
        assert_ne!(a, b);
    }
}
