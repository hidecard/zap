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

#[test]
fn data_fails_closed_in_untrusted_mode() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/data.zp");
    let workdir = std::env::temp_dir().join(format!("zepa-data-untrusted-{}", std::process::id()));
    std::fs::create_dir_all(&workdir).expect("could not create temp workdir");
    let output = Command::new(env!("CARGO_BIN_EXE_zepa"))
        .arg(&path)
        .current_dir(&workdir)
        .env("ZEPA_UNTRUSTED", "1")
        .output()
        .expect("could not start the Zepa CLI");
    let wrote_profile = workdir.join("profile.json").exists();
    let _ = std::fs::remove_dir_all(&workdir);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(1),
        "examples/data.zp must exit 1 in untrusted mode, got {}: {stderr}",
        output.status
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "",
        "examples/data.zp must not print anything in untrusted mode"
    );
    assert_eq!(
        stderr,
        "Zepa error: ProjectError: filesystem access is disabled in untrusted mode; \
         grant the capability in a trusted host policy\n"
    );
    assert!(
        !wrote_profile,
        "examples/data.zp must not write profile.json in untrusted mode"
    );
}
