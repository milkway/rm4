//! The session shown on the site's "Rust library" page.
use rm4::{MemoryHost, Options, Processor};

fn main() -> Result<(), String> {
    let out = rm4::expand_str("define(`hi', `Hello, $1!')hi(`world')")?;
    assert_eq!(out, "Hello, world!");

    let mut host = MemoryHost::default();
    host.files
        .insert("lib.m4".into(), b"define(`twice', `$1$1')".to_vec());

    let options = Options {
        program: "m4".into(),
        call_limit: 1_000_000,
        ..Options::default()
    };
    let mut m4 = Processor::new(&mut host, &options);
    m4.define("NAME", "Ada");
    m4.process_file("lib.m4")?;
    m4.process("page", b"twice(NAME)\n");
    let status = m4.finish();

    assert_eq!(status, 0);
    assert_eq!(host.stdout, b"AdaAda\n");
    println!("{}", String::from_utf8_lossy(&host.stdout));
    Ok(())
}
