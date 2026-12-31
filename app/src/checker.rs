#![allow(clippy::suboptimal_flops)]
//! Offline password strength check: estimated brute-force crack time, algorithmic pattern
//! detection, and safety tier. Nothing typed here is stored or sent anywhere.

/// Guesses per second for an offline attack on a fast hash with a multi-GPU rig.
const GUESSES_PER_SEC: f64 = 1e10;
const SECS_PER_YEAR: f64 = 31_557_600.0;

/// Most-used passwords: an exact match (raw or simple leetspeak) means "cracked instantly".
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

/// Common words, names, teams and places that attackers combine with digits and symbols.
static COMMON_WORDS_RAW: &str = include_str!("common.txt");

/// Longer input is judged on its first part, which keeps typing smooth after a huge paste.
const MAX_ANALYZED: usize = 256;

/// High-frequency weak roots attackers try first (matched raw and after leetspeak normalization).
const WEAK_ROOTS: &[&str] = &[
    "password", "iloveyou", "sunshine", "princess", "football", "baseball", "computer", "welcome",
    "letmein", "trustno", "michael", "dragon", "monkey", "qwerty", "master", "shadow", "summer",
    "winter", "spring", "autumn", "soccer", "secret", "jordan", "admin", "login", "hello", "pass",
    "love", "user",
];

const KEYBOARD_ROWS: &[&str] = &[
    "1234567890-=",
    "qwertyuiop[]\\",
    "asdfghjkl;'",
    "zxcvbnm,./",
    "1qaz",
    "2wsx",
    "3edc",
    "4rfv",
    "5tgb",
    "6yhn",
    "7ujm",
    "8ik,",
    "9ol.",
    "0p;/",
    "0okm",
    "9ijn",
    "8uhb",
    "7ygv",
    "6tfc",
    "5rdx",
    "4esz",
];

#[cfg(test)]
pub fn is_weak_root(word: &str) -> bool {
    WEAK_ROOTS.contains(&word)
}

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
    #[must_use]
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
    #[must_use]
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

