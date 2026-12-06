//! `regis-render convert`: a VT340 picture converted to the 960 by 540
//! screen, with its report (DEC-7792 items 5 and 6).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A new folder for one test's files.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn convert(folder: &Path, input: &[u8]) -> Output {
    std::fs::write(folder.join("in.regis"), input).unwrap();
    Command::new(env!("CARGO_BIN_EXE_regis-render"))
        .arg("convert")
        .arg("--report")
        .arg(folder.join("report.txt"))
        .arg(folder.join("in.regis"))
        .arg(folder.join("out.regis"))
        .output()
        .unwrap()
}

#[test]
fn a_picture_is_converted_and_reported() {
    let folder = folder("convert-converted");
    let output = convert(&folder, b"\x1bPpS(I2)S(E)W(I1)P[0,0]F(V[800,0][800,479][0,479][0,0])\x1b\\");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let converted = std::fs::read(folder.join("out.regis")).unwrap();
    assert!(converted.starts_with(b"\x1bPpS(A[-27,0][825,479]);S(I2)"));
    let report = std::fs::read_to_string(folder.join("report.txt")).unwrap();
    assert!(report.contains("result: converted\n"), "{report}");
    assert!(report.contains("band colour: 2 (the last erase's background)\n"), "{report}");
    assert!(report.contains("band pixels not the band colour: 0\n"), "{report}");
    // The converted picture draws at 960 by 540.
    let image = folder.join("out.ppm");
    let drawn = Command::new(env!("CARGO_BIN_EXE_regis-render")).arg(folder.join("out.regis")).arg(&image).output();
    assert!(drawn.unwrap().status.success());
    assert!(std::fs::read(image).unwrap().starts_with(b"P6\n960 540\n"));
}

#[test]
fn a_refused_picture_writes_no_output_and_fails_with_its_reason() {
    let folder = folder("convert-refused");
    let output = convert(&folder, b"\x1bPpD(B1)V[1,1]D(E)\x1b\\");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("a numbered drawing (byte 3)"));
    assert!(!folder.join("out.regis").exists());
    let report = std::fs::read_to_string(folder.join("report.txt")).unwrap();
    assert_eq!(report.lines().nth(1), Some("result: refused: a numbered drawing (byte 3)"));
}
