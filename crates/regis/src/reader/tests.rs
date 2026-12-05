use alloc::vec::Vec;

use super::{Part, Reader};

/// What `bytes` hold, read whole, and whether they end at rest.
fn read(bytes: &[u8]) -> (Vec<Part>, bool) {
    let mut reader = Reader::new();
    let mut parts = Vec::new();
    reader.read(bytes, &mut |part| parts.push(part));
    reader.finish(&mut |part| parts.push(part));
    (parts, reader.at_rest())
}

fn command(letter: u8) -> Part {
    Part::Command { letter, in_fill: false }
}

#[test]
fn key_letters_options_and_coordinates_are_told_apart() {
    let (parts, rest) = read(b"P[10,20]v[+5,0]T(S2)'Hi'W(I3)");
    assert!(rest);
    assert_eq!(
        parts,
        [
            command(b'P'),
            Part::Extent,
            command(b'V'),
            Part::Extent,
            command(b'T'),
            Part::Option { command: b'T', letter: b'S' },
            Part::Text { bytes: 2 },
            command(b'W'),
            Part::Option { command: b'W', letter: b'I' },
        ]
    );
}

#[test]
fn letters_inside_a_string_or_a_nested_option_are_not_commands() {
    let (parts, rest) = read(b"T'D(E)S'W(P1(M2))");
    assert!(rest);
    assert_eq!(
        parts,
        [command(b'T'), Part::Text { bytes: 5 }, command(b'W'), Part::Option { command: b'W', letter: b'P' }]
    );
}

#[test]
fn a_fill_body_holds_commands() {
    let (parts, rest) = read(b"F(V[1,1]D(E))");
    assert!(rest);
    assert_eq!(
        parts,
        [
            command(b'F'),
            Part::Command { letter: b'V', in_fill: true },
            Part::Extent,
            Part::Command { letter: b'D', in_fill: true },
            Part::Option { command: b'V', letter: b'E' },
        ]
    );
}

#[test]
fn macrograph_operations_are_read_before_the_lexer() {
    let (parts, rest) = read(b"@a@.@:BV[1,1]D(E)@;@1V[@C]");
    assert!(rest);
    assert_eq!(
        parts,
        [
            Part::Call(b'A'),
            Part::ClearMacrographs,
            Part::Definition(b'B'),
            Part::StrayAt(b'1'),
            command(b'V'),
            Part::Call(b'C'),
            Part::Extent,
        ]
    );
    // `@` in a string is text.
    assert_eq!(read(b"T'@A'").0, [command(b'T'), Part::Text { bytes: 2 }]);
}

#[test]
fn a_doubled_quote_is_one_byte_of_the_string() {
    assert_eq!(read(b"T'it''s'").0, [command(b'T'), Part::Text { bytes: 4 }]);
}

#[test]
fn what_is_left_open_is_not_at_rest() {
    for open in [&b"T'abc"[..], b"V[1,", b"W(I1", b"@", b"@:Avvv", b"F(V[1,1]", b"T(A0(L'a'"] {
        assert!(!read(open).1, "{open:?}");
    }
    for closed in [&b""[..], b"T'abc'", b"V[1,2]", b"W(I1)", b"@:Av@;", b"F(V[1,1])", b"W(I1(;"] {
        assert!(read(closed).1, "{closed:?}");
    }
}

#[test]
fn a_resynchronisation_closes_everything() {
    let (parts, rest) = read(b"W(I(;S");
    assert!(rest);
    assert_eq!(
        parts,
        [command(b'W'), Part::Option { command: b'W', letter: b'I' }, Part::Resynchronisation, command(b'S')]
    );
}

#[test]
fn pixel_vectors_are_digits_at_command_level_only() {
    let (parts, _) = read(b"V01W(I7)");
    assert_eq!(
        parts,
        [
            command(b'V'),
            Part::PixelVector,
            Part::PixelVector,
            command(b'W'),
            Part::Option { command: b'W', letter: b'I' }
        ]
    );
}

#[test]
fn a_cell_being_loaded_reads_hexadecimal() {
    // After L'a' the letters A to F are digits, not commands.
    let (parts, rest) = read(b"L'a'DE,FF");
    assert_eq!(parts, [command(b'L'), Part::Text { bytes: 1 }]);
    // What follows would still be read as digits.
    assert!(!rest);
}