pub struct Check {
    pub crack_time: String,
    pub tier: Tier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PatternKind {
    WeakRoot { leet: bool },
    Word,
    KeyboardWalk,
    SequentialRun,
    RepeatChar,
    RepeatedSubstring,
    Year,
}

struct PatternMatch {
    start: usize,
    end: usize,
    bits: f64,
    kind: PatternKind,
    token: String,
}

const fn unshifted_key(c: char) -> char {
    match c {
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        _ => c.to_ascii_lowercase(),
    }
}

const fn normalize_leet(c: char, one_as: char) -> char {
    match c {
        '@' => 'a',
        '0' => 'o',
        '3' => 'e',
        '$' => 's',
        '1' => one_as,
        _ => c.to_ascii_lowercase(),
    }
}

fn char_pool(chars: &[char]) -> (f64, bool, bool, bool, bool) {
    let lower = chars.iter().any(char::is_ascii_lowercase);
    let upper = chars.iter().any(char::is_ascii_uppercase);
    let digit = chars.iter().any(char::is_ascii_digit);
    let sym = chars.iter().any(|c| c.is_ascii_punctuation() || *c == ' ');
    let non_ascii = chars.iter().any(|c| !c.is_ascii());
    let mut pool = 0.0_f64;
    if lower {
        pool += 26.0;
    }
    if upper {
        pool += 26.0;
    }
    if digit {
        pool += 10.0;
    }
    if sym {
        pool += 33.0;
    }
    if non_ascii {
        pool += 100.0;
    }
    (pool.max(1.0), lower, upper, digit, sym)
}

fn matches_at(text: &[char], at: usize, word: &str) -> bool {
    text.len() >= at + word.len()
        && text[at..]
            .iter()
            .zip(word.bytes())
            .all(|(&c, b)| c == char::from(b))
}

fn find_words(lower: &[char], norm_i: &[char], norm_l: &[char], out: &mut Vec<PatternMatch>) {
    let mut push = |i: usize, word: &str, bits: f64, kind: PatternKind| {
        let end = i + word.len();
        out.push(PatternMatch {
            start: i,
            end,
            bits,
            kind,
            token: word.to_string(),
        });
    };
    let listed = crate::generator::wordlist();
    let list_bits = (listed.len() as f64).log2();
    let letter = |i: usize| lower.get(i).is_some_and(char::is_ascii_alphabetic);
    for i in 0..lower.len() {
        let leet_at = |w: &str| matches_at(norm_i, i, w) || matches_at(norm_l, i, w);
        for &root in WEAK_ROOTS {
            if matches_at(lower, i, root) {
                push(i, root, 10.0, PatternKind::WeakRoot { leet: false });
            } else if leet_at(root) {
                push(i, root, 11.0, PatternKind::WeakRoot { leet: true });
            }
        }
        for word in COMMON_WORDS_RAW.lines() {
            if matches_at(lower, i, word) {
                push(i, word, 10.0, PatternKind::Word);
            } else if word.len() > 4 && leet_at(word) {
                push(i, word, 11.0, PatternKind::WeakRoot { leet: true });
            }
        }
        for &word in listed {
            // Three letters turn up in random text, so they count only when they stand alone.
            let alone = (i == 0 || !letter(i - 1)) && !letter(i + word.len());
            if (word.len() > 3 || alone) && matches_at(lower, i, word) {
                push(i, word, list_bits, PatternKind::Word);
            }
        }
    }
}

const fn is_word(kind: PatternKind) -> bool {
    matches!(kind, PatternKind::WeakRoot { .. } | PatternKind::Word)
}

/// Bits for capitals in words: one choice when every word has them, otherwise one per word.
fn capital_bits(chars: &[char], selected: &[PatternMatch]) -> f64 {
    let words = selected.iter().filter(|m| is_word(m.kind));
    let capitalized = words
        .clone()
        .filter(|m| chars[m.start..m.end].iter().any(char::is_ascii_uppercase))
        .count();
    if capitalized == words.count() {
        capitalized.min(1) as f64
    } else {
        capitalized as f64
    }
}

/// Bits for the characters no pattern explains, in a password that contains words.
fn leftover_bits(chars: &[char], covered: &[bool]) -> f64 {
    let mut bits = 0.0;
    let mut separator = None;
    let mut i = 0;
    while i < chars.len() {
        if covered[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && !covered[i] {
            i += 1;
        }
        let mut run = &chars[start..i];
        // The same separator before each next word is one choice, however often it repeats.
        if i < chars.len()
            && let [rest @ .., last] = run
            && !last.is_ascii_alphanumeric()
            && separator.replace(*last) == Some(*last)
        {
            run = rest;
        }
        if !run.is_empty() {
            bits += run.len() as f64 * char_pool(run).0.log2();
        }
    }
    bits
}

fn find_keyboard_walks(chars: &[char], out: &mut Vec<PatternMatch>) {
    let unshifted: Vec<char> = chars.iter().copied().map(unshifted_key).collect();
    let n = unshifted.len();
    for &row in KEYBOARD_ROWS {
        let rc: Vec<char> = row.chars().collect();
        let rev: Vec<char> = rc.iter().copied().rev().collect();
        for seq in [&rc, &rev] {
            let sl = seq.len();
            if sl < 4 || n < 4 {
                continue;
            }
            let mut i = 0;
            while i + 4 <= n {
                if let Some(pos) = seq.iter().position(|&c| c == unshifted[i]) {
                    let mut len = 1;
                    while i + len < n && pos + len < sl && unshifted[i + len] == seq[pos + len] {
                        len += 1;
                    }
                    if len >= 4 {
                        // Skip pure sequential digit runs here so SequentialRun reports them cleanly.
                        let all_digits = chars[i..i + len].iter().all(char::is_ascii_digit);
                        if !all_digits {
                            #[allow(clippy::cast_precision_loss)]
                            let bits = 7.9 + (len - 3) as f64;
                            out.push(PatternMatch {
                                start: i,
                                end: i + len,
                                bits,
                                kind: PatternKind::KeyboardWalk,
                                token: chars[i..i + len].iter().collect(),
                            });
                        }
                        i += len;
                        continue;
                    }
                }
                i += 1;
            }
        }
    }
}

#[allow(clippy::many_single_char_names)]
fn find_sequential_and_repeats(chars: &[char], pool: f64, out: &mut Vec<PatternMatch>) {
    let n = chars.len();
    let pool_bits = pool.log2().max(1.0);

    // Repeated identical characters (len >= 3)
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && chars[j] == chars[i] {
            j += 1;
        }
        let len = j - i;
        if len >= 3 {
            #[allow(clippy::cast_precision_loss)]
            let bits = pool_bits + (len as f64).log2();
            out.push(PatternMatch {
                start: i,
                end: j,
                bits,
                kind: PatternKind::RepeatChar,
                token: chars[i..j].iter().collect(),
            });
        }
        i = j;
    }

    // Sequential runs (len >= 3, same class: both ASCII digits or both ASCII letters, step +/-1)
    let mut s = 0;
    while s + 3 <= n {
        let a = chars[s].to_ascii_lowercase();
        let b = chars[s + 1].to_ascii_lowercase();
        let same_class = (a.is_ascii_digit() && b.is_ascii_digit())
            || (a.is_ascii_lowercase() && b.is_ascii_lowercase());
        if same_class {
            let step = i32::from(b as u8) - i32::from(a as u8);
            if step == 1 || step == -1 {
                let mut end = s + 2;
                while end < n {
                    let prev = chars[end - 1].to_ascii_lowercase();
                    let cur = chars[end].to_ascii_lowercase();
                    let ok_class = (prev.is_ascii_digit() && cur.is_ascii_digit())
                        || (prev.is_ascii_lowercase() && cur.is_ascii_lowercase());
                    if ok_class && i32::from(cur as u8) - i32::from(prev as u8) == step {
                        end += 1;
                    } else {
                        break;
                    }
                }
                let len = end - s;
                if len >= 3 {
                    let class_size: f64 = if a.is_ascii_digit() { 10.0 } else { 26.0 };
                    #[allow(clippy::cast_precision_loss)]
                    let bits = class_size.log2() + 1.0 + (len - 3) as f64 * 0.5;
                    out.push(PatternMatch {
                        start: s,
                        end,
                        bits,
                        kind: PatternKind::SequentialRun,
                        token: chars[s..end].iter().collect(),
                    });
                    s = end;
                    continue;
                }
            }
        }
        s += 1;
    }

    // Repeated substrings (period 2 repeated >=3 times, or period >=3 repeated >=2 times)
    let lower: Vec<char> = chars.iter().map(char::to_ascii_lowercase).collect();
    for p in 2..=(n / 2) {
        let min_reps = if p == 2 { 3 } else { 2 };
        let mut idx = 0;
        while idx + p * min_reps <= n {
            let unit = &lower[idx..idx + p];
            // Skip uniform char units (already handled by RepeatChar)
            if unit.iter().all(|&c| c == unit[0]) {
                idx += 1;
                continue;
            }
            let mut reps = 1;
            while idx + (reps + 1) * p <= n && &lower[idx + reps * p..idx + (reps + 1) * p] == unit
            {
                reps += 1;
            }
            if reps >= min_reps {
                let end = idx + reps * p;
                #[allow(clippy::cast_precision_loss)]
                let bits = (p as f64) * pool_bits + (reps as f64).log2();
                out.push(PatternMatch {
                    start: idx,
                    end,
                    bits,
                    kind: PatternKind::RepeatedSubstring,
                    token: chars[idx..idx + p].iter().collect(),
                });
                idx = end;
                continue;
            }
            idx += 1;
        }
    }
}

fn find_years(chars: &[char], out: &mut Vec<PatternMatch>) {
    let n = chars.len();
    if n < 4 {
        return;
    }
    for i in 0..=(n - 4) {
        if !chars[i..i + 4].iter().all(char::is_ascii_digit) {
            continue;
        }
        // Ignore if flanked on BOTH sides by digits (long random digit run).
        let left_digit = i > 0 && chars[i - 1].is_ascii_digit();
        let right_digit = i + 4 < n && chars[i + 4].is_ascii_digit();
        if left_digit && right_digit {
            continue;
        }
        let s: String = chars[i..i + 4].iter().collect();
        if let Ok(year) = s.parse::<u32>()
            && (1950..=2035).contains(&year)
        {
            out.push(PatternMatch {
                start: i,
                end: i + 4,
                bits: 86.0_f64.log2(),
                kind: PatternKind::Year,
                token: s,
            });
        }
    }
}

fn is_common(text: &str) -> bool {
    COMMON.contains(&text) || COMMON_WORDS_RAW.lines().any(|w| w == text)
}

struct Analysis {
    crack_time: String,
    tier: Tier,
    selected: Vec<PatternMatch>,
    common_exact: Option<bool>, // Some(false) = raw, Some(true) = leet
}

/// The non-overlapping patterns that explain the password with the fewest bits: attackers try
/// the cheapest explanation first. `pool_bits` is the price of a character no pattern covers.
fn cheapest_cover(
    candidates: Vec<PatternMatch>,
    length: usize,
    pool_bits: f64,
) -> Vec<PatternMatch> {
    // best[end] = (bits for the first `end` characters, last pattern used, if any)
    let mut best: Vec<(f64, Option<usize>)> = vec![(0.0, None)];
    for end in 1..=length {
        let mut cheapest = (best[end - 1].0 + pool_bits, None);
        for (i, m) in candidates.iter().enumerate().filter(|(_, m)| m.end == end) {
            let bits = best[m.start].0 + m.bits;
            if bits < cheapest.0 {
                cheapest = (bits, Some(i));
            }
        }
        best.push(cheapest);
    }
    let mut chosen = Vec::new();
    let mut end = length;
    while end > 0 {
        if let Some(i) = best[end].1 {
            chosen.push(i);
            end = candidates[i].start;
        } else {
            end -= 1;
        }
    }
    let mut selected: Vec<PatternMatch> = candidates
        .into_iter()
        .enumerate()
        .filter(|(i, _)| chosen.contains(i))
        .map(|(_, m)| m)
        .collect();
    selected.sort_by_key(|m| m.start);
    selected
}

fn analyze(password: &str) -> Analysis {
    let chars: Vec<char> = password.chars().take(MAX_ANALYZED).collect();
    if chars.is_empty() {
        return Analysis {
            crack_time: "instantly".into(),
            tier: Tier::ExtremelyUnsafe,
            selected: Vec::new(),
            common_exact: None,
        };
    }

    let lower: Vec<char> = chars.iter().map(char::to_ascii_lowercase).collect();
    let norm_i: Vec<char> = chars
        .iter()
        .copied()
        .map(|c| normalize_leet(c, 'i'))
        .collect();
    let norm_l: Vec<char> = chars
        .iter()
        .copied()
        .map(|c| normalize_leet(c, 'l'))
        .collect();

    let lower_s: String = lower.iter().collect();
    if is_common(&lower_s) {
        return Analysis {
            crack_time: "instantly".into(),
            tier: Tier::ExtremelyUnsafe,
            selected: Vec::new(),
            common_exact: Some(false),
        };
    }
    let leet_as_i: String = norm_i.iter().collect();
    let leet_as_l: String = norm_l.iter().collect();
    if is_common(&leet_as_i) || is_common(&leet_as_l) {
        return Analysis {
            crack_time: "instantly".into(),
            tier: Tier::ExtremelyUnsafe,
            selected: Vec::new(),
            common_exact: Some(true),
        };
    }

    let (pool, ..) = char_pool(&chars);
    let pool_bits = pool.log2().max(1.0);

    let mut candidates = Vec::new();
    find_words(&lower, &norm_i, &norm_l, &mut candidates);
    find_keyboard_walks(&chars, &mut candidates);
    find_sequential_and_repeats(&chars, pool, &mut candidates);
    find_years(&chars, &mut candidates);

    let selected = cheapest_cover(candidates, chars.len(), pool_bits);
    let mut covered = vec![false; chars.len()];
    for m in &selected {
        covered[m.start..m.end].fill(true);
    }

    let rest = if selected.iter().any(|m| is_word(m.kind)) {
        leftover_bits(&chars, &covered) + capital_bits(&chars, &selected)
    } else {
        covered.iter().filter(|&&c| !c).count() as f64 * pool_bits
    };
    let bits = (selected.iter().map(|m| m.bits).sum::<f64>() + rest).max(1.0);
    let secs = bits.exp2() / 2.0 / GUESSES_PER_SEC;

    Analysis {
        crack_time: human_time(secs),
        tier: Tier::from_seconds(secs),
        selected,
        common_exact: None,
    }
}

/// Estimates how long a brute-force attack would take and classifies the password.
#[must_use]
pub fn check(password: &str) -> Check {
    let a = analyze(password);
    Check {
        crack_time: a.crack_time,
        tier: a.tier,
    }
}

/// Plain-English bullets explaining why a password is weak or strong: `(text, is_good)`.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn findings(password: &str) -> Vec<(String, bool)> {
    let chars: Vec<char> = password.chars().collect();
    let n = chars.len();
    if n == 0 {
        return Vec::new();
    }

