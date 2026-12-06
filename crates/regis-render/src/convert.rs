//! `regis-render convert`: a picture drawn for the VT340's 800 by 480
//! screen converted to NeoTeletext's 960 by 540 by `regis::widen`
//! (DEC-7792 items 5 and 6), for the renderer's own use; channel builders
//! use the engine's `neottx regis-convert`.
//!
//! ```text
//! regis-render convert [--font FILE] [--max-bytes N] [--report FILE] INPUT OUTPUT
//! ```
//!
//! The converted picture is checked by drawing it with the font given (the
//! VT340's by default). A refused picture writes no output, and the
//! program fails with the reason; with `--report` the report is written
//! in either case.

use std::fmt::Write as _;
use std::fs;

use regis::widen::{Refusal, Widened};
use regis::{Font, Terminal};

/// How to call the subcommand.
pub(crate) const USAGE: &str = "usage: regis-render convert [--font FILE] [--max-bytes N] [--report FILE] INPUT OUTPUT";

/// What the command line asked of `convert`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Arguments {
    pub(crate) font: Option<String>,
    /// The longest converted picture written; the input bound if not given.
    pub(crate) max_bytes: Option<usize>,
    pub(crate) report: Option<String>,
    pub(crate) input: String,
    pub(crate) output: String,
}

impl Arguments {
    /// Reads the words after `convert`.
    pub(crate) fn parse(mut words: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut arguments = Self::default();
        let mut files = Vec::new();
        while let Some(word) = words.next() {
            match word.as_str() {
                "--font" => arguments.font = Some(words.next().ok_or("--font needs a file")?),
                "--report" => arguments.report = Some(words.next().ok_or("--report needs a file")?),
                "--max-bytes" => {
                    let number = words.next().ok_or("--max-bytes needs a number")?;
                    let bytes = number.parse().ok().filter(|bytes| *bytes != 0);
                    arguments.max_bytes = Some(bytes.ok_or_else(|| format!("--max-bytes: {number} is not 1 or more"))?);
                }
                option if option.starts_with("--") => return Err(format!("unknown option {option}")),
                _ => files.push(word),
            }
        }
        let [input, output] = <[String; 2]>::try_from(files).map_err(|_| "an input and an output file are needed")?;
        arguments.input = input;
        arguments.output = output;
        Ok(arguments)
    }
}

/// Converts the input, writes the output and the report.
pub(crate) fn run(arguments: &Arguments, font: &Font, max_input_bytes: usize) -> Result<(), String> {
    let input = crate::read_bounded(&arguments.input)?;
    let terminal = || {
        let mut terminal = Terminal::new();
        terminal.set_font(font.clone());
        terminal
    };
    let result = regis::widen::convert(&input, arguments.max_bytes.unwrap_or(max_input_bytes), &terminal);
    if let Some(path) = &arguments.report {
        fs::write(path, report(&arguments.input, input.len(), &result)).map_err(|error| format!("{path}: {error}"))?;
    }
    let widened = result.map_err(|refusal| format!("{}: not converted: {refusal}", arguments.input))?;
    fs::write(&arguments.output, &widened.bytes).map_err(|error| format!("{}: {error}", arguments.output))
}

/// The report: one `name: value` line each.
pub(crate) fn report(input: &str, input_bytes: usize, result: &Result<Widened, Refusal>) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "input: {input}");
    match result {
        Ok(widened) => {
            let erase =
                if widened.erased { "the last erase's background" } else { "colour 0, the picture never erases" };
            let _ = writeln!(text, "result: converted");
            let _ = writeln!(text, "bytes: {input_bytes} to {}", widened.bytes.len());
            let _ = writeln!(text, "addressing commands composed: {}", widened.addressing_rewritten);
            let _ = writeln!(text, "band colour: {} ({erase})", widened.band_colour);
            let _ = writeln!(text, "band pixels not the band colour: 0");
            let _ = writeln!(text, "work units: {}", widened.work);
        }
        Err(refusal) => {
            let _ = writeln!(text, "result: refused: {refusal}");
            let _ = writeln!(text, "bytes: {input_bytes}");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Arguments, report};
    use regis::widen::Refusal;

    fn parse(words: &[&str]) -> Result<Arguments, String> {
        Arguments::parse(words.iter().map(ToString::to_string))
    }

    #[test]
    fn options_and_two_files_are_read() {
        let arguments = parse(&["--font", "f", "--max-bytes", "1048576", "--report", "r", "in", "out"]).unwrap();
        assert_eq!(arguments.font.as_deref(), Some("f"));
        assert_eq!(arguments.max_bytes, Some(1_048_576));
        assert_eq!(arguments.report.as_deref(), Some("r"));
        assert_eq!((arguments.input.as_str(), arguments.output.as_str()), ("in", "out"));
        for bad in [&["in"][..], &["--max-bytes", "0", "in", "out"], &["--max-bytes", "x", "in", "out"], &["--report"]]
        {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_refusal_is_reported_with_its_reason() {
        let text = report("a.regis", 12, &Err(Refusal::Scroll { at: 4 }));
        assert_eq!(text, "input: a.regis\nresult: refused: a scroll (byte 4)\nbytes: 12\n");
    }
}
