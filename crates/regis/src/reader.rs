//! Reading ReGIS without interpreting it: what commands, options,
//! macrograph operations, strings and coordinates bytes hold, as this
//! renderer's own lexer reads them, for a sender that checks a fragment
//! of ReGIS before placing it inside a numbered drawing's contents (the
//! script API's raw escape, neoteletext-common `docs/script-api.md`
//! section 6.3).
//!
//! The bytes go through the same steps the interpreter's input does: `@`
//! is handled at the level of the byte stream, before the lexer, outside
//! quoted strings (manual chapter 9; `terminal/source.rs`), and the lexer
//! is the interpreter's own, given the digit mode the interpreter would
//! be in (`machine/command.rs`, `digit_mode`). Which letters are key
//! letters, which are options and which stand inside a polygon fill's
//! body follows the interpreter's grammar: a letter at command level
//! (outside every parenthesis, or directly inside a fill's) begins a
//! command; a letter directly inside a command's parenthesis is one of
//! its options (manual chapter 1, "Command Syntax"; chapter 11).

use alloc::vec::Vec;

use crate::lexer::{DigitMode, Lexer, Token};
use crate::limits::MAX_NESTING;
use crate::machine::Command;

/// One thing a [`Reader`] found, in the order the bytes hold them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Part {
    /// A letter at command level, folded to upper case: a key letter
    /// where it names a command (manual chapter 1, table 1-1), otherwise
    /// a letter the interpreter ignores. `in_fill` when it stands
    /// directly inside a polygon fill's body (chapter 11).
    Command {
        /// The letter.
        letter: u8,
        /// Inside a fill's body.
        in_fill: bool,
    },
    /// A letter directly inside a command's options, folded to upper
    /// case.
    Option {
        /// The command's key letter.
        command: u8,
        /// The option's letter.
        letter: u8,
    },
    /// `@` and a letter: a macrograph is called (chapter 9). The letter
    /// is folded to upper case.
    Call(u8),
    /// `@:` and a letter: a macrograph is defined; its body, up to `@;`,
    /// is not read as commands.
    Definition(u8),
    /// `@.`: every macrograph is cleared.
    ClearMacrographs,
    /// `@` and a byte that names no macrograph operation, which the
    /// interpreter ignores.
    StrayAt(u8),
    /// A bracketed extent, `[x,y]` or a part of one.
    Extent,
    /// A digit at command level: a pixel vector (chapter 4).
    PixelVector,
    /// A quoted string of `bytes` bytes as written: a doubled quote
    /// counts once, as it is kept, and a control character counts though
    /// the lexer drops it.
    Text {
        /// Its length.
        bytes: usize,
    },
    /// `;`, the resynchronisation command (chapter 1).
    Resynchronisation,
}

/// Where a `@` has left the reader (chapter 9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum At {
    #[default]
    None,
    /// `@` was read.
    Seen,
    /// `@:` was read: the letter being defined is next.
    Letter,
    /// Inside a definition, which runs to `@;` whatever it holds.
    Defining { at_seen: bool },
}

/// What an open parenthesis began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    /// A command's options: the command's key letter.
    Options(u8),
    /// A polygon fill's body, which holds commands.
    Fill,
    /// Anything nested inside options, or a parenthesis with no command.
    Inner,
}

/// Reads ReGIS bytes as the interpreter's input does, and reports what
/// they hold. It keeps no more than the interpreter's own reading state:
/// the lexer's token in progress and at most [`MAX_NESTING`] open
/// parentheses, beyond which, as the interpreter does, it only counts.
#[derive(Debug, Default)]
pub struct Reader {
    lexer: Lexer,
    at: At,
    opened: Vec<Open>,
    /// Parentheses open beyond [`MAX_NESTING`].
    overflow: usize,
    /// The key letter of the command in force.
    command: Option<u8>,
    /// A character cell is being loaded: letters A to F are digits.
    loading_cell: bool,
    /// The bytes of the quoted string being read.
    string_bytes: usize,
}

impl Reader {
    /// A reader at command level, as the interpreter stands after `;`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads `bytes`, giving each [`Part`] to `found` in order.
    pub fn read(&mut self, bytes: &[u8], found: &mut dyn FnMut(Part)) {
        for &byte in bytes {
            self.byte(byte, found);
        }
    }

    /// Ends the input: gives a string or number that was waiting only for
    /// the byte after it, as the interpreter's lexer does at the end.
    pub fn finish(&mut self, found: &mut dyn FnMut(Part)) {
        if let Some(token) = self.lexer.finish() {
            self.token(&token, found);
        }
    }

