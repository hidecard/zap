use std::path::Path;
use std::process::Command;

fn assert_example(name: &str, expected: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(name);
    let output = Command::new(env!("CARGO_BIN_EXE_zepa"))
        .arg(&path)
        .output()
        .expect("could not start the Zepa CLI");
    assert!(
        output.status.success(),
        "examples/{name} exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        expected,
        "unexpected stdout from examples/{name}"
    );
}

#[test]
fn hello() {
    assert_example("hello.zp", "Hello, Zepa\nweb\nai\niot\n");
}

#[test]
fn native_hello() {
    assert_example(
        "native_hello.zp",
        "Hello from standalone Zepa\nWeb AI\n14\nNative runtime works\n",
    );
}
