use crate::generator::{MAX_LENGTH, MIN_LENGTH, PasswordOptions, generate};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    LaunchGui,
    PrintHelp,
    Generate {
        options: PasswordOptions,
        count: usize,
        copy: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError(pub String);

pub const HELP_TEXT: &str = "\
Passgen — minimalist cryptographic password generator (Windows 10/11)

Usage:
  passgen                 Launch desktop app
  passgen [OPTIONS]       Generate password(s) in terminal

Options:
  -l, --length <N>        Password length (8-64, default: saved or 16)
  -u, --upper             Include uppercase letters (A-Z)
  -s, --symbols           Include symbols (!@#$%^&*-_+=?)
  -a, --no-ambiguous      Exclude ambiguous characters (0 O 1 l I)
      --no-lower          Exclude lowercase letters
      --no-digits         Exclude numbers
  -n, --count <N>         Number of passwords to generate (1-50, default: 1)
  -c, --copy              Copy the last generated password to clipboard
  -h, --help              Show this help";

/// Parse CLI arguments (excluding argv[0]).
///
/// # Errors
/// Returns `CliError` for unknown flags or invalid numeric values.
pub fn parse_args<I, S>(args: I, base: PasswordOptions) -> Result<CliAction, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter().map(|s| s.as_ref().to_owned()).peekable();
    if iter.peek().is_none() {
        return Ok(CliAction::LaunchGui);
    }

    let mut options = base;
    let mut count: usize = 1;
    let mut copy = false;

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(CliAction::PrintHelp),
            "-u" | "--upper" => options.uppercase = true,
            "-s" | "--symbols" => options.symbols = true,
            "-a" | "--no-ambiguous" => options.exclude_ambiguous = true,
            "--no-lower" => options.lowercase = false,
            "--no-digits" => options.digits = false,
            "-c" | "--copy" => copy = true,
            "-l" | "--length" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| CliError(format!("Missing value for {arg}")))?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| CliError(format!("Invalid length: {raw}")))?;
                options.length = parsed.clamp(MIN_LENGTH, MAX_LENGTH);
            }
            "-n" | "--count" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| CliError(format!("Missing value for {arg}")))?;
                let parsed: usize = raw
                    .parse()
                    .map_err(|_| CliError(format!("Invalid count: {raw}")))?;
                count = parsed.clamp(1, 50);
            }
            other => return Err(CliError(format!("Unknown option: {other}"))),
        }
    }

    Ok(CliAction::Generate {
        options,
        count,
        copy,
    })
}

/// Execute a CLI generation request and return the lines to print.
///
/// # Errors
/// Returns an error string if password generation fails.
pub fn run_generate(
    options: PasswordOptions,
    count: usize,
    copy: bool,
) -> Result<Vec<String>, String> {
    let mut results = Vec::with_capacity(count);
    for _ in 0..count {
        let pw = generate(options).map_err(|e| e.to_string())?;
        results.push(pw.value);
    }
    if copy
        && let Some(last) = results.last()
        && let Ok(mut cb) = arboard::Clipboard::new()
    {
        let _ = cb.set_text(last.clone());
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_args_launches_gui() {
        let res = parse_args(Vec::<&str>::new(), PasswordOptions::default());
        assert_eq!(res, Ok(CliAction::LaunchGui));
    }

    #[test]
    fn parses_flags_and_clamps_values() {
        let res = parse_args(
            ["-l", "24", "--upper", "--symbols", "-n", "3", "-c"],
            PasswordOptions::default(),
        );
        assert_eq!(
            res,
            Ok(CliAction::Generate {
                options: PasswordOptions {
                    length: 24,
                    lowercase: true,
                    uppercase: true,
                    digits: true,
                    symbols: true,
                    exclude_ambiguous: false,
                },
                count: 3,
                copy: true,
            })
        );
    }

    #[test]
    fn rejects_unknown_flag() {
        let res = parse_args(["--wat"], PasswordOptions::default());
        assert!(res.is_err());
    }
}
