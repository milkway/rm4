//! A few runs of the binary that must work on every platform; the full
//! comparison with GNU m4 is `tests/oracle.rs`.

use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: &str) -> (String, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rm4"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
        out.status.code().unwrap(),
    )
}

#[test]
fn expands_standard_input() {
    let (out, err, status) = run(&[], "define(`hi', `Hello, $1!')hi(`world')\n");
    assert_eq!(
        (out.as_str(), err.as_str(), status),
        ("Hello, world!\n", "", 0)
    );
}

#[test]
fn defines_from_the_command_line() {
    let (out, _, status) = run(&["-D", "NAME=Ada", "-P"], "m4_len(NAME) define\n");
    assert_eq!((out.as_str(), status), ("3 define\n", 0));
}

#[test]
fn runs_a_command() {
    let (out, _, status) = run(&[], "esyscmd(`echo there')sysval\n");
    assert_eq!(status, 0);
    assert_eq!(out.split_whitespace().collect::<Vec<_>>(), ["there", "0"]);
}

#[test]
fn reports_a_missing_file() {
    let (_, err, status) = run(&["no-such-file.m4"], "");
    assert_eq!(status, 1);
    assert!(err.contains("no-such-file.m4"), "{err}");
}