    let a = analyze(password);
    let (_, lower, upper, digit, sym) = char_pool(&chars);
    let mut bad: Vec<String> = Vec::new();
    let mut good: Vec<String> = Vec::new();

    match a.common_exact {
        Some(false) => bad.push("One of the most-used passwords".into()),
        Some(true) => bad.push("Common password with simple substitutions".into()),
        None => {}
    }

    if n < 12 {
        bad.push(format!("Only {n} characters, 12 or more is better"));
    } else {
        good.push(format!("{n} characters"));
    }

    let mut words: Vec<&str> = a
        .selected
        .iter()
        .filter(|m| {
            matches!(
                m.kind,
                PatternKind::WeakRoot { leet: false } | PatternKind::Word
            )
        })
        .map(|m| m.token.as_str())
        .collect();
    words.sort_unstable();
    words.dedup();
    // Words outside our lists still count when separators set them apart.
    let split_words = password
        .split(['-', '_', ' ', '.'])
        .filter(|s| s.len() >= 3 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .count();
    let word_count = words.len().max(split_words);
    let is_passphrase = word_count >= 4 && n >= 16;
    if is_passphrase {
        if word_count < 6 {
            bad.push(format!("Only {word_count} words, 6 or more is better"));
        } else {
            good.push(format!("{word_count} words"));
        }
    }

    let mut reported_seq = false;
    let mut reported_year = false;
    for m in &a.selected {
        match m.kind {
            PatternKind::WeakRoot { leet: false } | PatternKind::Word => {
                if is_passphrase {
                    continue;
                }
                let msg = format!("Contains the common word \"{}\"", m.token);
                if !bad.contains(&msg) {
                    bad.push(msg);
                }
            }
            PatternKind::WeakRoot { leet: true } => {
                let msg = format!("Contains disguised word \"{}\"", m.token);
                if !bad.contains(&msg) {
                    bad.push(msg);
                }
            }
            PatternKind::KeyboardWalk => {
                bad.push(format!("Contains a keyboard pattern (\"{}\")", m.token));
            }
            PatternKind::RepeatedSubstring => {
                bad.push(format!("Repeats the pattern \"{}\"", m.token));
            }
            PatternKind::Year => {
                if !reported_year {
                    reported_year = true;
                    bad.push("Contains a year. Changing it every year does not help".into());
                }
            }
            PatternKind::SequentialRun | PatternKind::RepeatChar => {
                if !reported_seq {
                    reported_seq = true;
                    bad.push("Repeated or sequential characters".into());
                }
            }
        }
    }

    let mut missing = Vec::new();
    let mut has = Vec::new();
    if lower {
        has.push("lowercase");
    } else {
        missing.push("lowercase");
    }
    if upper {
        has.push("uppercase");
    } else if !is_passphrase {
        missing.push("uppercase");
    }
    if digit {
        has.push("numbers");
    } else if !is_passphrase {
        missing.push("numbers");
    }
    if sym {
        has.push("symbols");
    } else if !is_passphrase {
        missing.push("symbols");
    }

    if !missing.is_empty() {
        bad.push(format!("No {}", join(&missing, "or")));
    }
    if !has.is_empty() {
        let mut s = join(&has, "and");
        if let Some(first) = s.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        good.push(s);
    }

    bad.truncate(6);
    let mut out: Vec<(String, bool)> = bad.into_iter().map(|t| (t, false)).collect();
    out.extend(good.into_iter().map(|t| (t, true)));
    out
}

fn join(items: &[&str], last: &str) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., end] => format!("{} {last} {end}", rest.join(", ")),
    }
}

