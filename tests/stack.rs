//! Nothing in the input may overflow the stack of an embedder: every kind
//! of nesting is bounded, and the bounds fit a thread of 1 MiB even in a
//! debug build.

use rm4::{MemoryHost, Options, Processor};

fn on_a_small_stack(source: String) -> (i32, String) {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let mut host = MemoryHost::default();
            let mut p = Processor::new(&mut host, &Options::default());
            p.process("stdin", source.as_bytes());
            let status = p.finish();
            (status, String::from_utf8_lossy(&host.stderr).into_owned())
        })
        .unwrap()
        .join()
        .expect("the run overflowed the stack")
}

#[test]
fn runaway_recursion_is_an_error() {
    let (status, err) = on_a_small_stack("define(`f', `f(f($1))')f(x)\n".into());
    assert_eq!(status, 1);
    assert!(err.contains("stack overflow"), "{err}");
}

#[test]
fn deep_nesting_in_the_source_is_an_error() {
    let source = format!("{}x{}\n", "len(".repeat(5_000), ")".repeat(5_000));
    let (status, err) = on_a_small_stack(source);
    assert_eq!(status, 1);
    assert!(err.contains("stack overflow"), "{err}");
}

#[test]
fn deep_parentheses_in_eval_are_bounded() {
    let source = format!("eval({}1{})\n", "(".repeat(100_000), ")".repeat(100_000));
    let (_, err) = on_a_small_stack(source);
    assert!(!err.is_empty());
}

#[test]
fn deep_groups_in_a_regex_are_bounded() {
    let source = format!(
        "regexp(`a', `{}a{}')\n",
        "\\(".repeat(100_000),
        "\\)".repeat(100_000)
    );
    let (_, err) = on_a_small_stack(source);
    assert!(!err.is_empty());
}

#[test]
fn a_long_loop_does_not_nest() {
    // 20 000 rounds of a tail call: the depth stays flat
    let source = "define(`n', `ifelse($1, 0, `done', `n(decr($1))')')n(20000)\n";
    let (status, err) = on_a_small_stack(source.into());
    assert_eq!((status, err.as_str()), (0, ""));
}
