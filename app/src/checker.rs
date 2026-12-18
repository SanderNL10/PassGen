//! Offline password strength check: estimated brute-force crack time and a safety tier.
//! Nothing typed here is stored or sent anywhere.

/// Guesses per second for an offline attack on a fast hash with a multi-GPU rig.
const GUESSES_PER_SEC: f64 = 1e10;
const SECS_PER_YEAR: f64 = 31_557_600.0;

/// Most-used passwords and patterns: a match means "cracked instantly".
const COMMON: &[&str] = &[
    "123456",
    "password",
    "12345678",
    "qwerty",
    "123456789",
    "12345",
    "1234",
    "111111",
    "1234567",
    "dragon",
    "123123",
    "baseball",
    "abc123",
    "football",
    "monkey",
    "letmein",
    "696969",
    "shadow",
    "master",
    "666666",
    "qwertyuiop",
    "123321",
    "mustang",
    "1234567890",
    "michael",
    "654321",
    "superman",
    "1qaz2wsx",
    "7777777",
    "121212",
    "000000",
    "qazwsx",
    "123qwe",
    "killer",
    "trustno1",
    "jordan",
    "jennifer",
    "zxcvbnm",
    "asdfgh",
    "hunter",
    "buster",
    "soccer",
    "harley",
    "batman",
    "andrew",
    "tigger",
    "sunshine",
    "iloveyou",
    "welcome",
    "admin",
    "login",
    "passw0rd",
    "princess",
    "starwars",
    "whatever",
    "freedom",
];

/// Words attackers try first; each one found counts as roughly one character.
const WORDS: &[&str] = &[
    "password", "summer", "winter", "spring", "autumn", "love", "dragon", "monkey", "football",
    "admin", "welcome", "qwerty", "letmein", "hello", "sunshine", "princess", "master", "shadow",
    "baseball", "soccer", "secret", "computer", "michael", "jordan", "pass", "login", "user",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    ExtremelyUnsafe,
    VeryUnsafe,
    Unsafe,
    Moderate,
    Safe,
    VerySafe,
}

impl Tier {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ExtremelyUnsafe => "Extremely Unsafe",
            Self::VeryUnsafe => "Very Unsafe",
            Self::Unsafe => "Unsafe",
            Self::Moderate => "Moderate",
            Self::Safe => "Safe",
            Self::VerySafe => "Very Safe",
        }
    }

    /// 0 (worst) to 5 (best), for the UI meter.
    pub const fn level(self) -> i32 {
        match self {
            Self::ExtremelyUnsafe => 0,
            Self::VeryUnsafe => 1,
            Self::Unsafe => 2,
            Self::Moderate => 3,
            Self::Safe => 4,
            Self::VerySafe => 5,
        }
    }

    fn from_seconds(secs: f64) -> Self {
        if secs < 60.0 {
            Self::ExtremelyUnsafe
        } else if secs < 86_400.0 {
            Self::VeryUnsafe
        } else if secs < SECS_PER_YEAR {
            Self::Unsafe
        } else if secs < 1_000.0 * SECS_PER_YEAR {
            Self::Moderate
        } else if secs < 1e6 * SECS_PER_YEAR {
            Self::Safe
        } else {
            Self::VerySafe
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub bits: f64,
    pub crack_time: String,
    pub tier: Tier,
}

/// Estimates entropy from the character pool, minus repeats and runs like `aaa` or `abcd`.
pub fn check(password: &str) -> Check {
    let chars: Vec<char> = password.chars().collect();
    if chars.is_empty() {
        return Check {
            bits: 0.0,
            crack_time: "instantly".into(),
            tier: Tier::ExtremelyUnsafe,
        };
    }
    let lower = password.to_lowercase();
    if COMMON.iter().any(|c| *c == lower) {
        return Check {
            bits: 0.0,
            crack_time: "instantly".into(),
            tier: Tier::ExtremelyUnsafe,
        };
    }

    let mut pool = 0.0;
    if chars.iter().any(char::is_ascii_lowercase) {
        pool += 26.0;
    }
    if chars.iter().any(char::is_ascii_uppercase) {
        pool += 26.0;
    }
    if chars.iter().any(char::is_ascii_digit) {
        pool += 10.0;
    }
    if chars.iter().any(|c| c.is_ascii_punctuation() || *c == ' ') {
        pool += 33.0;
    }
    if chars.iter().any(|c| !c.is_ascii()) {
        pool += 100.0;
    }

    // Characters that repeat or continue a run (a→b→c, 3→2→1) add almost nothing.
    let mut effective = 1.0;
    for w in chars.windows(2) {
        let step = i64::from(u32::from(w[1])) - i64::from(u32::from(w[0]));
        effective += if step == 0 || step.abs() == 1 {
            0.25
        } else {
            1.0
        };
    }
    for word in WORDS {
        if lower.contains(word) {
            effective -= word.len() as f64 - 1.0;
        }
    }
    // A year like 1999 or 2024 is one guess out of ~100, not four random digits.
    if chars.windows(4).any(|w| matches!(w, ['1', '9', a, b] | ['2', '0', a, b] if a.is_ascii_digit() && b.is_ascii_digit())) {
        effective -= 2.0;
    }
    let bits = effective.max(1.0) * f64::log2(pool);
    let secs = bits.exp2() / 2.0 / GUESSES_PER_SEC;
    Check {
        bits,
        crack_time: human_time(secs),
        tier: Tier::from_seconds(secs),
    }
}

/// Plain-language reasons behind the score: `(text, good)`, problems first.
pub fn findings(password: &str) -> Vec<(String, bool)> {
    let chars: Vec<char> = password.chars().collect();
    let lower = password.to_lowercase();
    let mut bad = Vec::new();
    let mut good = Vec::new();
    if COMMON.iter().any(|c| *c == lower) {
        bad.push("One of the most-used passwords".to_owned());
    }
    let n = chars.len();
    if n < 12 {
        bad.push(format!("Only {n} characters, 12 or more is better"));
    } else {
        good.push(format!("{n} characters"));
    }
    if let Some(w) = WORDS
        .iter()
        .filter(|w| lower.contains(*w))
        .max_by_key(|w| w.len())
    {
        bad.push(format!("Contains the common word \"{w}\""));
    }
    if chars.windows(4).any(|w| matches!(w, ['1', '9', a, b] | ['2', '0', a, b] if a.is_ascii_digit() && b.is_ascii_digit())) {
        bad.push("Contains a year".to_owned());
    }
    let has_run = chars.windows(3).any(|w| {
        let d1 = i64::from(u32::from(w[1])) - i64::from(u32::from(w[0]));
        let d2 = i64::from(u32::from(w[2])) - i64::from(u32::from(w[1]));
        (d1 == 0 && d2 == 0) || (d1 == 1 && d2 == 1) || (d1 == -1 && d2 == -1)
    });
    if has_run {
        bad.push("Repeated or sequential characters".to_owned());
    }
    let classes = [
        ("lowercase", chars.iter().any(char::is_ascii_lowercase)),
        ("uppercase", chars.iter().any(char::is_ascii_uppercase)),
        ("numbers", chars.iter().any(char::is_ascii_digit)),
        ("symbols", chars.iter().any(|c| !c.is_ascii_alphanumeric())),
    ];
    let has: Vec<&str> = classes.iter().filter(|c| c.1).map(|c| c.0).collect();
    let missing: Vec<&str> = classes.iter().filter(|c| !c.1).map(|c| c.0).collect();
    if !missing.is_empty() {
        bad.push(format!("No {}", join(&missing, "or")));
    }
    if !has.is_empty() {
        let mut t = join(&has, "and");
        t[..1].make_ascii_uppercase();
        good.push(t);
    }
    bad.into_iter()
        .map(|t| (t, false))
        .chain(good.into_iter().map(|t| (t, true)))
        .collect()
}

fn join(items: &[&str], last: &str) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., end] => format!("{} {last} {end}", rest.join(", ")),
    }
}

