//! A guard on every pixel the drawing routines write: each picture below
//! exercises one routine at many sizes and settings, and its pixels must
//! hash to what they hashed to when the guard was made. A change meant to
//! leave every pixel alone, such as one made for speed, must leave these
//! hashes alone; a change meant to move pixels updates them in the same
//! commit, which says why.
//!
//! The other tests check what the manual and the captures say, at the few
//! pixels they look at; a change of one pixel of a character three times
//! the stored size, or of one point of a curve, passed every one of them
//! (14 December 2026).

mod common;

use std::fmt::Write as _;

use common::draw;

/// The FNV-1a hash of the displayed page's colour-map addresses.
fn hash(commands: &str) -> u64 {
    const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01B3;
    let drawn = draw(commands);
    drawn
        .screen
        .displayed()
        .pixels()
        .iter()
        .fold(OFFSET_BASIS, |hash, &pixel| (hash ^ u64::from(pixel)).wrapping_mul(PRIME))
}

/// Characters at every standard size, then at unit and display cells
/// smaller, larger and not multiples of the stored 8 by 10 or 8 by 20.
fn text_sizes() -> String {
    let mut commands = String::from("W(I7)");
    for size in 0..=16 {
        let (x, y) = ((size % 6) * 160, (size / 6) * 180);
        write!(commands, "P[{x},{y}]T(S{size})'Ag'").unwrap();
    }
    for (index, (unit, display)) in [
        ((3, 4), (5, 6)),
        ((5, 7), (9, 12)),
        ((13, 29), (16, 30)),
        ((24, 30), (40, 50)),
        ((7, 41), (7, 41)),
        ((33, 11), (36, 20)),
    ]
    .into_iter()
    .enumerate()
    {
        let (x, y) = (index * 150, 480);
        write!(commands, "P[{x},{y}]T(U[{},{}],S[{},{}])'Mg'", unit.0, unit.1, display.0, display.1).unwrap();
    }
    commands
}

/// Characters slanted, tilted and written with replace and complement
/// writing, which also write the blank parts of a cell.
fn text_settings() -> String {
    let mut commands = String::from("W(I5)");
    for (index, options) in ["I-30", "I20", "D45", "D90", "D135,I-20", "D180", "D270,S3"].into_iter().enumerate() {
        let (x, y) = (60 + (index % 4) * 220, 120 + (index / 4) * 240);
        write!(commands, "P[{x},{y}]T(S2,{options})'Ab'").unwrap();
    }
    commands.push_str("W(R,I3)P[600,400]T(S3)'Rw'W(C)P[620,420]T(S4)'Cx'");
    commands
}

/// Open and closed interpolated curves, long and short, in both directions.
fn curves() -> String {
    let mut commands = String::from("W(I6)");
    for index in 0..6 {
        let (x, y) = (40 + index * 150, 60 + (index % 3) * 150);
        write!(commands, "P[{x},{y}]C(S)[+40,+90][+90,-30][+130,+120][+30,+200](E)").unwrap();
        write!(commands, "P[{},{}]C(B)[+60,+20][+20,+70][-50,+30](E)", x + 20, y + 260).unwrap();
    }
    commands.push_str("P[100,500]C(S)[300,20][700,520][940,30](E)");
    commands
}

/// Circles of many radii, arcs either way, and arcs about a given centre.
fn arcs() -> String {
    let mut commands = String::from("W(I4)");
    for radius in [0, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233] {
        write!(commands, "P[480,270]C[+{radius}]").unwrap();
    }
    for (index, degrees) in [17, 90, 135, -45, -200, 300].into_iter().enumerate() {
        let x = 80 + index * 150;
        write!(commands, "P[{x},80]C(A{degrees})[+50]P[{x},450]C(A{degrees}C)[+40,+20]").unwrap();
    }
    commands
}