/// The sentence shown under the tier, e.g. "Could be cracked in about 3 years".
#[must_use]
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
    use super::{Tier, check, findings};

    #[test]
    fn findings_explain_weak_password() {
        let f = findings("Summer2024!");
        let text: Vec<&str> = f.iter().map(|(t, _)| t.as_str()).collect();
        assert!(text.contains(&"Only 11 characters, 12 or more is better"));
        assert!(text.contains(&"Contains the common word \"summer\""));
        assert!(text.iter().any(|t| t.starts_with("Contains a year")));
        assert!(
            f.iter()
                .any(|(t, g)| *g && t == "Lowercase, uppercase, numbers and symbols")
        );
    }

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

    #[test]
    fn catches_leetspeak_keyboard_walks_and_repeats() {
        assert_eq!(check("P@ssw0rd2025!").tier, Tier::ExtremelyUnsafe);
        let f_leet = findings("P@ssw0rd2025!");
        assert!(
            f_leet
                .iter()
                .any(|(t, g)| !g && t.contains("disguised word"))
        );

        assert_eq!(check("qwertyuiop1234").tier, Tier::ExtremelyUnsafe);
        let f_walk = findings("qwertyuiop1234");
        assert!(
            f_walk
                .iter()
                .any(|(t, g)| !g && t.contains("keyboard pattern"))
        );

        assert_eq!(check("abcabcabc").tier, Tier::ExtremelyUnsafe);
        let f_rep = findings("abcabcabc");
        assert!(
            f_rep
                .iter()
                .any(|(t, g)| !g && t.contains("Repeats the pattern"))
        );
    }

    #[test]
    fn passphrase_not_scolded_for_missing_symbols() {
        let f = findings("amber-velvet-orbit-maple-quartz");
        assert!(!f.iter().any(|(t, g)| !g && t.starts_with("No ")));
    }

    #[test]
    fn words_are_scored_as_words() {
        for weak in [
            "Liverpool2019!",
            "liverpool123",
            "charliechocolate",
            "Amber-Maple-Horse1",
        ] {
            let c = check(weak);
            assert!(
                c.tier.level() < Tier::Unsafe.level(),
                "{weak}: {}",
                c.crack_time
            );
        }
        let four = check("correcthorsebatterystaple").tier;
        assert!(four.level() < Tier::Moderate.level(), "{four:?}");
    }

    /// Check must not promise more than the generator that made the password.
    #[test]
    fn agrees_with_generated_passphrases_and_passwords() {
        use crate::generator::{GeneratorMode, PasswordOptions, generate};
        let mut opts = PasswordOptions {
            mode: GeneratorMode::Passphrase,
            ..PasswordOptions::default()
        };
        // Repeated words once scored too high.
        assert!(check("Axial-Cutie-Droop-Flung1-Brawn-Brawn").tier.level() <= Tier::Safe.level());
        for _ in 0..500 {
            let Ok(pw) = generate(&opts) else { continue };
            let level = check(&pw.value).tier.level();
            assert!(
                (Tier::Unsafe.level()..=Tier::Safe.level()).contains(&level),
                "{} scored {level}",
                pw.value
            );
        }
        opts.mode = GeneratorMode::Random;
        for _ in 0..200 {
            let Ok(pw) = generate(&opts) else { continue };
            assert_eq!(check(&pw.value).tier, Tier::VerySafe, "{}", pw.value);
        }
    }

    #[test]
    fn huge_paste_is_capped() {
        assert_eq!(check(&"ab1".repeat(100_000)).tier.level(), 0);
    }
}