/// The sentence shown under the tier, e.g. "Could be cracked in about 3 years".
pub fn crack_line(time: &str) -> String {
    if time == "instantly" {
        "Could be cracked instantly".to_owned()
    } else if time.starts_with("longer") {
        format!("Cracking it would take {time}")
    } else {
        format!("Could be cracked in {time}")
    }
}

fn human_time(secs: f64) -> String {
    let years = secs / SECS_PER_YEAR;
    let unit = |v: f64, name: &str| {
        let n = v.round();
        if n <= 1.0 {
            format!("about 1 {name}")
        } else {
            format!("about {n:.0} {name}s")
        }
    };
    if secs < 1.0 {
        "instantly".into()
    } else if secs < 60.0 {
        unit(secs, "second")
    } else if secs < 3_600.0 {
        unit(secs / 60.0, "minute")
    } else if secs < 86_400.0 {
        unit(secs / 3_600.0, "hour")
    } else if years < 1.0 {
        unit(secs / 86_400.0, "day")
    } else if years < 100.0 {
        unit(years, "year")
    } else if years < 1e6 {
        unit(years / 100.0, "century").replace("centurys", "centuries")
    } else if years < 1e9 {
        unit(years / 1e6, "million year")
    } else if years < 1e12 {
        unit(years / 1e9, "billion year")
    } else {
        "longer than the universe will exist".into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn findings_explain_weak_password() {
        let f = super::findings("Summer2024!");
        let text: Vec<&str> = f.iter().map(|(t, _)| t.as_str()).collect();
        assert!(text.contains(&"Only 11 characters, 12 or more is better"));
        assert!(text.contains(&"Contains the common word \"summer\""));
        assert!(text.contains(&"Contains a year"));
        assert!(
            f.iter()
                .any(|(t, g)| *g && t == "Lowercase, uppercase, numbers and symbols")
        );
    }

    use super::{Tier, check};

    #[test]
    fn tiers_follow_strength() {
        assert_eq!(check("").tier, Tier::ExtremelyUnsafe);
        assert_eq!(check("Password").tier, Tier::ExtremelyUnsafe);
        assert_eq!(check("abcdefgh").tier, Tier::ExtremelyUnsafe);
        assert_eq!(check("k8#Lq2!vZr9@Wm4$Tp7&").tier, Tier::VerySafe);
        let mid = check("tr7kq9zm").tier;
        assert!(
            mid.level() < Tier::Safe.level(),
            "8 lowercase+digits is not safe: {mid:?}"
        );
    }

    #[test]
    fn crack_time_reads_naturally() {
        assert_eq!(check("123456").crack_time, "instantly");
        assert!(
            check("k8#Lq2!vZr9@Wm4$Tp7&")
                .crack_time
                .contains("universe")
        );
        assert!(!check("x7#Kq2!vZr9@").crack_time.contains("centurys"));
    }
}