    /// Whether the bytes read end where a command may begin, and the
    /// bytes after them are read as they would be after `;`: no quoted
    /// string, extent or number in progress, no parenthesis open, no `@`
    /// waiting for what follows it, no definition being read, and no
    /// character cell being loaded, in which letters A to F are digits
    /// (chapter 8). Asked after [`Reader::finish`].
    #[must_use]
    pub fn at_rest(&self) -> bool {
        self.lexer.is_idle()
            && self.at == At::None
            && self.opened.is_empty()
            && self.overflow == 0
            && self.digit_mode() == DigitMode::Bare
    }

    fn byte(&mut self, byte: u8, found: &mut dyn FnMut(Part)) {
        if self.lexer.in_string() {
            // "ReGIS does not recognize any commands in a quoted text
            // string" (chapter 9); the closing quote is counted here and
            // taken off when the string ends.
            self.string_bytes = self.string_bytes.saturating_add(1);
            self.lex(byte, found);
            return;
        }
        match core::mem::take(&mut self.at) {
            At::None if byte == b'@' => self.at = At::Seen,
            At::None => self.lex(byte, found),
            At::Seen => match byte {
                b':' => self.at = At::Letter,
                b'.' => found(Part::ClearMacrographs),
                _ if byte.is_ascii_alphabetic() => found(Part::Call(byte.to_ascii_uppercase())),
                _ => found(Part::StrayAt(byte)),
            },
            At::Letter => {
                if byte.is_ascii_alphabetic() {
                    found(Part::Definition(byte.to_ascii_uppercase()));
                    self.at = At::Defining { at_seen: false };
                }
            }
            At::Defining { at_seen } => {
                if !(at_seen && byte == b';') {
                    self.at = At::Defining { at_seen: byte == b'@' };
                }
            }
        }
    }

    fn lex(&mut self, byte: u8, found: &mut dyn FnMut(Part)) {
        loop {
            let lexed = self.lexer.push(byte, self.digit_mode());
            if let Some(token) = lexed.token {
                self.token(&token, found);
            }
            if lexed.consumed {
                break;
            }
        }
    }

    /// The digit mode the interpreter would be in (`machine/command.rs`).
    fn digit_mode(&self) -> DigitMode {
        if !self.at_command_level() {
            DigitMode::Number
        } else if self.command == Some(b'L') && self.loading_cell {
            DigitMode::Hex
        } else {
            DigitMode::Bare
        }
    }

    fn at_command_level(&self) -> bool {
        self.overflow == 0 && self.opened.last().is_none_or(|open| *open == Open::Fill)
    }

    fn in_fill(&self) -> bool {
        self.opened.contains(&Open::Fill)
    }

    fn open(&mut self, open: Open) {
        if self.overflow > 0 || self.opened.len() >= MAX_NESTING {
            self.overflow = self.overflow.saturating_add(1);
        } else {
            self.opened.push(open);
        }
    }

    fn close(&mut self) -> Option<Open> {
        if self.overflow > 0 {
            self.overflow = self.overflow.saturating_sub(1);
            None
        } else {
            self.opened.pop()
        }
    }

    fn token(&mut self, token: &Token, found: &mut dyn FnMut(Part)) {
        if *token == Token::Resync {
            // `;` closes whatever was open and waits for a key letter.
            self.opened.clear();
            self.overflow = 0;
            self.command = None;
            self.loading_cell = false;
            found(Part::Resynchronisation);
            return;
        }
        if let Token::Text { .. } = token {
            found(Part::Text { bytes: self.string_bytes.saturating_sub(1) });
            self.string_bytes = 0;
        }
        if self.at_command_level() {
            self.argument(token, found);
        } else {
            match token {
                Token::Open => self.open(Open::Inner),
                Token::Close => {
                    self.close();
                }
                Token::Letter(letter) => {
                    if self.overflow == 0
                        && let Some(Open::Options(command)) = self.opened.last()
                    {
                        found(Part::Option { command: *command, letter: *letter });
                    }
                }
                Token::Extent(_) => found(Part::Extent),
                _ => {}
            }
        }
    }

    /// A token at command level, as the interpreter's `argument` takes it.
    fn argument(&mut self, token: &Token, found: &mut dyn FnMut(Part)) {
        let in_fill = self.in_fill();
        match token {
            Token::Letter(letter) => {
                found(Part::Command { letter: *letter, in_fill });
                if let Some(command) = Command::of(*letter)
                    && (!in_fill || command.allowed_in_fill())
                {
                    self.command = Some(*letter);
                    self.loading_cell = false;
                }
            }
            Token::Open => {
                let open = match self.command {
                    Some(b'F') if !in_fill => {
                        self.command = None;
                        Open::Fill
                    }
                    Some(command) => Open::Options(command),
                    None => Open::Inner,
                };
                self.open(open);
            }
            Token::Close if in_fill => {
                self.close();
                self.command = Some(b'F');
            }
            Token::Extent(_) => found(Part::Extent),
            Token::Digit(_) => found(Part::PixelVector),
            Token::Text { bytes, .. } if self.command == Some(b'L') => self.loading_cell = !bytes.is_empty(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