/// Lines in every direction under every standard pattern, multipliers and
/// negative writing.
fn patterned_lines() -> String {
    let mut commands = String::new();
    for pattern in 0..=9 {
        let multiplier = 1 + pattern % 5;
        let negative = pattern % 2;
        let (x, y) = (50 + (pattern % 5) * 190, 130 + (pattern / 5) * 270);
        write!(commands, "W(I{},P{pattern}(M{multiplier}),N{negative})", 1 + pattern).unwrap();
        for (dx, dy) in [(90, 0), (90, -60), (0, -100), (-70, -100), (-90, 0), (-90, 70), (0, 110), (60, 110)] {
            write!(commands, "P[{x},{y}]V[{dx:+},{dy:+}]").unwrap();
        }
    }
    commands.push_str("W(P1,N0,P11001(M3))P[0,520]V[959,500]");
    commands
}

/// Polygons, filled circles, complement fills, shading to a line and with
/// a character, and a plane mask.
fn areas() -> String {
    [
        "W(I2)F(V[10,10][300,40][200,200][40,150])",
        "W(I3)P[450,140]F(C[+110])",
        "W(C)F(P[380,80]V[+300,0][0,+200][-300,0][0,-200])",
        "W(I6,S1)P[700,300]V[900,380][760,520]W(S0)",
        "W(I9,S[,250])P[100,320]V[300,450]W(S0)",
        "T(S1)W(I10,S'X')P[560,420]C[+60]W(S0)",
        "W(I5,F3)F(P[20,380]V[+150,+20][-40,+140])",
    ]
    .concat()
}

/// Areas filled with a shading character at several sizes, a loaded
/// character among them, in each writing style, partly off the screen.
fn tiled_fills() -> String {
    [
        "T(S1)W(I4,S'X')F(V[10,10][400,30][300,250][20,200])W(S0)",
        "T(S2)W(R,I5,S'M')F(P[450,20]V[+400,+40][-100,+220][-300,-60])W(S0,V)",
        "T(S3)W(C,S'#')P[600,300]F(C[+120])W(S0,V)",
        "T(S1)W(I7,N1,S'/')F(V[-50,350][300,330][250,600][-20,560])W(S0,N0)",
        "W(E,S'O')F(P[120,60]V[+200,0][0,+90][-200,0])W(S0,V)",
        "L(A1)\"c\"88,44,88,44,88,44,88,44,88,44;T(A1,S1)W(I8,S\"c\")F(V[350,380][700,420][650,530][380,520])W(S0)T(A0)",
        "T(S[13,27])W(I11,S'Z')F(V[700,250][950,260][940,330][710,345])W(S0)",
    ]
    .concat()
}

/// A picture's name, its commands, and the hash of its pixels.
type Case = (&'static str, fn() -> String, u64);

const CASES: [Case; 7] = [
    ("text sizes", text_sizes, 0x0853_BF93_BC3B_4F09),
    ("text settings", text_settings, 0x6E14_86A5_2D7D_EACE),
    ("curves", curves, 0x2CF2_4C6E_8D18_BBE5),
    ("arcs", arcs, 0xBC71_4D62_5322_A845),
    ("patterned lines", patterned_lines, 0x5EC3_980C_683D_09ED),
    ("areas", areas, 0xC9DC_F603_D879_432E),
    ("tiled fills", tiled_fills, 0x3645_577B_2EA1_9E97),
];

#[test]
fn every_routine_draws_the_pixels_it_drew_when_the_guard_was_made() {
    let found: Vec<(&str, u64, u64)> =
        CASES.iter().map(|(name, commands, kept)| (*name, hash(&commands()), *kept)).collect();
    for (name, now, _) in &found {
        println!("{name}: {now:#018X}");
    }
    let changed: Vec<&str> = found.iter().filter(|(_, now, kept)| now != kept).map(|(name, _, _)| *name).collect();
    assert!(changed.is_empty(), "pixels changed in: {changed:?}");
}

#[test]
fn every_picture_of_the_guard_draws_something() {
    for (name, commands, _) in CASES {
        let drawn = draw(&commands());
        assert!(drawn.inked() > 1000, "{name} draws {} pixels", drawn.inked());
    }
}
