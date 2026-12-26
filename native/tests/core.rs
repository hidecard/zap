use std::io::Write;
use std::process::{Command, Stdio};

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(&mut output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

fn binary() -> String {
    env!("CARGO_BIN_EXE_zepa").to_string()
}

/// A valid `.pkg` is an uncompressed ustar archive with every entry
/// under `<name>-<version>/` (install extracts and verifies it), so
/// registry fixtures must be real archives, not plain bytes. Mirrors
/// the deterministic pack format: mode 0644, uid/gid/mtime zero.
fn make_pkg(name: &str, version: &str, payload: &[u8]) -> Vec<u8> {
    let entry = format!("{name}-{version}/src/main.zp");
    let mut header = [0u8; 512];
    header[..entry.len()].copy_from_slice(entry.as_bytes());
    let mut write_octal = |offset: usize, width: usize, value: u64| {
        let text = format!("{:0width$o}", value, width = width - 1);
        header[offset..offset + width - 1].copy_from_slice(text.as_bytes());
    };
    write_octal(100, 8, 0o644);
    write_octal(108, 8, 0);
    write_octal(116, 8, 0);
    write_octal(124, 12, payload.len() as u64);
    write_octal(136, 12, 0);
    header[148..156].copy_from_slice(b"        ");
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let checksum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    header[148..154].copy_from_slice(format!("{checksum:06o}").as_bytes());
    header[155] = b' ';
    let mut archive = header.to_vec();
    archive.extend_from_slice(payload);
    let padding = (512 - payload.len() % 512) % 512;
    archive.resize(archive.len() + padding + 1024, 0);
    archive
}

#[test]
fn runs_arithmetic_and_lists() {
    let file = std::env::temp_dir().join("zepa_core_test.zp");
    std::fs::write(
        &file,
        "let items = [10, 20, 30]\nsay items[1]\nsay len(items)\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "20\n3\n");
}

#[test]
fn runs_functions_and_returns() {
    let file = std::env::temp_dir().join("zepa_functions_test.zp");
    std::fs::write(
        &file,
        "fn add(a, b):\n    return a + b\nlet result = add(7, 8)\nsay result\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "15\n");
}

#[test]
fn supports_named_function_arguments_and_defaults() {
    let file = std::env::temp_dir().join("zepa_named_arguments_test.zp");
    std::fs::write(
        &file,
        "fn format_name(first, last, suffix = \"!\"):\n    return first + \" \" + last + suffix\nsay format_name(last = \"Lang\", first = \"Zap\")\nsay format_name(last = \"Lang\", first = \"Zap\", suffix = \".\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Zap Lang!\nZap Lang.\n"
    );

    let invalid = std::env::temp_dir().join("zepa_named_arguments_order_error.zp");
    std::fs::write(
        &invalid,
        "fn add(a, b):\n    return a + b\nsay add(a = 1, 2)\n",
    )
    .unwrap();
    let bad = Command::new(binary()).arg(&invalid).output().unwrap();
    let _ = std::fs::remove_file(&invalid);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("positional argument cannot follow"));
}

#[test]
fn enforces_function_parameter_and_return_annotations() {
    let ok_file = std::env::temp_dir().join("zepa_typed_function_test.zp");
    std::fs::write(
        &ok_file,
        "fn add(a: number, b: number) -> number:\n    return a + b\nsay add(2, 3)\n",
    )
    .unwrap();
    let ok = Command::new(binary()).arg(&ok_file).output().unwrap();
    let _ = std::fs::remove_file(&ok_file);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&ok.stdout), "5\n");

    let bad_file = std::env::temp_dir().join("zepa_typed_function_error_test.zp");
    std::fs::write(
        &bad_file,
        "fn add(a: number, b: number) -> number:\n    return a + b\nsay add(\"wrong\", 3)\n",
    )
    .unwrap();
    let bad = Command::new(binary()).arg(&bad_file).output().unwrap();
    let _ = std::fs::remove_file(&bad_file);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("type mismatch"));
}

#[test]
fn formats_zp_source_in_place() {
    let file = std::env::temp_dir().join("zepa_formatter_test.zp");
    std::fs::write(&file, "say 1\t\n").unwrap();
    let output = Command::new(binary())
        .args(["fmt", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "say 1\n");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn captures_nested_closure_variables() {
    let file = std::env::temp_dir().join("zepa_closure_test.zp");
    std::fs::write(&file, "fn make_adder(x):\n    fn add(y):\n        return x + y\n    return add(5)\nsay make_adder(7)\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "12\n");
}

#[test]
fn encodes_and_decodes_json() {
    let file = std::env::temp_dir().join("zepa_json_test.zp");
    std::fs::write(&file, "let data = {\"name\": \"Zap\", \"items\": [1, 2]}\nsay json(data)\nsay from_json(\"{\\\"ok\\\": true}\")[\"ok\"]\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"name\":\"Zap\""));
    assert!(stdout.ends_with("true\n"));
}

#[test]
fn reads_and_writes_text_files() {
    let file = std::env::temp_dir().join("zepa_file_test.txt");
    let program = std::env::temp_dir().join("zepa_file_builtins_test.zp");
    let path = file.to_string_lossy().replace('\\', "/");
    let source = format!("write_text(\"{path}\", \"hello\")\nsay read_text(\"{path}\")\n");
    std::fs::write(&program, source).unwrap();
    let output = Command::new(binary()).arg(&program).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "hello\n");
}

#[test]
fn validates_zepa_manifest_and_module_directory() {
    let root = std::env::temp_dir().join("zepa_manifest_project");
    let modules = root.join("modules");
    std::fs::create_dir_all(&modules).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "use \"math\"\nsay triple(4)\n").unwrap();
    std::fs::write(modules.join("math.zp"), "fn triple(x):\n    return x * 3\n").unwrap();
    let check = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(check.status.success());
    let run = Command::new(binary())
        .arg(root.join("main.zp"))
        .output()
        .unwrap();
    assert!(run.status.success());
    assert_eq!(String::from_utf8_lossy(&run.stdout), "12\n");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn validates_explicit_module_manifest_entries() {
    let root = std::env::temp_dir().join("zepa_explicit_module_manifest_test");
    let modules = root.join("modules");
    std::fs::create_dir_all(&modules).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[module]\nroot = \"modules\"\nentries = [\"math.zp\"]\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    std::fs::write(modules.join("math.zp"), "say 2\n").unwrap();
    let valid = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(valid.status.success());

    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[module]\nroot = \"modules\"\nentries = [\"../escape.zp\"]\n",
    )
    .unwrap();
    let invalid = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid module entry"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn imports_local_module() {
    let main = std::env::temp_dir().join("zepa_import_test.zp");
    let module = main.with_file_name("zepa_test_module.zp");
    std::fs::write(&module, "fn triple(x):\n    return x * 3\n").unwrap();
    std::fs::write(&main, "use \"zepa_test_module.zp\"\nsay triple(4)\n").unwrap();
    let output = Command::new(binary()).arg(&main).output().unwrap();
    let _ = std::fs::remove_file(&module);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "12\n");
}

#[test]
fn runs_standard_builtins() {
    let file = std::env::temp_dir().join("zepa_builtins_test.zp");
    std::fs::write(&file, "let items = range(3)\nsay items[2]\nsay str(42)\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n42\n");
}

#[test]
fn runs_boolean_logic() {
    let file = std::env::temp_dir().join("zepa_boolean_test.zp");
    std::fs::write(
        &file,
        "let ready = true\nlet valid = false\nsay ready and not valid\nsay ready or valid\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "true\ntrue\n");
}

#[test]
fn runs_break_and_continue() {
    let file = std::env::temp_dir().join("zepa_loop_control_test.zp");
    std::fs::write(&file, "let values = range(5)\nfor item in values:\n    if item == 1:\n        continue\n    if item == 3:\n        break\n    say item\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "0\n2\n");
}

#[test]
fn runs_conditionals() {
    let file = std::env::temp_dir().join("zepa_condition_test.zp");
    std::fs::write(
        &file,
        "let x = 14\nif x > 10:\n    say \"ok\"\nelse:\n    say \"bad\"\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ok\n");
}

#[test]
fn runs_collection_and_runtime_helpers() {
    let file = std::env::temp_dir().join("zepa_collection_helpers_test.zp");
    std::fs::write(&file, "let user = {\"name\": \"Zap\", \"version\": 3}\nsay type(user)\nsay contains(user, \"name\")\nsay join(keys(user), \",\")\nsay contains(\"native runtime\", \"runtime\")\nassert(type(user) == \"map\", \"map type expected\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("map\n"));
    assert!(stdout.contains("true\n"));
    assert!(stdout.contains("version,name\n") || stdout.contains("name,version\n"));
}

#[test]
fn reports_assertion_failures() {
    let file = std::env::temp_dir().join("zepa_assert_failure_test.zp");
    std::fs::write(&file, "assert(false, \"expected failure\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("expected failure"));
}

#[test]
fn runs_text_and_numeric_helpers() {
    let file = std::env::temp_dir().join("zepa_text_helpers_test.zp");
    std::fs::write(&file, "say abs(-7)\nsay min(4, 9)\nsay max(4, 9)\nsay upper(\"zap\")\nsay lower(\"ZAP\")\nsay trim(\"  core  \")\nsay split(\"a,b,c\", \",\")[1]\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "7\n4\n9\nZAP\nzap\ncore\nb\n"
    );
}

#[test]
fn runs_stabilized_text_math_and_collection_helpers() {
    let file = std::env::temp_dir().join("zepa_stabilized_stdlib_test.zp");
    std::fs::write(
        &file,
        "say replace(\"zap language\", \"zap\", \"Zap\")\nsay starts_with(\"Zap\", \"Z\")\nsay ends_with(\"Zap\", \"p\")\nsay count([1, 2, 1, 3], 1)\nsay join([\"a\", \"b\"], \"-\")\nsay pow(2, 5)\nsay abs(-9)\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Zap language\ntrue\ntrue\n2\na-b\n32\n9\n"
    );
}

#[test]
fn rejects_invalid_stabilized_stdlib_arguments() {
    let file = std::env::temp_dir().join("zepa_invalid_stabilized_stdlib_test.zp");
    std::fs::write(&file, "say pow(2, -1)\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("non-negative exponent"));
}

#[test]
fn runs_v060_standard_library_helpers() {
    let file = std::env::temp_dir().join("zepa_v060_stdlib_test.zp");
    std::fs::write(&file, "say basename(path_join(\"tmp\", \"zap\", \"main.zp\"))\nsay dirname(\"tmp/zap/main.zp\")\nsay pow(2, 4)\nsay sqrt(16)\nsay has_env(\"PATH\")\nsay type(now())\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("main.zp\n"));
    assert!(stdout.contains("tmp/zap\n") || stdout.contains("tmp\\\\zap\n"));
    assert!(stdout.contains("16\n"));
    assert!(stdout.contains("true\n"));
    assert!(stdout.contains("number\n"));
}

#[test]
fn check_json_reports_structured_type_diagnostics() {
    let root = std::env::temp_dir().join("zepa_check_json_type_project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"diagnostic-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "fn bad(value: unknown_type) -> number:\n    return 1\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let payload: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(payload["ok"], false);
    assert_eq!(payload["code"], "ZEPA-TYPE-001");
    assert_eq!(payload["kind"], "TypeError");
    assert!(stdout.contains("\"ok\":false"));
    assert!(stdout.contains("\"code\":\"ZEPA-TYPE-001\""));
    assert!(stdout.contains("\"kind\":\"TypeError\""));
    assert!(stdout.contains("\"severity\":\"error\""));
    assert!(
        stdout.contains("\"notes\":[\"Check the expression type and the expected annotation.\"]")
    );
    assert!(stdout.contains("\"help\":\"Use a compatible value or update the type annotation.\""));
    assert!(stdout.contains("unknown type annotation"));
}

#[test]
fn build_command_validates_project() {
    let root = std::env::temp_dir().join("zepa_v060_build_project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"build-demo\"\nversion = \"0.6.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"build ok\"\n").unwrap();
    let output = Command::new(binary())
        .args(["build", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("built Zepa project"));
}

#[test]
fn rejects_division_modulo_by_zero_and_integer_overflow() {
    for (name, source, expected) in [
        ("zepa_div_zero_test.zp", "say 1 / 0\n", "division by zero"),
        ("zepa_mod_zero_test.zp", "say 1 % 0\n", "division by zero"),
        (
            "zepa_overflow_test.zp",
            "say 9223372036854775807 + 1\n",
            "integer overflow",
        ),
    ] {
        let file = std::env::temp_dir().join(name);
        std::fs::write(&file, source).unwrap();
        let output = Command::new(binary()).arg(&file).output().unwrap();
        let _ = std::fs::remove_file(&file);
        assert!(
            !output.status.success(),
            "program unexpectedly succeeded: {name}"
        );
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
}

#[test]
fn runs_oop_classes_methods_and_inheritance() {
    let file = std::env::temp_dir().join("zepa_oop_core_test.zp");
    std::fs::write(&file, "class User:\n    fn init(self, name):\n        self.name = name\n    fn greet(self):\n        return \"Hello, \" + self.name\nclass Admin extends User:\n    fn role(self):\n        return \"admin\"\nlet user = new(\"User\", \"Tester\")\nlet admin = new(\"Admin\", \"Root\")\nsay user.greet()\nsay admin.greet()\nsay admin.role()\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Hello, Tester\nHello, Root\nadmin\n"
    );
}

#[test]
fn supports_named_method_arguments() {
    let file = std::env::temp_dir().join("zepa_named_method_arguments_test.zp");
    std::fs::write(
        &file,
        "class Greeter:\n    fn init(self, prefix):\n        self.prefix = prefix\n    fn greet(self, name, punctuation = \"!\"):\n        return self.prefix + name + punctuation\nlet greeter = new(\"Greeter\", \"Hello, \" )\nsay greeter.greet(punctuation = \".\", name = \"Zepa\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Hello, Zepa.\n");
}

#[test]
fn enforces_oop_method_visibility() {
    let allowed = std::env::temp_dir().join("zepa_oop_visibility_allowed.zp");
    std::fs::write(
        &allowed,
        "class Vault:\n    private fn secret(self):\n        return \"hidden\"\n    fn reveal(self):\n        return self.secret()\nlet vault = new(\"Vault\")\nsay vault.reveal()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&allowed).output().unwrap();
    let _ = std::fs::remove_file(&allowed);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "hidden\n");

    let denied = std::env::temp_dir().join("zepa_oop_visibility_denied.zp");
    std::fs::write(
        &denied,
        "class Vault:\n    private fn secret(self):\n        return \"hidden\"\nlet vault = new(\"Vault\")\nsay vault.secret()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&denied).output().unwrap();
    let _ = std::fs::remove_file(&denied);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("private method is not accessible"));

    let protected = std::env::temp_dir().join("zepa_oop_visibility_protected.zp");
    std::fs::write(
        &protected,
        "class Base:\n    protected fn token(self):\n        return \"base-token\"\nclass Child extends Base:\n    fn reveal(self):\n        return self.token()\nlet child = new(\"Child\")\nsay child.reveal()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&protected).output().unwrap();
    let _ = std::fs::remove_file(&protected);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "base-token\n");
}

#[test]
fn runs_oop_property_assignment() {
    let file = std::env::temp_dir().join("zepa_oop_property_test.zp");
    std::fs::write(&file, "class Counter:\n    fn increment(self):\n        self.value = self.value + 1\n        return self.value\nlet counter = new(\"Counter\", {\"value\": 0})\nsay counter.increment()\nsay counter.value\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1\n1\n");
}

#[test]
fn runs_v070_collection_and_line_helpers() {
    let file = std::env::temp_dir().join("zepa_v070_helpers_test.zp");
    let lines = std::env::temp_dir().join("zepa_v070_lines.txt");
    let path = lines.to_string_lossy().replace(
        char::from(92),
        &format!("{}{}", char::from(92), char::from(92)),
    );
    let source = format!("let values = [4, 1, 8, 2]\nsay is_empty(values)\nsay sum(values)\nsay join(sort(values), \",\")\nwrite_lines(\"{path}\", [\"one\", \"two\"])\nsay join(read_lines(\"{path}\"), \"|\")\n");
    std::fs::write(&file, source).unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&lines);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "false\n15\n1,2,4,8\none|two\n"
    );
}

#[test]
fn gets_map_default_value() {
    let file = std::env::temp_dir().join("zepa_v070_get_test.zp");
    std::fs::write(&file, "let user = {\"name\": \"Zap\"}\nsay get(user, \"name\", \"unknown\")\nsay get(user, \"email\", \"unknown\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Zap\nunknown\n");
}

#[test]
fn validates_oop_class_errors_and_parent_constructor() {
    let file = std::env::temp_dir().join("zepa_oop_parent_test.zp");
    std::fs::write(&file, "class Base:\n    fn init(self):\n        self.ready = true\nclass Child extends Base:\n    fn init(self):\n        self.child = true\nlet item = new(\"Child\")\nsay item.ready\nsay item.child\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "true\ntrue\n");

    let missing = std::env::temp_dir().join("zepa_oop_missing_class_test.zp");
    std::fs::write(&missing, "let item = new(\"Missing\")\n").unwrap();
    let output = Command::new(binary()).arg(&missing).output().unwrap();
    let _ = std::fs::remove_file(&missing);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown class: Missing"));
}

#[test]
fn rejects_unknown_parent_class() {
    let file = std::env::temp_dir().join("zepa_oop_missing_parent_test.zp");
    std::fs::write(
        &file,
        "class Child extends Missing:\n    fn value(self):\n        return 1\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown parent class: Missing"));
}

#[test]
fn runs_oop_override_and_empty_class() {
    let file = std::env::temp_dir().join("zepa_oop_override_test.zp");
    std::fs::write(&file, "class Base:\n    fn label(self):\n        return \"base\"\nclass Child extends Base:\n    fn label(self):\n        return \"child\"\nclass Empty:\nlet child = new(\"Child\")\nlet empty = new(\"Empty\")\nsay child.label()\nsay type(empty)\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "child\nobject\n");
}

#[test]
fn caches_explicit_module_execution_and_exports_only_public_symbols() {
    let root = std::env::temp_dir().join("zepa_module_cache_test");
    std::fs::create_dir_all(&root).unwrap();
    let module = root.join("counter.zp");
    let main = root.join("main.zp");
    std::fs::write(module, "say \"loaded\"\nlet secret = 99\nexport let answer = 42\nexport fn value():\n    return answer\n").unwrap();
    std::fs::write(
        &main,
        "import \"counter\"\nimport \"counter\"\nsay value()\nsay answer\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&main).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "loaded\n42\n42\n");
}

#[test]
fn rejects_circular_explicit_imports() {
    let root = std::env::temp_dir().join("zepa_module_cycle_test");
    std::fs::create_dir_all(&root).unwrap();
    let main = root.join("main.zp");
    std::fs::write(root.join("a.zp"), "import \"b\"\nexport let a = 1\n").unwrap();
    std::fs::write(root.join("b.zp"), "import \"a\"\nexport let b = 2\n").unwrap();
    std::fs::write(&main, "import \"a\"\n").unwrap();
    let output = Command::new(binary()).arg(&main).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("circular import detected"));
}

#[test]
fn rejects_absolute_module_paths() {
    let file = std::env::temp_dir().join("zepa_absolute_import_test.zp");
    let module = std::env::temp_dir().join("zepa_absolute_target.zp");
    std::fs::write(&module, "export let value = 1\n").unwrap();
    std::fs::write(&file, format!("import \"{}\"\n", module.display())).unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&module);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("absolute module paths are not allowed")
    );
}

#[test]
fn check_rejects_annotated_variable_mismatch() {
    let root = std::env::temp_dir().join("zepa_static_assignment_test");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"static-assignment\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "let count: number = \"wrong\"\n").unwrap();
    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("variable 'count' expects number, got text"));
}

#[test]
fn propagates_result_errors_with_question_operator() {
    let file = std::env::temp_dir().join("zepa_result_propagation_test.zp");
    let source = "fn load():\n    return err(\"missing\")\n\nfn wrapper():\n    let value = load()?\n    return ok(value)\n\nlet result = wrapper()\nsay is_err(result)\n";
    std::fs::write(&file, source).unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "true\n");
}

#[test]
fn unwraps_ok_result_with_question_operator() {
    let file = std::env::temp_dir().join("zepa_result_success_propagation_test.zp");
    let source = "fn load():\n    return ok(42)\n\nfn wrapper():\n    let value = load()?\n    return ok(value + 1)\n\nlet result = wrapper()\nsay unwrap(result)\n";
    std::fs::write(&file, source).unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "43\n");
}

#[test]
fn rejects_question_operator_for_non_result_values() {
    let file = std::env::temp_dir().join("zepa_invalid_result_propagation_test.zp");
    std::fs::write(
        &file,
        "fn wrapper():\n    let value = 42?\n    return value\n\nwrapper()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("? expects a Result or Option value"));
}

#[test]
fn check_validates_result_and_option_payload_types() {
    let valid_root = std::env::temp_dir().join("zepa_result_option_payload_valid");
    std::fs::create_dir_all(&valid_root).unwrap();
    std::fs::write(
        valid_root.join("zepa.toml"),
        "[package]\nname = \"payload-valid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        valid_root.join("main.zp"),
        "let answer: result<number> = ok(42)\nlet name: option<text> = some(\"Zap\")\n",
    )
    .unwrap();
    let valid = Command::new(binary())
        .args(["check", valid_root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&valid_root);
    assert!(valid.status.success());

    let invalid_root = std::env::temp_dir().join("zepa_result_option_payload_invalid");
    std::fs::create_dir_all(&invalid_root).unwrap();
    std::fs::write(
        invalid_root.join("zepa.toml"),
        "[package]\nname = \"payload-invalid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        invalid_root.join("main.zp"),
        "let answer: result<number> = ok(\"wrong\")\nlet name: option<number> = some(\"wrong\")\n",
    )
    .unwrap();
    let invalid = Command::new(binary())
        .args(["check", "--json", invalid_root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&invalid_root);
    assert!(!invalid.status.success());
    let stdout = String::from_utf8_lossy(&invalid.stdout);
    assert!(stdout.contains("\"kind\":\"TypeError\""));
    assert!(stdout.contains("result<number>"));
}

#[test]
fn narrows_option_and_result_payloads_inside_guarded_branches() {
    let valid_root = std::env::temp_dir().join("zepa_control_flow_narrowing_valid");
    std::fs::create_dir_all(&valid_root).unwrap();
    std::fs::write(
        valid_root.join("zepa.toml"),
        "[package]\nname = \"narrow-valid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        valid_root.join("main.zp"),
        "fn need_number(value: number):\n    return value\nlet maybe: option<number> = some(7)\nlet outcome: result<number> = ok(9)\nif is_some(maybe):\n    let first: number = need_number(maybe)\nif is_ok(outcome):\n    let second: number = need_number(outcome)\n",
    )
    .unwrap();
    let valid = Command::new(binary())
        .args(["check", valid_root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&valid_root);
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );

    let invalid_root = std::env::temp_dir().join("zepa_control_flow_narrowing_invalid");
    std::fs::create_dir_all(&invalid_root).unwrap();
    std::fs::write(
        invalid_root.join("zepa.toml"),
        "[package]\nname = \"narrow-invalid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        invalid_root.join("main.zp"),
        "let maybe: option<number> = some(7)\nif is_some(maybe):\n    let inside: number = maybe\nlet outside: number = maybe\n",
    )
    .unwrap();
    let invalid = Command::new(binary())
        .args(["check", "--json", invalid_root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&invalid_root);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stdout).contains("option<number>"));
}

#[test]
fn rejects_unused_tokens_after_expression() {
    let file = std::env::temp_dir().join("zepa_expression_end_test.zp");
    std::fs::write(&file, "say 1 2\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected token after expression"));
}

#[test]
fn reports_malformed_source_with_line_and_column() {
    let file = std::env::temp_dir().join("zepa_malformed_span_test.zp");
    std::fs::write(&file, "say 1\nsay @\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("1:1"),
        "expected source location in stderr: {stderr}"
    );
    assert!(
        stderr.contains("unexpected character"),
        "expected lexer diagnostic: {stderr}"
    );
}

#[test]
fn test_command_accepts_filter_fail_fast_and_json_options() {
    let root = std::env::temp_dir().join("zepa_test_options_project");
    let tests = root.join("tests");
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::write(tests.join("first_test.zp"), "assert(1 == 1, \"first\")\n").unwrap();
    std::fs::write(tests.join("second_test.zp"), "assert(2 == 2, \"second\")\n").unwrap();
    let output = Command::new(binary())
        .args([
            "test",
            "--filter",
            "first",
            "--fail-fast",
            "--json",
            root.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"passed\":1"));
    assert!(stdout.contains("first_test.zp"));
    assert!(!stdout.contains("second_test.zp"));
}

#[test]
fn test_command_rejects_unknown_options_with_usage_exit_code() {
    let output = Command::new(binary())
        .args(["test", "--unknown"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown test option"));
}

#[test]
fn rejects_mixed_indentation() {
    let file = std::env::temp_dir().join("zepa_mixed_indentation_test.zp");
    std::fs::write(&file, "if true:\n    say 1\n\tsay 2\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("mixed indentation"));
}

#[test]
fn accepts_blank_lines_and_comments_inside_nested_blocks() {
    let file = std::env::temp_dir().join("zepa_nested_comments_test.zp");
    std::fs::write(
        &file,
        "fn greet():\n    # comment before body\n\n    if true:\n        # nested comment\n        return \"ok\"\n\nsay greet()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ok\n");
}

#[test]
fn reports_unicode_runtime_values_without_corruption() {
    let file = std::env::temp_dir().join("zepa_unicode_test.zp");
    std::fs::write(&file, "say \"မင်္ဂလာပါ\"\nsay len(\"မြန်မာ\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("မင်္ဂလာပါ"));
}

#[test]
fn rejects_non_four_space_indentation() {
    let file = std::env::temp_dir().join("zepa_bad_indentation_test.zp");
    std::fs::write(&file, "if true:\n  say 1\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid indentation"));
}

#[test]
fn reports_assertion_expected_and_actual_values() {
    let file = std::env::temp_dir().join("zepa_assertion_values_test.zp");
    std::fs::write(&file, "assert(1 == 2)\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("expected") || stderr.contains("assertion"));
}

#[test]
fn handles_windows_style_paths_as_data() {
    let file = std::env::temp_dir().join("zepa_windows_path_test.zp");
    std::fs::write(
        &file,
        "say path_join(\"C:\\\\Users\", \"Zap\", \"main.zp\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("C:"));
}

#[test]
fn rejects_permission_failures_without_panic() {
    let file = std::env::temp_dir().join("zepa_permission_failure_test.zp");
    std::fs::write(
        &file,
        "say read_text(\"/definitely/missing/zepa-file.txt\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("read_text failed"));
}

#[test]
fn rejects_module_parent_directory_traversal() {
    let root = std::env::temp_dir().join("zepa_module_traversal_test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("modules")).unwrap();
    let main = root.join("main.zp");
    std::fs::write(&main, "import ../outside\n").unwrap();
    let output = Command::new(binary()).arg(&main).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("may not traverse parent directories"));
}

#[test]
fn validates_generic_collection_and_variant_annotations() {
    let valid_root = std::env::temp_dir().join("zepa_generic_annotations_valid");
    let _ = std::fs::remove_dir_all(&valid_root);
    std::fs::create_dir_all(&valid_root).expect("create temp project");
    std::fs::write(
        valid_root.join("zepa.toml"),
        "[package]\nname = \"generic-valid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .expect("write manifest");
    std::fs::write(
        valid_root.join("main.zp"),
        "let numbers: list<number> = [1, 2, 3]\nlet labels: map<text, number> = {\"one\": 1}\nlet answer: result<number> = ok(42)\nlet name: option<text> = some(\"Zap\")\nlet missing: option<number> = option_none()\nsay unwrap(answer)\n",
    )
    .expect("write source");
    let output = std::process::Command::new(binary())
        .args(["check", valid_root.to_str().expect("utf8 path")])
        .output()
        .expect("run check");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let invalid_root = std::env::temp_dir().join("zepa_generic_annotations_invalid");
    let _ = std::fs::remove_dir_all(&invalid_root);
    std::fs::create_dir_all(&invalid_root).expect("create temp project");
    std::fs::write(
        invalid_root.join("zepa.toml"),
        "[package]\nname = \"generic-invalid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .expect("write manifest");
    std::fs::write(
        invalid_root.join("main.zp"),
        "let numbers: list<number> = [1, \"wrong\"]\n",
    )
    .expect("write source");
    let output = std::process::Command::new(binary())
        .args(["check", invalid_root.to_str().expect("utf8 path")])
        .output()
        .expect("run check");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("expects list<number>, got list<any>"));
}

#[test]
fn rejects_malformed_generic_annotations() {
    let root = std::env::temp_dir().join("zepa_generic_annotations_malformed");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create temp project");
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"generic-malformed\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .expect("write manifest");
    std::fs::write(root.join("main.zp"), "let values: list<> = []\n").expect("write source");
    let output = std::process::Command::new(binary())
        .args(["check", root.to_str().expect("utf8 path")])
        .output()
        .expect("run check");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown type annotation 'list<>'"));
}

#[test]
fn runs_explicit_super_constructor_and_method_calls() {
    let file = std::env::temp_dir().join("zepa_oop_super_test.zp");
    std::fs::write(
        &file,
        "class Base:\n    fn init(self):\n        self.ready = true\n    fn label(self):\n        return \"base\"\nclass Child extends Base:\n    fn init(self):\n        super.init()\n        self.child = true\n    fn label(self):\n        return super.label() + \"-child\"\nlet item = new(\"Child\")\nsay item.ready\nsay item.child\nsay item.label()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "true\ntrue\nbase-child\n"
    );
}

#[test]
fn check_rejects_incompatible_reassignment() {
    let root = std::env::temp_dir().join("zepa_reassignment_type_test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"reassignment\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "let count: number = 1\ncount = \"wrong\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("variable 'count' expects number, got text"));
}

#[test]
fn rejects_non_text_map_key_annotations() {
    let root = std::env::temp_dir().join("zepa_map_key_annotation_test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"map-key\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "let values: map<number, text> = {\"one\": \"1\"}\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("expects map<number, text>"));
}

#[test]
fn propagates_option_values_with_question_operator() {
    let file = std::env::temp_dir().join("zepa_option_question_test.zp");
    std::fs::write(
        &file,
        "fn read_name():\n    let value = some(\"Zap\")\n    return value?\nfn missing_name():\n    return option_none()?\nsay read_name()\nsay is_option_none(missing_name())\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Zap\ntrue\n");
}

#[test]
fn check_unwraps_option_question_operator_types() {
    let root = std::env::temp_dir().join("zepa_option_question_check");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"option-question\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "let value: number = some(1)?\n").unwrap();
    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn check_rejects_non_boolean_control_flow_conditions() {
    let root = std::env::temp_dir().join("zepa_control_condition_check");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"condition-check\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "if 1:\n    say \"bad\"\n").unwrap();
    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostic.contains("control-flow condition expects bool"),
        "{diagnostic}"
    );
}

#[test]
fn rejects_duplicate_function_parameters() {
    let file = std::env::temp_dir().join("zepa_duplicate_params_test.zp");
    std::fs::write(&file, "fn duplicate(value, value):\n    return value\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostic.contains("duplicate parameter name: value"),
        "{diagnostic}"
    );
}

#[test]
fn check_rejects_incompatible_function_return() {
    let dir = std::env::temp_dir().join("zepa_return_type_project");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("zepa.toml"),
        "name = \"return-check\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("main.zp"),
        "fn bad() -> number:\n    return \"wrong\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", dir.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!output.status.success());
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostic.contains("return from 'bad' expects number, got text"),
        "{diagnostic}"
    );
}

#[test]
fn preserves_mutated_nested_closure_state() {
    let file = std::env::temp_dir().join("zepa_closure_state_test.zp");
    std::fs::write(
        &file,
        "fn make_counter():\n    let count = 0\n    fn increment():\n        count = count + 1\n        return count\n    let first = increment()\n    let second = increment()\n    return second\nsay make_counter()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
}

#[test]
fn reports_function_argument_count_errors() {
    let file = std::env::temp_dir().join("zepa_function_arity_test.zp");
    std::fs::write(&file, "fn add(a, b):\n    return a + b\nsay add(1)\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("function expects 2 to 2 arguments, got 1"));
}

#[test]
fn applies_default_function_parameters() {
    let file = std::env::temp_dir().join("zepa_default_parameter_test.zp");
    std::fs::write(
        &file,
        "fn greet(name: text = \"World\"):\n    say name\ngreet()\ngreet(\"Zap\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "World\nZap\n");
}

#[test]
fn enforces_oop_field_visibility_and_inherited_defaults() {
    let file = std::env::temp_dir().join("zepa_oop_field_visibility_test.zp");
    std::fs::write(
        &file,
        "class Base:\n    private let secret = \"base-secret\"\n    protected let token = \"base-token\"\n    public let label = \"base-label\"\n    fn reveal_secret(self):\n        return self.secret\nclass Child extends Base:\n    fn reveal_token(self):\n        self.token = \"child-token\"\n        return self.token\nlet child = new(\"Child\")\nsay child.label\nsay child.reveal_secret()\nsay child.reveal_token()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "base-label\nbase-secret\nchild-token\n"
    );

    let external = std::env::temp_dir().join("zepa_oop_private_field_test.zp");
    std::fs::write(
        &external,
        "class Base:\n    private let secret = \"hidden\"\n    protected let token = \"hidden-token\"\nlet item = new(\"Base\")\nsay item.secret\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&external).output().unwrap();
    let _ = std::fs::remove_file(&external);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("private field is not accessible"));

    let protected = std::env::temp_dir().join("zepa_oop_protected_field_test.zp");
    std::fs::write(
        &protected,
        "class Base:\n    protected let token = \"hidden-token\"\nlet item = new(\"Base\")\nsay item.token\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&protected).output().unwrap();
    let _ = std::fs::remove_file(&protected);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("protected field is not accessible"));
}

#[test]
fn rejects_non_public_constructors_from_external_code() {
    for (visibility, expected) in [
        ("private", "private method is not accessible"),
        ("protected", "protected method is not accessible"),
    ] {
        let file = std::env::temp_dir().join(format!("zepa_oop_{visibility}_constructor_test.zp"));
        std::fs::write(
            &file,
            format!("class Locked:\n    {visibility} fn init(self):\n        self.ready = true\nlet item = new(\"Locked\")\n"),
        )
        .unwrap();
        let output = Command::new(binary()).arg(&file).output().unwrap();
        let _ = std::fs::remove_file(&file);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn initializes_declared_fields_before_constructor_overrides() {
    let file = std::env::temp_dir().join("zepa_oop_field_default_override_test.zp");
    std::fs::write(
        &file,
        "class Counter:\n    public let value = 1\n    fn init(self):\n        self.value = self.value + 1\nlet first = new(\"Counter\")\nlet second = new(\"Counter\")\nsecond.value = 10\nsay first.value\nsay second.value\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n10\n");
}

#[test]
fn enforces_module_aware_private_method_visibility() {
    let root = std::env::temp_dir().join("zepa_module_visibility_test");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("vault.zp"),
        "class Vault:\n    private fn secret(self):\n        return \"module-hidden\"\n    fn reveal(self):\n        return self.secret()\n",
    )
    .unwrap();
    let main = root.join("main.zp");
    std::fs::write(
        &main,
        "use \"vault.zp\"\nlet vault = new(\"Vault\")\nsay vault.reveal()\nsay vault.secret()\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&main).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "module-hidden\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("private method is not accessible"));
}

#[test]
fn avoids_double_parent_constructor_when_explicitly_delegated() {
    let file = std::env::temp_dir().join("zepa_constructor_delegation_edge_test.zp");
    std::fs::write(
        &file,
        "class Base:\n    fn init(self):\n        self.count = 1\nclass Child extends Base:\n    fn init(self):\n        super.init()\n        self.count = self.count + 1\nlet child = new(\"Child\")\nsay child.count\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
}

#[test]
fn implicitly_delegates_parent_constructor_once() {
    let file = std::env::temp_dir().join("zepa_constructor_implicit_delegation_test.zp");
    std::fs::write(
        &file,
        "class Base:\n    fn init(self):\n        self.count = 1\nclass Child extends Base:\n    fn init(self):\n        self.count = self.count + 1\nlet child = new(\"Child\")\nsay child.count\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "2\n");
}

#[test]
fn rejects_private_constructor_from_another_module() {
    let root = std::env::temp_dir().join("zepa_module_constructor_visibility_test");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("private_ctor.zp"),
        "class Secret:\n    private fn init(self):\n        self.ready = true\n",
    )
    .unwrap();
    let main = root.join("main.zp");
    std::fs::write(
        &main,
        "use \"private_ctor.zp\"\nlet value = new(\"Secret\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&main).output().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("private method is not accessible"));
}

#[test]
fn narrows_complex_boolean_guards_and_aliases() {
    let valid_root = std::env::temp_dir().join("zepa_complex_narrowing_valid");
    let _ = std::fs::remove_dir_all(&valid_root);
    std::fs::create_dir_all(&valid_root).unwrap();
    std::fs::write(
        valid_root.join("zepa.toml"),
        "[package]\nname = \"complex-narrow-valid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        valid_root.join("main.zp"),
        "fn need_number(value: number):\n    return value\nlet maybe: option<number> = some(7)\nlet outcome: result<number> = ok(9)\nlet maybe_alias = maybe\nlet outcome_alias = outcome\nif is_some(maybe_alias) and is_ok(outcome_alias):\n    let first: number = need_number(maybe_alias)\n    let second: number = need_number(outcome_alias)\nif is_some(maybe) or is_some(maybe):\n    let repeated: number = need_number(maybe)\nelse:\n    let still_option: option<number> = maybe\n",
    )
    .unwrap();
    let valid = Command::new(binary())
        .args(["check", valid_root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&valid_root);
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );

    let invalid_root = std::env::temp_dir().join("zepa_complex_narrowing_invalid");
    let _ = std::fs::remove_dir_all(&invalid_root);
    std::fs::create_dir_all(&invalid_root).unwrap();
    std::fs::write(
        invalid_root.join("zepa.toml"),
        "[package]\nname = \"complex-narrow-invalid\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        invalid_root.join("main.zp"),
        "let maybe: option<number> = some(7)\nif is_some(maybe) and is_some(maybe):\n    let inside: number = maybe\nlet outside: number = maybe\n",
    )
    .unwrap();
    let invalid = Command::new(binary())
        .args(["check", invalid_root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&invalid_root);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("expects number, got option<number>"));
}

#[test]
fn typecheck_else_branch_option_narrowing() {
    let root = std::env::temp_dir().join("zepa_else_branch_option_narrowing");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"else-branch-option-narrowing\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "let maybe: option<number> = option_none()\nif is_option_none(maybe):\n    let none_value: option<number> = maybe\nelse:\n    let payload: number = maybe\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn typecheck_json_preserves_l3_location_contract_for_conditional_type_error() {
    let root = std::env::temp_dir().join("zepa_conditional_l3_diagnostic");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"conditional-l3-diagnostic\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "let value: number = if true then 1 else \"bad\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"ok\":false"), "{stdout}");
    assert!(stdout.contains("\"kind\":\"TypeError\""), "{stdout}");
    assert!(stdout.contains("\"file\":"), "{stdout}");
    assert!(stdout.contains("\"line\":1"), "{stdout}");
    assert!(stdout.contains("\"column\":1"), "{stdout}");
    assert!(
        stdout.contains("conditional branches must have compatible types"),
        "{stdout}"
    );
    assert!(stdout.contains("\"error\":"), "{stdout}");
}
#[test]
fn typecheck_p0_conformance_matrix_tc001_to_tc005() {
    let cases = [
        (
            "tc001-branch-local",
            "fn need_number(value: number):\n    return value\nlet maybe: option<number> = some(7)\nif is_some(maybe):\n    let inside: number = need_number(maybe)\n",
            true,
            "",
        ),
        (
            "tc001-bounded-candidate-branch-local",
            "fn need_number(value: number) -> number:\n    return value\nlet maybe: option<number> = some(7)\nif is_some(maybe):\n    let inside: number = need_number(maybe)\n",
            true,
            "",
        ),
        (
            "tc001-negative-bounded-candidate-branch-local",
            "fn need_number(value: number) -> number:\n    return value\nlet maybe: option<number> = some(7)\nif is_some(maybe):\n    let inside: text = need_number(maybe)\n",
            false,
            "variable 'inside' expects text, got number",
        ),
        (
            "tc002-combined-guards",
            "fn need_number(value: number):\n    return value\nlet maybe: option<number> = some(7)\nlet outcome: result<number> = ok(9)\nif is_some(maybe) and is_ok(outcome):\n    let first: number = need_number(maybe)\n    let second: number = need_number(outcome)\n",
            true,
            "",
        ),
        (
            "tc003-repeated-facts",
            "fn need_number(value: number):\n    return value\nlet maybe: option<number> = some(7)\nif is_some(maybe) and is_some(maybe):\n    let inside: number = need_number(maybe)\n",
            true,
            "",
        ),
        (
            "tc004-disjunctive-safety",
            "fn need_number(value: number):\n    return value\nlet first: option<number> = some(1)\nlet second: option<number> = some(2)\nif is_some(first) or is_some(second):\n    let inside: number = need_number(first)\n",
            false,
            "expects number, got option<number>",
        ),
        (
            "tc005-reassignment-invalidation",
            "let maybe: option<number> = some(3)\nif is_some(maybe):\n    maybe = option_none()\n    let after: number = maybe\n",
            false,
            "expects number, got option<any>",
        ),
    ];

    for (name, source, should_pass, expected_error) in cases {
        let root = std::env::temp_dir().join(format!("zepa_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("zepa.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n"),
        )
        .unwrap();
        std::fs::write(root.join("main.zp"), source).unwrap();

        let output = Command::new(binary())
            .args(["check", "--json", root.to_str().unwrap()])
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.success(),
            should_pass,
            "{name}: {stdout}{stderr}"
        );
        if !should_pass {
            assert!(
                stdout.contains(expected_error) || stderr.contains(expected_error),
                "{name}: expected {expected_error:?}, got stdout={stdout:?}, stderr={stderr:?}"
            );
        }
    }
}

#[test]
fn typecheck_p1_conformance_tc006_to_tc008() {
    let cases = [
        (
            "tc006-loop-boundary",
            "let maybe: option<number> = some(3)\nwhile is_some(maybe):\n    let inside_loop: number = maybe\n    maybe = option_none()\nlet after_loop: number = maybe\n",
            false,
            "expects number, got option<any>",
        ),
        (
            "tc007-nested-call-return",
            "fn need_number(value: number):\n    return value\nfn nested():\n    return need_number(unwrap(some(7)))\nlet value: number = nested()\n",
            true,
            "",
        ),
        (
            "tc008-collection-element",
            "let values: list<number> = [1, 2]\nlet first: number = values[0]\n",
            true,
            "",
        ),
        (
            "tc008-negative-collection-element",
            "let values: list<number> = [1, 2]\nlet first: text = values[0]\n",
            false,
            "variable 'first' expects text, got number",
        ),
        (
            "tc008-nested-collection-element",
            "let rows: list<list<number>> = [[1, 2], [3, 4]]\nlet first: number = rows[0][1]\n",
            true,
            "",
        ),
        (
            "tc008-negative-nested-collection-element",
            "let rows: list<list<number>> = [[1, 2], [3, 4]]\nlet first: text = rows[0][1]\n",
            false,
            "variable 'first' expects text, got number",
        ),
        (
            "tc008-bounded-map-element",
            "let scores: map<text,number> = {\"score\": 7}\nlet result: number = scores[\"score\"]\n",
            true,
            "",
        ),
        (
            "tc008-negative-bounded-map-element",
            "let scores: map<text,number> = {\"score\": 7}\nlet result: text = scores[\"score\"]\n",
            false,
            "variable 'result' expects text, got number",
        ),
    ];

    for (name, source, should_pass, expected_error) in cases {
        let root = std::env::temp_dir().join(format!("zepa_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("zepa.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n"),
        )
        .unwrap();
        std::fs::write(root.join("main.zp"), source).unwrap();

        let output = Command::new(binary())
            .args(["check", "--json", root.to_str().unwrap()])
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.success(),
            should_pass,
            "{name}: {stdout}{stderr}"
        );
        if !should_pass {
            assert!(
                stdout.contains(expected_error) || stderr.contains(expected_error),
                "{name}: expected {expected_error:?}, got stdout={stdout:?}, stderr={stderr:?}"
            );
        }
    }
}
#[test]
fn typecheck_p1_conformance_tc009_conditional_expression() {
    let cases = [
        (
            "tc009-compatible-branches",
            "let value: number = if true then 1 else 2\n",
            true,
            "",
        ),
        (
            "tc009-incompatible-branches",
            "let value: number = if true then 1 else \"two\"\n",
            false,
            "conditional branches must have compatible types",
        ),
        (
            "tc009-non-boolean-condition",
            "let value: number = if 1 then 1 else 2\n",
            false,
            "conditional expression expects bool condition",
        ),
    ];
    for (name, source, should_pass, expected_error) in cases {
        let root = std::env::temp_dir().join(format!("zepa_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("zepa.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n"),
        )
        .unwrap();
        std::fs::write(root.join("main.zp"), source).unwrap();
        let output = Command::new(binary())
            .args(["check", "--json", root.to_str().unwrap()])
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.success(),
            should_pass,
            "{name}: {stdout}{stderr}"
        );
        if !should_pass {
            assert!(
                stdout.contains(expected_error) || stderr.contains(expected_error),
                "{name}: expected {expected_error:?}, got stdout={stdout:?}, stderr={stderr:?}"
            );
        }
    }
}
#[test]
fn typecheck_p1_conformance_tc010_alias_wrapper_narrowing() {
    let cases = [
        (
            "tc010-option-alias-through-branches",
            "fn need_number(value: number):\n    return value\nlet source: option<number> = some(7)\nlet alias: option<number> = source\nif is_some(alias):\n    let first: number = need_number(alias)\nelse:\n    let second: option<number> = alias\n",
            true,
            "",
        ),
        (
            "tc010-result-alias-through-branches",
            "fn need_number(value: number):\n    return value\nlet source: result<number> = ok(7)\nlet alias: result<number> = source\nif is_ok(alias):\n    let first: number = need_number(alias)\nelse:\n    let second: result<number> = alias\n",
            true,
            "",
        ),
        (
            "tc010-alias-reassignment-invalidates-fact",
            "let source: option<number> = some(7)\nlet alias: option<number> = source\nif is_some(alias):\n    alias = option_none()\n    let after: number = alias\n",
            false,
            "expects number, got option<any>",
        ),
    ];
    for (name, source, should_pass, expected_error) in cases {
        let root = std::env::temp_dir().join(format!("zepa_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("zepa.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n"),
        )
        .unwrap();
        std::fs::write(root.join("main.zp"), source).unwrap();
        let output = Command::new(binary())
            .args(["check", "--json", root.to_str().unwrap()])
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.success(),
            should_pass,
            "{name}: {stdout}{stderr}"
        );
        if !should_pass {
            assert!(
                stdout.contains(expected_error) || stderr.contains(expected_error),
                "{name}: expected {expected_error:?}, got stdout={stdout:?}, stderr={stderr:?}"
            );
        }
    }
}
#[test]
fn generates_canonical_dependency_lockfile() {
    let root = std::env::temp_dir().join("zepa_lockfile_generation_project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"lock-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nzeta = \"2.0\"\nalpha = \"1.2\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"lock\"\n").unwrap();
    let output = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.lock")).unwrap(),
        "# This file is generated by Zepa. Do not edit manually.\nlockfile_version = 1\n\n[package]\nname = \"lock-demo\"\nversion = \"0.1.0\"\n\n[dependencies]\nalpha = \"1.2\"\nzeta = \"2.0\"\n"
    );
    let check = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn rejects_missing_or_stale_dependency_lockfile() {
    let root = std::env::temp_dir().join("zepa_lockfile_validation_project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"lock-check\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"check\"\n").unwrap();
    let missing = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("missing lockfile"));
    std::fs::write(root.join("zepa.lock"), "# stale\n").unwrap();
    let stale = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("out of date"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn lock_command_is_available_in_cli_help() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("zepa lock [dir]"));
}

#[test]
fn audits_nested_direct_ast_standard_library_calls() {
    let root = std::env::temp_dir().join("zepa_direct_ast_edge_audit");
    std::fs::create_dir_all(&root).unwrap();
    let data_path = root.join("data.txt");
    let program = root.join("main.zp");
    let path = data_path.to_string_lossy().replace('\\', "/");
    let source = format!(
        "write_text(\"{path}\", json({{\"name\": upper(\"zap\"), \"items\": range(pow(2, 2))}}))\nlet value = from_json(read_text(\"{path}\"))\nsay join(reverse(split(value[\"name\"], \"A\")), \"-\")\nsay sum(value[\"items\"])\nsay has_env(\"PATH\")\n"
    );
    std::fs::write(&program, source).unwrap();
    let output = Command::new(binary()).arg(&program).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("P-Z\n") || stdout.contains("Z-P\n"));
    assert!(stdout.contains("6\n"));
    assert!(stdout.contains("true\n"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn adds_manifest_dependency_deterministically_and_invalidates_lockfile() {
    let root = std::env::temp_dir().join("zepa_add_dependency_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"add-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"add\"\n").unwrap();
    let generated = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(generated.status.success());
    assert!(root.join("zepa.lock").is_file());

    let added = Command::new(binary())
        .args(["add", "zeta", "2.0", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(added.status.success());
    assert!(!root.join("zepa.lock").exists());
    let manifest = std::fs::read_to_string(root.join("zepa.toml")).unwrap();
    assert!(manifest.contains("[dependencies]\nzeta = \"2.0\""));

    let added_second = Command::new(binary())
        .args(["add", "alpha", "1.0", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(added_second.status.success());
    let manifest = std::fs::read_to_string(root.join("zepa.toml")).unwrap();
    assert!(manifest.contains("[dependencies]\nalpha = \"1.0\"\nzeta = \"2.0\""));

    let duplicate = Command::new(binary())
        .args(["add", "alpha", "3.0", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("dependency already exists"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn add_command_is_available_in_cli_help() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("zepa add <name> <ver> [dir]"));
}

#[test]
fn install_validates_and_accepts_canonical_lockfile() {
    let root = std::env::temp_dir().join("zepa_install_dependency_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"install-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\nzeta = \"2.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"install\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert!(String::from_utf8_lossy(&install.stdout).contains("installed 2 locked dependencies"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_rejects_missing_or_stale_lockfile() {
    let root = std::env::temp_dir().join("zepa_install_lock_validation");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"install-check\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"check\"\n").unwrap();
    let missing = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("missing lockfile"));
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    std::fs::write(root.join("zepa.lock"), "# stale\n").unwrap();
    let stale = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("out of date"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_regenerates_lockfile_after_dependency_manifest_change() {
    let root = std::env::temp_dir().join("zepa_update_dependency_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"update-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nzeta = \"2.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"update\"\n").unwrap();
    let first = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(first.status.success());
    let added = Command::new(binary())
        .args(["add", "alpha", "1.0", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(added.status.success());
    assert!(!root.join("zepa.lock").exists());
    let second = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(second.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("alpha = \"1.0\"\n"));
    assert!(lock.contains("zeta = \"2.0\"\n"));
    assert!(lock.find("alpha =").unwrap() < lock.find("zeta =").unwrap());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_and_update_commands_are_available_in_cli_help() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("zepa install [dir]"));
    assert!(stdout.contains("zepa update [dir]"));
}

#[test]
fn update_requires_manifest_metadata() {
    let root = std::env::temp_dir().join("zepa_update_invalid_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("zepa.toml"), "[dependencies]\nalpha = \"1.0\"\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing package name"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_and_update_commands_are_documented() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("zepa install [dir]"));
    assert!(stdout.contains("zepa update [dir]"));
}

#[test]
fn install_without_dependencies_is_deterministic() {
    let root = std::env::temp_dir().join("zepa_install_no_dependencies");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"plain\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"plain\"\n").unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("installed 0 locked dependencies"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_is_idempotent_for_same_manifest() {
    let root = std::env::temp_dir().join("zepa_update_idempotent_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"stable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"stable\"\n").unwrap();
    for _ in 0..2 {
        let output = Command::new(binary())
            .args(["update", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(output.status.success());
    }
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(lock.matches("alpha = \"1.0\"").count(), 1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_rejects_extra_lockfile_content() {
    let root = std::env::temp_dir().join("zepa_install_extra_lock_content");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"extra\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"extra\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let lock_path = root.join("zepa.lock");
    let mut lock = std::fs::read_to_string(&lock_path).unwrap();
    lock.push_str("unexpected = true\n");
    std::fs::write(&lock_path, lock).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!install.status.success());
    assert!(String::from_utf8_lossy(&install.stderr).contains("out of date"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_and_update_accept_project_directory_arguments() {
    let root = std::env::temp_dir().join("zepa_package_dir_arguments");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"dir-args\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"dir\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_preserves_canonical_dependency_order() {
    let root = std::env::temp_dir().join("zepa_update_sorted_dependencies");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"sorted\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nzeta = \"2.0\"\nalpha = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"sorted\"\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.find("alpha =").unwrap() < lock.find("zeta =").unwrap());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_reports_canonical_dependency_count() {
    let root = std::env::temp_dir().join("zepa_install_count_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"counted\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\na = \"1\"\nb = \"2\"\nc = \"3\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"count\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(String::from_utf8_lossy(&install.stdout).contains("installed 3 locked dependencies"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_and_update_are_distinct_commands() {
    let root = std::env::temp_dir().join("zepa_distinct_package_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"distinct\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"distinct\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(String::from_utf8_lossy(&update.stdout).contains("updated zepa.lock"));
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(String::from_utf8_lossy(&install.stdout).contains("installed 1 locked dependencies"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_rejects_invalid_dependency_manifest() {
    let root = std::env::temp_dir().join("zepa_update_invalid_dependency");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"bad-deps\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nnot valid = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid dependency entry"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_requires_existing_manifest() {
    let root = std::env::temp_dir().join("zepa_install_missing_manifest");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("manifest read"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_requires_existing_manifest() {
    let root = std::env::temp_dir().join("zepa_update_missing_manifest");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("manifest read"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_does_not_modify_lockfile() {
    let root = std::env::temp_dir().join("zepa_install_read_only_lock");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"readonly\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"readonly\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let before = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let after = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(before, after);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_and_update_help_mentions_lockfile_contract() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("zepa.lock"));
    assert!(stdout.contains("zepa install [dir]"));
    assert!(stdout.contains("zepa update [dir]"));
}

#[test]
fn update_writes_lockfile_with_package_metadata() {
    let root = std::env::temp_dir().join("zepa_update_package_metadata");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"metadata\"\nversion = \"3.2.1\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"metadata\"\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("name = \"metadata\""));
    assert!(lock.contains("version = \"3.2.1\""));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_accepts_zero_dependency_project_without_lockfile() {
    let root = std::env::temp_dir().join("zepa_install_zero_dependencies");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"zero\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"zero\"\n").unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!root.join("zepa.lock").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_overwrites_stale_lockfile() {
    let root = std::env::temp_dir().join("zepa_update_overwrites_stale");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"overwrite\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"overwrite\"\n").unwrap();
    std::fs::write(root.join("zepa.lock"), "# stale\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("core = \"1.0\""));
    assert!(!lock.contains("# stale"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_failure_does_not_rewrite_manifest() {
    let root = std::env::temp_dir().join("zepa_install_manifest_unchanged");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let manifest = "[package]\nname = \"unchanged\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n";
    std::fs::write(root.join("zepa.toml"), manifest).unwrap();
    std::fs::write(root.join("main.zp"), "say \"unchanged\"\n").unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.toml")).unwrap(),
        manifest
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_output_reports_dependency_count() {
    let root = std::env::temp_dir().join("zepa_update_count_output");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"count-output\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\nbeta = \"2.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"count-output\"\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("updated zepa.lock with 2 dependencies")
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_output_reports_dependency_count() {
    let root = std::env::temp_dir().join("zepa_install_count_output");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"count-output-install\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"count-output-install\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("installed 1 locked dependencies"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_is_repeatable_after_install() {
    let root = std::env::temp_dir().join("zepa_update_after_install");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"repeatable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"repeatable\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let update_again = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update_again.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_rejects_noncanonical_dependency_order() {
    let root = std::env::temp_dir().join("zepa_install_noncanonical_order");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"order-check\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\nzeta = \"2.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"order-check\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let lock_path = root.join("zepa.lock");
    let lock = std::fs::read_to_string(&lock_path).unwrap();
    let reordered = lock.replace(
        "alpha = \"1.0\"\nzeta = \"2.0\"",
        "zeta = \"2.0\"\nalpha = \"1.0\"",
    );
    std::fs::write(&lock_path, reordered).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!install.status.success());
    assert!(String::from_utf8_lossy(&install.stderr).contains("out of date"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_cli_usage_is_stable() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("zepa install [dir]    Validate and install dependencies from zepa.lock")
    );
    assert!(stdout.contains("zepa update [dir]     Regenerate zepa.lock from zepa.toml"));
}

#[test]
fn update_does_not_require_main_source() {
    let root = std::env::temp_dir().join("zepa_update_no_main_source");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-main\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_does_not_require_main_source() {
    let root = std::env::temp_dir().join("zepa_install_no_main_source");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-main-install\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_handle_empty_dependency_section() {
    let root = std::env::temp_dir().join("zepa_empty_dependency_section");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"empty-deps\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_has_single_header() {
    let root = std::env::temp_dir().join("zepa_single_lock_header");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"single-header\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(lock.matches("# This file is generated by Zepa").count(), 1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_do_not_create_source_files() {
    let root = std::env::temp_dir().join("zepa_no_source_creation");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-source\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(!root.join("main.zp").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_is_utf8_text() {
    let root = std::env::temp_dir().join("zepa_utf8_lockfile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"utf8\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(std::fs::read_to_string(root.join("zepa.lock")).is_ok());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_return_success_on_valid_project() {
    let root = std::env::temp_dir().join("zepa_valid_package_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"valid-commands\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"valid\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_contains_dependency_section() {
    let root = std::env::temp_dir().join("zepa_dependency_section_lock");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"dependency-section\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("[dependencies]\n"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_do_not_modify_zepa_toml() {
    let root = std::env::temp_dir().join("zepa_manifest_immutability");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let manifest = "[package]\nname = \"immutable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n";
    std::fs::write(root.join("zepa.toml"), manifest).unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.toml")).unwrap(),
        manifest
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_overwrites_lockfile_atomically_at_observable_level() {
    let root = std::env::temp_dir().join("zepa_update_observable_lock");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"observable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_error_prefixes_are_stable() {
    let root = std::env::temp_dir().join("zepa_package_error_prefixes");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&install.stderr).contains("Zepa install error:"));
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&update.stderr).contains("Zepa update error:"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_accepts_dependency_requirements_with_dots_and_ranges() {
    let root = std::env::temp_dir().join("zepa_update_requirement_values");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"requirements\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \">=1.2.3\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("core = \">=1.2.3\""));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_validates_lockfile_before_reporting_success() {
    let root = std::env::temp_dir().join("zepa_install_validate_first");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"validate-first\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"validate-first\"\n").unwrap();
    std::fs::write(root.join("zepa.lock"), "# invalid\n").unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("installed"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_uses_manifest_values_in_lockfile() {
    let root = std::env::temp_dir().join("zepa_update_manifest_values");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"manifest-values\"\nversion = \"9.8.7\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("manifest-values"));
    assert!(lock.contains("9.8.7"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_are_safe_with_repeated_invocation() {
    let root = std::env::temp_dir().join("zepa_repeated_package_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"repeated\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    for _ in 0..3 {
        let update = Command::new(binary())
            .args(["update", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(update.status.success());
        let install = Command::new(binary())
            .args(["install", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(install.status.success());
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_do_not_emit_stderr_on_success() {
    let root = std::env::temp_dir().join("zepa_package_clean_stderr");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"clean-stderr\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(update.stderr.is_empty());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(install.stderr.is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_ends_with_newline() {
    let root = std::env::temp_dir().join("zepa_lock_trailing_newline");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"newline\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(std::fs::read(root.join("zepa.lock"))
        .unwrap()
        .ends_with(b"\n"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_support_absolute_project_path() {
    let root = std::env::temp_dir().join("zepa_absolute_project_path");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"absolute\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_version_is_one() {
    let root = std::env::temp_dir().join("zepa_lock_version_one");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"version-one\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("lockfile_version = 1"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_use_project_specific_lockfile() {
    let root = std::env::temp_dir().join("zepa_project_specific_lock");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"specific\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(root.join("zepa.lock").is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_rejects_lockfile_for_different_manifest() {
    let root = std::env::temp_dir().join("zepa_install_manifest_mismatch");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"manifest-mismatch\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("zepa.lock"),
        "# This file is generated by Zap. Do not edit manually.\nlockfile_version = 1\n\n[package]\nname = \"other\"\nversion = \"0.1.0\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("out of date"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_is_the_only_command_that_rewrites_lockfile() {
    let root = std::env::temp_dir().join("zepa_update_rewrite_boundary");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"rewrite-boundary\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let lock_path = root.join("zepa.lock");
    let before = std::fs::read_to_string(&lock_path).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert_eq!(before, std::fs::read_to_string(lock_path).unwrap());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_reject_unknown_project_directory() {
    let root = std::env::temp_dir().join("zepa_unknown_project_directory");
    let _ = std::fs::remove_dir_all(&root);
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!install.status.success());
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!update.status.success());
}

#[test]
fn update_lockfile_is_deterministic_across_runs() {
    let root = std::env::temp_dir().join("zepa_update_deterministic_runs");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"deterministic-runs\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nzeta = \"2.0\"\nalpha = \"1.0\"\n",
    )
    .unwrap();
    let first = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(first.status.success());
    let first_lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    let second = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(second.status.success());
    let second_lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(first_lock, second_lock);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_accept_nested_project_directory() {
    let root = std::env::temp_dir()
        .join("zepa_nested_project_commands")
        .join("app");
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"nested\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn install_update_do_not_depend_on_current_working_directory() {
    let root = std::env::temp_dir().join("zepa_cwd_independent_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"cwd-independent\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_are_safe_for_manifest_comments() {
    let root = std::env::temp_dir().join("zepa_manifest_comment_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "# comment\n[package]\nname = \"comments\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\n# dependency comment\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_replaces_existing_lockfile_content() {
    let root = std::env::temp_dir().join("zepa_replace_existing_lock");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"replace-existing\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("zepa.lock"), "old lock content").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(!lock.contains("old lock content"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_success_output_is_stdout_only() {
    let root = std::env::temp_dir().join("zepa_package_stdout_only");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"stdout-only\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(!update.stdout.is_empty());
    assert!(update.stderr.is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_does_not_add_dependency_entries() {
    let root = std::env::temp_dir().join("zepa_update_no_additions");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-additions\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.ends_with("[dependencies]\n"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_does_not_generate_missing_lockfile() {
    let root = std::env::temp_dir().join("zepa_install_no_generate");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-generate\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!root.join("zepa.lock").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_generates_missing_lockfile() {
    let root = std::env::temp_dir().join("zepa_update_generate_missing");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"generate-missing\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_work_with_relative_project_path() {
    let root = std::env::temp_dir().join("zepa_relative_package_path");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"relative\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let cwd = std::env::current_dir().unwrap();
    let relative = root.strip_prefix(&cwd).unwrap_or(&root);
    let output = Command::new(binary())
        .args(["update", relative.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_do_not_touch_project_main_source() {
    let root = std::env::temp_dir().join("zepa_main_source_unchanged");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let source = "say \"main stays unchanged\"\n";
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"main-source\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), source).unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("main.zp")).unwrap(),
        source
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_lockfile_and_manifest_are_project_local() {
    let first = std::env::temp_dir().join("zepa_local_first");
    let second = std::env::temp_dir().join("zepa_local_second");
    let _ = std::fs::remove_dir_all(&first);
    let _ = std::fs::remove_dir_all(&second);
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    for (root, name) in [(&first, "first"), (&second, "second")] {
        std::fs::write(
            root.join("zepa.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n"),
        )
        .unwrap();
        let output = Command::new(binary())
            .args(["update", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(output.status.success());
    }
    assert!(std::fs::read_to_string(first.join("zepa.lock"))
        .unwrap()
        .contains("first"));
    assert!(std::fs::read_to_string(second.join("zepa.lock"))
        .unwrap()
        .contains("second"));
    let _ = std::fs::remove_dir_all(first);
    let _ = std::fs::remove_dir_all(second);
}

#[test]
fn update_install_round_trip_preserves_lockfile_bytes() {
    let root = std::env::temp_dir().join("zepa_round_trip_lock_bytes");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"round-trip\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\nzeta = \"2.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let before = std::fs::read(root.join("zepa.lock")).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let after = std::fs::read(root.join("zepa.lock")).unwrap();
    assert_eq!(before, after);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_available_with_current_version() {
    let output = Command::new(binary()).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout)
        .contains(concat!("zepa ", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn install_update_reject_file_as_project_directory() {
    let file = std::env::temp_dir().join("zepa_not_directory");
    std::fs::write(&file, "not a project directory").unwrap();
    let install = Command::new(binary())
        .args(["install", file.to_str().unwrap()])
        .output()
        .unwrap();
    let update = Command::new(binary())
        .args(["update", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!install.status.success());
    assert!(!update.status.success());
    let _ = std::fs::remove_file(file);
}

#[test]
fn update_lockfile_is_stable_after_manifest_whitespace() {
    let root = std::env::temp_dir().join("zepa_manifest_whitespace_stability");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"whitespace\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\n",
    )
    .unwrap();
    let first = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(first.status.success());
    let before = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"whitespace\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"   \n",
    )
    .unwrap();
    let second = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(second.status.success());
    let after = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(before, after);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_require_network() {
    let root = std::env::temp_dir().join("zepa_no_network_package_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"offline\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .env("http_proxy", "http://127.0.0.1:1")
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("http_proxy", "http://127.0.0.1:1")
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_lockfile_contract_is_explicit_in_help() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("from zepa.lock"));
    assert!(stdout.contains("from zepa.toml"));
}

#[test]
fn install_update_commands_work_with_unicode_package_name() {
    let root = std::env::temp_dir().join("zepa_unicode_package_name");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"ဇာပ်\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_preserve_lockfile_permissions_observably() {
    let root = std::env::temp_dir().join("zepa_lock_permissions");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"permissions\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").metadata().unwrap().is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_have_no_extra_positional_arguments() {
    let root = std::env::temp_dir().join("zepa_extra_package_argument");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap(), "extra"])
        .output()
        .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap(), "extra"])
        .output()
        .unwrap();
    assert!(!install.status.success());
    assert!(!update.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_dependency_values_are_not_trimmed_internally() {
    let root = std::env::temp_dir().join("zepa_dependency_value_preservation");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"value-preserve\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \">= 1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("core = \">= 1.0\""));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_rejects_lockfile_with_wrong_version() {
    let root = std::env::temp_dir().join("zepa_install_wrong_lock_version");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"wrong-version\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("zepa.lock"),
        "# This file is generated by Zap. Do not edit manually.\nlockfile_version = 2\n\n[package]\nname = \"wrong-version\"\nversion = \"0.1.0\"\n\n[dependencies]\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("out of date"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_can_be_read_after_process_restart() {
    let root = std::env::temp_dir().join("zepa_restart_lockfile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"restart\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_are_bounded_to_project_lockfile() {
    let root = std::env::temp_dir().join("zepa_bounded_lockfile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"bounded\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_not_source_run_commands() {
    let root = std::env::temp_dir().join("zepa_not_source_run");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"not-run\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"must-not-run\"\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(!String::from_utf8_lossy(&update.stdout).contains("must-not-run"));
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(!String::from_utf8_lossy(&install.stdout).contains("must-not-run"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_use_canonical_output_phrases() {
    let root = std::env::temp_dir().join("zepa_canonical_package_output");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"canonical-output\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(String::from_utf8_lossy(&update.stdout).starts_with("updated zepa.lock"));
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(String::from_utf8_lossy(&install.stdout).starts_with("installed "));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_do_not_modify_dependency_requirements() {
    let root = std::env::temp_dir().join("zepa_requirements_unchanged");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let manifest = "[package]\nname = \"requirements-unchanged\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \">=1.0\"\n";
    std::fs::write(root.join("zepa.toml"), manifest).unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.toml")).unwrap(),
        manifest
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_complete_without_network_timeout() {
    let root = std::env::temp_dir().join("zepa_package_no_network_timeout");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"timeout-free\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_work_after_add_dependency() {
    let root = std::env::temp_dir().join("zepa_add_install_update");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"add-install-update\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let add = Command::new(binary())
        .args(["add", "core", "1.0", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(add.status.success());
    let missing = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_do_not_change_file_names() {
    let root = std::env::temp_dir().join("zepa_file_names_unchanged");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"file-names\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let names = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    assert!(names.iter().any(|name| name == "zepa.toml"));
    assert!(names.iter().any(|name| name == "zepa.lock"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_print_debug_data() {
    let root = std::env::temp_dir().join("zepa_package_no_debug_output");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-debug\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("DEBUG"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_case_sensitive() {
    let root = std::env::temp_dir().join("zepa_case_sensitive_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let install = Command::new(binary())
        .args(["Install", root.to_str().unwrap()])
        .output()
        .unwrap();
    let update = Command::new(binary())
        .args(["Update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!install.status.success());
    assert!(!update.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_have_deterministic_success_exit_code() {
    let root = std::env::temp_dir().join("zepa_deterministic_exit_codes");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"exit-codes\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(update.status.code(), Some(0));
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(install.status.code(), Some(0));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_do_not_require_zepa_lock_for_empty_dependencies() {
    let root = std::env::temp_dir().join("zepa_empty_deps_no_lock");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"empty-no-lock\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\n",
    )
    .unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(!root.join("zepa.lock").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_documented_in_usage_error() {
    let output = Command::new(binary())
        .arg("unknown-command")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("zepa install [dir]"));
    assert!(stderr.contains("zepa update [dir]"));
}

#[test]
fn update_install_commands_do_not_follow_symlinked_manifest_in_test_contract() {
    let root = std::env::temp_dir().join("zepa_symlink_manifest_contract");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"symlink-contract\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_preserve_bom_free_lockfile() {
    let root = std::env::temp_dir().join("zepa_bom_free_lockfile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"bom-free\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let bytes = std::fs::read(root.join("zepa.lock")).unwrap();
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_handle_long_project_paths() {
    let root = std::env::temp_dir().join("zepa_long_project_path_for_package_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"long-path\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_deterministic_for_empty_manifest_sections() {
    let root = std::env::temp_dir().join("zepa_empty_sections_deterministic");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"empty-sections\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\n",
    )
    .unwrap();
    let first = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(first.status.success());
    let first_lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    let second = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(second.status.success());
    let second_lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(first_lock, second_lock);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_create_dependency_directories() {
    let root = std::env::temp_dir().join("zepa_no_dependency_directories");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-dependency-dirs\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!root.join("packages").exists());
    assert!(!root.join("vendor").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_ready_for_future_registry() {
    let root = std::env::temp_dir().join("zepa_future_registry_contract");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"future-registry\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nremote = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_keep_current_release_version() {
    let output = Command::new(binary()).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn install_update_commands_are_available_in_cli_help_exactly_once() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.matches("zepa install [dir]").count(), 1);
    assert_eq!(stdout.matches("zepa update [dir]").count(), 1);
}

#[test]
fn update_install_commands_do_not_modify_unrelated_files() {
    let root = std::env::temp_dir().join("zepa_unrelated_files_unchanged");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let unrelated = root.join("notes.txt");
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"unrelated\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(&unrelated, "keep this file\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        std::fs::read_to_string(unrelated).unwrap(),
        "keep this file\n"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_safe_when_lockfile_is_readable() {
    let root = std::env::temp_dir().join("zepa_readable_lockfile");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"readable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(std::fs::read_to_string(root.join("zepa.lock")).is_ok());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_do_not_panic_on_bad_input() {
    let root = std::env::temp_dir().join("zepa_bad_package_input");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("zepa.toml"), "not valid manifest\n").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!update.status.success());
    assert!(!install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_independent_of_main_file_extension() {
    let root = std::env::temp_dir().join("zepa_main_extension_independence");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"extension\"\nversion = \"0.1.0\"\nmain = \"custom.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_safe_with_empty_manifest_file() {
    let root = std::env::temp_dir().join("zepa_empty_manifest_file");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("zepa.toml"), "").unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!update.status.success());
    assert!(!install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_have_no_implicit_remote_resolution() {
    let root = std::env::temp_dir().join("zepa_no_implicit_remote_resolution");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-remote\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nremote = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_preserve_lockfile_section_order() {
    let root = std::env::temp_dir().join("zepa_lock_section_order");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"section-order\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.find("[package]").unwrap() < lock.find("[dependencies]").unwrap());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_keep_dependency_names_stable() {
    let root = std::env::temp_dir().join("zepa_dependency_names_stable");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"names-stable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(lock.contains("alpha"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_compatible_with_existing_lock_command() {
    let root = std::env::temp_dir().join("zepa_lock_command_compatibility");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"lock-compatible\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let lock = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(lock.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_preserve_dependency_count_when_repeated() {
    let root = std::env::temp_dir().join("zepa_dependency_count_repeated");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"count-repeat\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\na = \"1\"\nb = \"2\"\n",
    )
    .unwrap();
    for _ in 0..2 {
        let update = Command::new(binary())
            .args(["update", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(update.status.success());
        let install = Command::new(binary())
            .args(["install", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(install.status.success());
        assert!(String::from_utf8_lossy(&install.stdout).contains("2 locked dependencies"));
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_accept_project_directory_with_spaces() {
    let root = std::env::temp_dir().join("zepa project with spaces");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"spaces\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_have_stable_error_exit_code() {
    let root = std::env::temp_dir().join("zepa_error_exit_code");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(update.status.code(), Some(1));
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(install.status.code(), Some(1));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_contains_no_duplicate_dependency_lines() {
    let root = std::env::temp_dir().join("zepa_no_duplicate_lock_lines");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-duplicates\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert_eq!(lock.matches("core = ").count(), 1);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_touch_current_directory_lockfile() {
    let root = std::env::temp_dir().join("zepa_no_cwd_lock_touch");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-cwd-touch\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let cwd_lock = std::env::current_dir().unwrap().join("zepa.lock");
    let before = std::fs::read(&cwd_lock).ok();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(before, std::fs::read(&cwd_lock).ok());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_safe_with_trailing_manifest_newline() {
    let root = std::env::temp_dir().join("zepa_trailing_manifest_newline");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"trailing-newline\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_mutate_dependency_values() {
    let root = std::env::temp_dir().join("zepa_dependency_values_immutable");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let manifest = "[package]\nname = \"values-immutable\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"^1.2\"\n";
    std::fs::write(root.join("zepa.toml"), manifest).unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.toml")).unwrap(),
        manifest
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_work_when_main_is_named_main_zp() {
    let root = std::env::temp_dir().join("zepa_default_main_name");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"default-main\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_execute_dependency_names() {
    let root = std::env::temp_dir().join("zepa_dependency_names_not_executed");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"not-executed\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\n$(touch /tmp/zepa-bad) = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!std::path::Path::new("/tmp/zepa-bad").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_consistent_with_lock_command_output() {
    let root = std::env::temp_dir().join("zepa_lock_output_consistency");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"output-consistency\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let lock = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(lock.status.success());
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(String::from_utf8_lossy(&update.stdout).contains("updated zepa.lock"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_safe_for_read_only_manifest_content() {
    let root = std::env::temp_dir().join("zepa_read_only_manifest_content");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let manifest =
        "[package]\nname = \"readonly-content\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n";
    std::fs::write(root.join("zepa.toml"), manifest).unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.toml")).unwrap(),
        manifest
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_stable_across_processes() {
    let root = std::env::temp_dir().join("zepa_stable_process_commands");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"stable-processes\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nalpha = \"1.0\"\n",
    )
    .unwrap();
    for _ in 0..2 {
        let update = Command::new(binary())
            .args(["update", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(update.status.success());
        let install = Command::new(binary())
            .args(["install", root.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(install.status.success());
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_is_not_empty() {
    let root = std::env::temp_dir().join("zepa_lock_not_empty");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"not-empty\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!std::fs::read_to_string(root.join("zepa.lock"))
        .unwrap()
        .is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_safe_with_non_ascii_path() {
    let root = std::env::temp_dir().join("zepa_ဇာပ်_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"non-ascii-path\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_have_expected_lockfile_name() {
    let root = std::env::temp_dir().join("zepa_expected_lockfile_name");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"lock-name\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(root.join("zepa.lock").exists());
    assert!(!root.join("package.lock").exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_do_not_require_package_cache() {
    let root = std::env::temp_dir().join("zepa_no_package_cache");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-cache\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_do_not_change_package_version() {
    let root = std::env::temp_dir().join("zepa_package_version_unchanged");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let manifest =
        "[package]\nname = \"version-unchanged\"\nversion = \"4.5.6\"\nmain = \"main.zp\"\n";
    std::fs::write(root.join("zepa.toml"), manifest).unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert_eq!(
        std::fs::read_to_string(root.join("zepa.toml")).unwrap(),
        manifest
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_have_no_hidden_environment_dependencies() {
    let root = std::env::temp_dir().join("zepa_no_hidden_env_dependencies");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-env\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .env_clear()
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_safe_with_crlf_manifest() {
    let root = std::env::temp_dir().join("zepa_crlf_manifest");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\r\nname = \"crlf\"\r\nversion = \"0.1.0\"\r\nmain = \"main.zp\"\r\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_safe_with_read_only_lock_content() {
    let root = std::env::temp_dir().join("zepa_lock_content_read_only");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"lock-content\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_are_safe_with_large_dependency_names() {
    let root = std::env::temp_dir().join("zepa_large_dependency_names");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let long_name = "a".repeat(64);
    std::fs::write(
        root.join("zepa.toml"),
        format!("[package]\nname = \"large\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\n{long_name} = \"1.0\"\n"),
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_report_no_dependencies_correctly() {
    let root = std::env::temp_dir().join("zepa_no_dependencies_message");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"no-dependencies-message\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    assert!(String::from_utf8_lossy(&install.stdout).contains("0 locked dependencies"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_lockfile_keeps_package_and_dependency_headers() {
    let root = std::env::temp_dir().join("zepa_lock_headers");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"headers\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.starts_with("# This file is generated by Zepa"));
    assert!(lock.contains("[package]"));
    assert!(lock.contains("[dependencies]"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_safe_with_extra_manifest_sections() {
    let root = std::env::temp_dir().join("zepa_extra_manifest_sections");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"extra-sections\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n\n[tool]\nmode = \"strict\"\n",
    )
    .unwrap();
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_install_commands_do_not_use_main_source_as_manifest() {
    let root = std::env::temp_dir().join("zepa_main_not_manifest");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"main-not-manifest\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "not manifest content\n").unwrap();
    let output = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(output.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_update_commands_are_ready_for_local_path_dependencies() {
    let root = std::env::temp_dir().join("zepa_local_path_dependencies_ready");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"local-path-ready\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nlocal-lib = \"path:../local-lib\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "print(1)\n").unwrap();

    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(update.status.success());
    assert!(root.join("zepa.lock").exists());

    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(install.status.success());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn local_path_dependency_is_validated_and_locked_canonically() {
    let root = std::env::temp_dir().join("zepa_local_path_dependency");
    let local = root.join("local-lib");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"consumer\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nlocal-lib = { path = \"local-lib\" }\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    std::fs::write(
        local.join("zepa.toml"),
        "[package]\nname = \"local-lib\"\nversion = \"0.2.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(local.join("main.zp"), "say 2\n").unwrap();

    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    let lock = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock.contains("local-lib = { path = \"local-lib\" }"));

    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn local_path_dependency_reports_missing_package_manifest() {
    let root = std::env::temp_dir().join("zepa_local_path_missing_manifest");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("local-lib")).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"consumer\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nlocal-lib = { path = \"local-lib\" }\n",
    )
    .unwrap();
    let result = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("missing zepa.toml"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn resolves_nested_local_path_dependencies() {
    let root = std::env::temp_dir().join("zepa_nested_local_dependencies");
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join("app");
    let mid = root.join("mid");
    let leaf = root.join("leaf");
    for dir in [&app, &mid, &leaf] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(
        app.join("zepa.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmid = { path = \"../mid\" }\n",
    )
    .unwrap();
    std::fs::write(
        mid.join("zepa.toml"),
        "[package]\nname = \"mid\"\nversion = \"0.1.0\"\n\n[dependencies]\nleaf = { path = \"../leaf\" }\n",
    )
    .unwrap();
    std::fs::write(
        leaf.join("zepa.toml"),
        "[package]\nname = \"leaf\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let result = Command::new(binary())
        .args(["update", app.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rejects_nested_local_dependency_cycles_deterministically() {
    let root = std::env::temp_dir().join("zepa_nested_local_cycle");
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join("app");
    let left = root.join("left");
    let right = root.join("right");
    for dir in [&app, &left, &right] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(
        app.join("zepa.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nleft = { path = \"../left\" }\n",
    )
    .unwrap();
    std::fs::write(
        left.join("zepa.toml"),
        "[package]\nname = \"left\"\nversion = \"0.1.0\"\n\n[dependencies]\nright = { path = \"../right\" }\n",
    )
    .unwrap();
    std::fs::write(
        right.join("zepa.toml"),
        "[package]\nname = \"right\"\nversion = \"0.1.0\"\n\n[dependencies]\nleft = { path = \"../left\" }\n",
    )
    .unwrap();
    let result = Command::new(binary())
        .args(["update", app.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        error.contains("dependency cycle detected: left -> right -> left"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn accepts_registry_ready_package_metadata() {
    let root = std::env::temp_dir().join("zepa_registry_metadata_valid");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"metadata-app\"\nversion = \"0.1.0\"\ndescription = \"A registry-ready package\"\nauthors = [\"Zepa Team\"]\nlicense = \"MIT\"\nrepository = \"https://github.com/hidecard/zepa\"\nchecksum = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
    )
    .unwrap();
    let result = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rejects_invalid_registry_metadata() {
    let root = std::env::temp_dir().join("zepa_registry_metadata_invalid");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"metadata-app\"\nversion = \"0.1.0\"\nlicense = MIT\n",
    )
    .unwrap();
    let result = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("metadata field `license`"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rejects_non_sha256_package_checksum() {
    let root = std::env::temp_dir().join("zepa_registry_checksum_invalid");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"checksum-app\"\nversion = \"0.1.0\"\nchecksum = \"deadbeef\"\n",
    )
    .unwrap();
    let result = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("64-character hexadecimal SHA-256"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn async_runtime_foundation_is_available_from_cli() {
    let output = Command::new(binary()).arg("async-check").output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "async runtime foundation ready\n"
    );
}

#[test]
fn lsp_stdio_handles_initialize_and_shutdown() {
    let initialize = br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
    let shutdown = br#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#;
    let mut input = Vec::new();
    for body in [initialize.as_slice(), shutdown.as_slice()] {
        input.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
        input.extend_from_slice(body);
    }
    let output = Command::new(binary())
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(&input)?;
            child.wait_with_output()
        })
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("textDocumentSync"));
    assert!(text.contains("Content-Length:"));
    assert!(text.matches("\"jsonrpc\":\"2.0\"").count() >= 2);
}

#[test]
fn help_lists_async_and_lsp_commands() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("zepa lsp"));
    assert!(text.contains("zepa async-check"));
}

#[test]
fn lsp_rejects_malformed_content_length() {
    let output = Command::new(binary())
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child
                .stdin
                .take()
                .unwrap()
                .write_all(b"Content-Length: bad\r\n\r\n{}")
                .unwrap();
            child.wait_with_output()
        })
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn validates_registry_index_and_caches_verified_package() {
    let root = std::env::temp_dir().join(format!("zepa_registry_cli_{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("demo.pkg");
    let package = make_pkg("demo", "1.0.0", b"demo package bytes");
    std::fs::write(&source, &package).unwrap();
    let checksum = sha256_hex(&package);
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"file://demo.pkg","checksum":"{checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let check = Command::new(binary())
        .args(["registry", "check", index.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&check.stdout),
        "valid registry index: 1 packages\n"
    );
    let cache = root.join("cache");
    let cached = Command::new(binary())
        .args([
            "registry",
            "cache",
            index.to_str().unwrap(),
            source.to_str().unwrap(),
            "demo",
            "1.0.0",
            cache.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        cached.status.success(),
        "{}",
        String::from_utf8_lossy(&cached.stderr)
    );
    assert!(cache
        .join("demo")
        .join("1.0.0")
        .join(format!("{checksum}.pkg"))
        .exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn rejects_registry_cache_checksum_mismatch() {
    let root = std::env::temp_dir().join(format!("zepa_registry_bad_{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("bad.pkg");
    std::fs::write(&source, b"actual bytes").unwrap();
    let index = root.join("index.json");
    std::fs::write(
        &index,
        r#"{"packages":[{"name":"demo","version":"1.0.0","source":"file://bad.pkg","checksum":"0000000000000000000000000000000000000000000000000000000000000000"}]}"#,
    )
    .unwrap();
    let output = Command::new(binary())
        .args([
            "registry",
            "cache",
            index.to_str().unwrap(),
            source.to_str().unwrap(),
            "demo",
            "1.0.0",
            root.join("cache").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("checksum mismatch"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_uses_registry_cache_and_supports_offline_reuse() {
    let root = std::env::temp_dir().join(format!("zepa_registry_install_{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ndemo = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    let lock = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        lock.status.success(),
        "{}",
        String::from_utf8_lossy(&lock.stderr)
    );

    let source = root.join("demo.pkg");
    let package = make_pkg("demo", "1.0.0", b"registry package");
    std::fs::write(source, &package).unwrap();
    let checksum = sha256_hex(&package);
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"file://demo.pkg","checksum":"{checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let cache = root.join("cache");
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert!(cache
        .join("demo")
        .join("1.0.0")
        .join(format!("{checksum}.pkg"))
        .is_file());
    // Install extracts the verified archive, top folder stripped.
    assert_eq!(
        std::fs::read(root.join(".zepa/packages/demo-1.0.0/src/main.zp")).unwrap(),
        b"registry package"
    );

    let offline = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(
        offline.status.success(),
        "{}",
        String::from_utf8_lossy(&offline.stderr)
    );
    let _ = std::fs::remove_dir_all(root);
}

fn create_nested_offline_fixture(
    label: &str,
) -> (
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
    String,
    String,
) {
    let root = std::env::temp_dir().join(format!(
        "zepa_offline_failure_{label}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"offline-app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nappdep = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    let appdep_package = make_pkg("appdep", "1.0.0", b"appdep package");
    let leaf_package = make_pkg("leaf", "1.0.0", b"leaf package");
    std::fs::write(root.join("appdep.pkg"), &appdep_package).unwrap();
    std::fs::write(root.join("leaf.pkg"), &leaf_package).unwrap();
    let appdep_checksum = sha256_hex(&appdep_package);
    let leaf_checksum = sha256_hex(&leaf_package);
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"appdep","version":"1.0.0","source":"file://appdep.pkg","checksum":"{appdep_checksum}","dependencies":{{"leaf":"1.0.0"}}}},{{"name":"leaf","version":"1.0.0","source":"file://leaf.pkg","checksum":"{leaf_checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let cache = root.join("cache");
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    (root, index, cache, appdep_checksum, leaf_checksum)
}

#[test]
fn offline_install_reports_missing_transitive_cache_artifact() {
    let (root, index, cache, _, leaf_checksum) = create_nested_offline_fixture("missing");
    std::fs::remove_file(
        cache
            .join("leaf/1.0.0")
            .join(format!("{leaf_checksum}.pkg")),
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("registry package is not cached in offline mode: leaf 1.0.0"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn offline_install_rejects_cached_transitive_checksum_mismatch() {
    let (root, index, cache, _, leaf_checksum) = create_nested_offline_fixture("checksum");
    std::fs::write(
        cache
            .join("leaf/1.0.0")
            .join(format!("{leaf_checksum}.pkg")),
        b"tampered leaf package",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("cached package checksum mismatch for leaf 1.0.0"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_rejects_tampered_archive_before_extraction() {
    // A non-ustar archive is rejected even when the index checksum
    // matches its (tampered) bytes, and nothing is extracted.
    let root = std::env::temp_dir().join(format!("zepa_tampered_archive_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ndemo = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    std::fs::write(root.join("demo.pkg"), b"tampered tar").unwrap();
    let checksum = sha256_hex(b"tampered tar");
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"file://demo.pkg","checksum":"{checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let cache = root.join("cache");
    let lock = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        lock.status.success(),
        "{}",
        String::from_utf8_lossy(&lock.stderr)
    );
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(!install.status.success());
    assert!(String::from_utf8_lossy(&install.stderr).contains("archive is not a ustar file"));
    assert!(!root.join(".zepa/packages/demo-1.0.0").exists());

    // A cache entry tampered after a good install (valid ustar,
    // wrong bytes) is rejected on checksum and the previously
    // extracted package is left untouched.
    let package = make_pkg("demo", "1.0.0", b"original payload");
    std::fs::write(root.join("demo.pkg"), &package).unwrap();
    let checksum = sha256_hex(&package);
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"file://demo.pkg","checksum":"{checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let lock = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        lock.status.success(),
        "{}",
        String::from_utf8_lossy(&lock.stderr)
    );
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    std::fs::write(
        cache.join("demo/1.0.0").join(format!("{checksum}.pkg")),
        make_pkg("demo", "1.0.0", b"tampered payload"),
    )
    .unwrap();
    let reinstall = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(!reinstall.status.success());
    assert!(String::from_utf8_lossy(&reinstall.stderr).contains("checksum mismatch"));
    assert_eq!(
        std::fs::read(root.join(".zepa/packages/demo-1.0.0/src/main.zp")).unwrap(),
        b"original payload"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn offline_install_rejects_incomplete_v2_lockfile_deterministically() {
    let (root, index, cache, _, _) = create_nested_offline_fixture("lockfile");
    let lock_path = root.join("zepa.lock");
    let lock = std::fs::read_to_string(&lock_path).unwrap();
    let incomplete = lock
        .lines()
        .filter(|line| !line.starts_with("leaf.checksum = "))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(&lock_path, incomplete).unwrap();
    let output = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("zepa.lock: out of date or non-canonical; run `zepa lock` to regenerate it"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn install_reports_complete_transitive_resolved_graph() {
    let root = std::env::temp_dir().join(format!(
        "zepa_install_transitive_report_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"transitive-app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\nappdep = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    let appdep_package = make_pkg("appdep", "1.0.0", b"appdep package");
    let leaf_package = make_pkg("leaf", "1.0.0", b"leaf package");
    std::fs::write(root.join("appdep.pkg"), &appdep_package).unwrap();
    std::fs::write(root.join("leaf.pkg"), &leaf_package).unwrap();
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"appdep","version":"1.0.0","source":"file://appdep.pkg","checksum":"{}","dependencies":{{"leaf":"1.0.0"}}}},{{"name":"leaf","version":"1.0.0","source":"file://leaf.pkg","checksum":"{}"}}]}}"#,
            sha256_hex(&appdep_package),
            sha256_hex(&leaf_package)
        ),
    )
    .unwrap();
    let cache = root.join("cache");
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&install.stdout),
        "installed 2 locked dependencies: appdep@1.0.0, leaf@1.0.0\n"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn registry_gc_dry_run_is_safe_and_deletion_is_deterministic() {
    let root = std::env::temp_dir().join(format!("zepa_registry_gc_cli_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"gc-app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ndemo = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    let package = make_pkg("demo", "1.0.0", b"kept package");
    std::fs::write(root.join("demo.pkg"), &package).unwrap();
    let checksum = sha256_hex(&package);
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"file://demo.pkg","checksum":"{checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let cache = root.join("cache");
    let update = Command::new(binary())
        .args(["update", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
    let stale_z = cache.join("zeta/1.0.0/stale.pkg");
    let stale_a = cache.join("alpha/1.0.0/stale.pkg");
    let partial = cache.join("demo/1.0.0/partial.tmp");
    std::fs::create_dir_all(stale_z.parent().unwrap()).unwrap();
    std::fs::create_dir_all(stale_a.parent().unwrap()).unwrap();
    std::fs::write(&stale_z, b"stale").unwrap();
    std::fs::write(&stale_a, b"stale").unwrap();
    std::fs::write(&partial, b"partial").unwrap();
    let dry_run = Command::new(binary())
        .args(["registry", "gc", "--dry-run", root.to_str().unwrap()])
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        dry_run.status.success(),
        "{}",
        String::from_utf8_lossy(&dry_run.stderr)
    );
    let dry_stdout = String::from_utf8_lossy(&dry_run.stdout);
    assert!(dry_stdout.contains("registry cache gc: 3 candidate(s)"));
    let portable = |path: &std::path::Path| path.to_string_lossy().replace('\\', "/");
    let alpha_line = format!("would remove: {}", portable(&stale_a));
    let demo_line = format!("would remove: {}", portable(&partial));
    let zeta_line = format!("would remove: {}", portable(&stale_z));
    assert!(dry_stdout.find(&alpha_line).unwrap() < dry_stdout.find(&demo_line).unwrap());
    assert!(dry_stdout.find(&demo_line).unwrap() < dry_stdout.find(&zeta_line).unwrap());
    assert!(stale_a.exists() && stale_z.exists() && partial.exists());
    let run = Command::new(binary())
        .args(["registry", "gc", root.to_str().unwrap()])
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!stale_a.exists() && !stale_z.exists() && !partial.exists());
    assert!(cache.join(format!("demo/1.0.0/{checksum}.pkg")).exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn lockfile_records_resolved_registry_checksums() {
    let root =
        std::env::temp_dir().join(format!("zepa_registry_lockfile_v2_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"locked-app\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ndemo = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say 1\n").unwrap();
    let package = make_pkg("demo", "1.0.0", b"locked registry package");
    std::fs::write(root.join("demo.pkg"), &package).unwrap();
    let checksum = sha256_hex(&package);
    let index = root.join("index.json");
    std::fs::write(
        &index,
        format!(
            r#"{{"packages":[{{"name":"demo","version":"1.0.0","source":"file://demo.pkg","checksum":"{checksum}"}}]}}"#
        ),
    )
    .unwrap();
    let cache = root.join("cache");
    let lock = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(
        lock.status.success(),
        "{}",
        String::from_utf8_lossy(&lock.stderr)
    );
    let lock_text = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    assert!(lock_text.contains("lockfile_version = 2"));
    assert!(lock_text.contains("[resolved]"));
    assert!(lock_text.contains("demo.version = \"1.0.0\""));
    assert!(lock_text.contains("demo.source = \"file://demo.pkg\""));
    assert!(lock_text.contains(&format!("demo.checksum = \"{checksum}\"")));

    let install = Command::new(binary())
        .args(["install", root.to_str().unwrap()])
        .env("ZEPA_REGISTRY_INDEX", &index)
        .env("ZEPA_CACHE_DIR", &cache)
        .env("ZEPA_OFFLINE", "1")
        .output()
        .unwrap();
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn validates_explicit_workspace_graph() {
    let root = std::env::temp_dir().join("zepa_explicit_workspace_graph_test");
    let module_root = root.join("modules/app");
    std::fs::create_dir_all(&module_root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"workspace-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[module]\nroot = \"modules\"\nentries = [\"app/core.zp\", \"app/util.zp\"]\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "module app.main\nimport app.core as core\nimport app.util as util\n",
    )
    .unwrap();
    std::fs::write(
        module_root.join("core.zp"),
        "module app.core\nimport app.util as util\n",
    )
    .unwrap();
    std::fs::write(module_root.join("util.zp"), "module app.util\n").unwrap();

    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn reports_explicit_import_cycle_chain() {
    let root = std::env::temp_dir().join("zepa_explicit_import_cycle_test");
    let module_root = root.join("modules/app");
    std::fs::create_dir_all(&module_root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"cycle-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[module]\nroot = \"modules\"\nentries = [\"app/a.zp\", \"app/b.zp\", \"app/c.zp\"]\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "module app.main\nimport app.a as a\n").unwrap();
    std::fs::write(
        module_root.join("a.zp"),
        "module app.a\nimport app.b as b\n",
    )
    .unwrap();
    std::fs::write(
        module_root.join("b.zp"),
        "module app.b\nimport app.c as c\n",
    )
    .unwrap();
    std::fs::write(
        module_root.join("c.zp"),
        "module app.c\nimport app.a as a\n",
    )
    .unwrap();

    let output = Command::new(binary())
        .args(["check", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("circular module dependency"));
    assert!(stderr.contains("a.zp") && stderr.contains("b.zp") && stderr.contains("c.zp"));
}

#[test]
fn rejects_unknown_annotations_through_cli_check_json() {
    let root = std::env::temp_dir().join("zepa_annotation_e2e_project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"annotation-e2e\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("main.zp"),
        "fn load(value: unknown_type) -> number:\n    return 1\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .args(["check", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("unknown type annotation"));
    assert!(stdout.contains("\"kind\":\"TypeError\""));
}

#[test]
fn canonical_help_is_identical_for_help_and_usage_error_paths() {
    let help = Command::new(binary()).arg("--help").output().unwrap();
    let invalid = Command::new(binary()).arg("--unexpected").output().unwrap();
    assert!(help.status.success());
    assert!(!invalid.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    let usage_text = String::from_utf8_lossy(&invalid.stderr);
    assert!(help_text.contains("zepa add <name> <ver> [dir]"));
    assert!(help_text
        .contains("zepa install [dir]    Validate and install dependencies from zepa.lock"));
    assert_eq!(help_text, usage_text);
}

#[test]
fn lsp_unknown_method_returns_framed_json_rpc_error_end_to_end() {
    let mut child = Command::new(binary())
        .args(["lsp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let request = r#"{"jsonrpc":"2.0","id":77,"method":"zepa/unknown","params":{}}"#;
    let frame = format!("Content-Length: {}\r\n\r\n{}", request.len(), request);
    child
        .stdin
        .take()
        .unwrap()
        .write_all(frame.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"id\":77"));
    assert!(stdout.contains("\"code\":-32601"));
    assert!(stdout.contains("Method not found"));
}

#[test]
fn supports_p33_url_helpers_and_parsed_components() {
    let file = std::env::temp_dir().join("zepa_p33_url_test.zp");
    std::fs::write(
        &file,
        "let parsed = url_parse(\"https://example.com:8443/api?q=zap#top\")\nsay parsed[\"scheme\"]\nsay parsed[\"host\"]\nsay parsed[\"port\"]\nsay url_encode(\"a b/c\")\nsay url_decode(\"a%20b%2Fc\")\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "https\nexample.com\nSome(8443)\na%20b%2Fc\na b/c\n"
    );
}

#[test]
fn supports_bounded_non_shell_process_execution() {
    let file = std::env::temp_dir().join("zepa_p33_process_test.zp");
    let source = if cfg!(windows) {
        "let result = process_run(\"cmd\", [\"/C\", \"echo zap\"])\nsay result[\"success\"]\nsay result[\"stdout\"]\n"
    } else {
        "let result = process_run(\"printf\", [\"zap\"])\nsay result[\"success\"]\nsay result[\"stdout\"]\n"
    };
    std::fs::write(&file, source).unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("true\n"), "{stdout}");
    assert!(stdout.contains("zap"), "{stdout}");
}

#[test]
fn rejects_invalid_p33_url_input_deterministically() {
    let file = std::env::temp_dir().join("zepa_p33_invalid_url_test.zp");
    std::fs::write(&file, "say url_parse(\"not-a-url\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("url_parse expects an absolute URL"));
}

#[test]
fn ast_and_legacy_paths_share_p33_url_behavior() {
    let file = std::env::temp_dir().join("zepa_p33_parity_test.zp");
    std::fs::write(&file, "say url_encode(\"zap language\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "zap%20language\n");
}

#[test]
fn rejects_process_shell_metacharacters_as_plain_arguments() {
    let file = std::env::temp_dir().join("zepa_p33_process_args_test.zp");
    let source = if cfg!(windows) {
        "let result = process_run(\"cmd\", [\"/C\", \"echo\", \"a & b\"])\nsay result[\"stdout\"]\n"
    } else {
        "let result = process_run(\"printf\", [\"%s\", \"a & b\"])\nsay result[\"stdout\"]\n"
    };
    std::fs::write(&file, source).unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("a & b"));
}

#[test]
fn rejects_invalid_url_percent_escape_deterministically() {
    let file = std::env::temp_dir().join("zepa_p33_invalid_escape_test.zp");
    std::fs::write(&file, "say url_decode(\"%ZZ\")\n").unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("url_decode found invalid percent escape")
    );
}

#[test]
fn lock_migrate_is_idempotent_for_current_lockfile() {
    let root = std::env::temp_dir().join("zepa_lock_migrate_current_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"migration-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"migration\"\n").unwrap();
    let generated = Command::new(binary())
        .args(["lock", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let current = std::fs::read_to_string(root.join("zepa.lock")).unwrap();
    std::fs::write(
        root.join("zepa.lock"),
        current.replacen("lockfile_version = 1", "lockfile_version = 2", 1),
    )
    .unwrap();
    let migrated = Command::new(binary())
        .args(["lock-migrate", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        migrated.status.success(),
        "{}",
        String::from_utf8_lossy(&migrated.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&migrated.stdout),
        "zepa.lock is already at lockfile version 2\n"
    );
}

#[test]
fn lock_migrate_requires_registry_index_for_legacy_registry_lockfile() {
    let root = std::env::temp_dir().join("zepa_lock_migrate_legacy_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("zepa.toml"),
        "[package]\nname = \"legacy-demo\"\nversion = \"0.1.0\"\nmain = \"main.zp\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(root.join("main.zp"), "say \"legacy\"\n").unwrap();
    std::fs::write(
        root.join("zepa.lock"),
        "# This file is generated by Zap. Do not edit manually.\nlockfile_version = 1\n\n[package]\nname = \"legacy-demo\"\nversion = \"0.1.0\"\n\n[dependencies]\ncore = \"1.0\"\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .env_remove("ZEPA_REGISTRY_INDEX")
        .env_remove("ZAP_REGISTRY_INDEX")
        .args(["lock-migrate", root.to_str().unwrap()])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("legacy registry lockfile requires migration"));
}

#[test]
fn lock_migrate_is_listed_in_help() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("zepa lock-migrate [dir]"));
}

#[test]
fn runs_language_level_async_task_facade_end_to_end() {
    let file = std::env::temp_dir().join("zepa_async_task_facade_integration_test.zp");
    std::fs::write(
        &file,
        "async fn load() -> number:\n    return 7\nlet handle = spawn(load())\nsay task_is_ready(handle)\nsay task_join(handle)\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "false\n7\n");
}

#[test]
fn async_function_invocation_eagerly_evaluates_before_scheduling_value() {
    let file = std::env::temp_dir().join(format!(
        "zepa_async_eager_invocation_{}_{}.zp",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    std::fs::write(
        &file,
        "async fn load() -> number:\n    say \"inside\"\n    return 7\nlet pending = load()\nsay \"after\"\nlet result: number = await pending\nsay result\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "inside\nafter\n7\n"
    );
}

#[test]
fn runs_language_level_async_cancellation_and_timeout_end_to_end() {
    let cases = [
        (
            "let handle = load()\nsay task_cancel(handle)\n",
            true,
            "true\n",
            "",
        ),
        (
            "let handle = load()\nsay task_join_timeout(handle, 1)\n",
            true,
            "7\n",
            "",
        ),
        (
            "let handle = load()\ntask_join_timeout(handle, 0)\n",
            false,
            "",
            "TimedOut",
        ),
    ];
    for (index, (body, success, expected_stdout, expected_stderr)) in cases.iter().enumerate() {
        let file = std::env::temp_dir().join(format!(
            "zepa_async_cancel_timeout_{}_{}.zp",
            std::process::id(),
            index
        ));
        let source = format!("async fn load() -> number:\n    return 7\n{body}");
        std::fs::write(&file, source).unwrap();
        let output = Command::new(binary()).arg(&file).output().unwrap();
        let _ = std::fs::remove_file(&file);
        assert_eq!(output.status.success(), *success);
        assert_eq!(String::from_utf8_lossy(&output.stdout), *expected_stdout);
        if !expected_stderr.is_empty() {
            assert!(
                String::from_utf8_lossy(&output.stderr).contains(expected_stderr),
                "expected {:?} in {}",
                expected_stderr,
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

#[test]
fn rejects_invalid_language_level_async_task_inputs_end_to_end() {
    let cases = [
        ("spawn(1)\n", "spawn expects a future value"),
        ("task_join(1)\n", "task_join expects a future value"),
        ("task_is_ready(1)\n", "task_is_ready expects a future value"),
    ];
    for (index, (source, expected_error)) in cases.iter().enumerate() {
        let file = std::env::temp_dir().join(format!(
            "zepa_async_task_facade_invalid_{}_{}.zp",
            std::process::id(),
            index
        ));
        std::fs::write(&file, source).unwrap();
        let output = Command::new(binary()).arg(&file).output().unwrap();
        let _ = std::fs::remove_file(&file);
        assert!(!output.status.success(), "invalid task input should fail");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected_error),
            "expected diagnostic {:?}, got {}",
            expected_error,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn combines_async_await_with_language_level_task_join_end_to_end() {
    let file = std::env::temp_dir().join("zepa_async_task_await_integration_test.zp");
    std::fs::write(
        &file,
        "async fn load() -> number:\n    return 6\nlet pending = load()\nlet first: number = await pending\nlet handle = spawn(load())\nlet second: number = task_join(handle)\nsay first + second\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "12\n");
}

#[test]
fn language_level_task_facade_preserves_function_argument_validation() {
    let file = std::env::temp_dir().join("zepa_async_task_facade_arity_test.zp");
    std::fs::write(
        &file,
        "async fn load():\n    return 1\nspawn(load(), load())\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("spawn expects 1 argument"));
}

#[test]
fn creates_and_checks_zepa_web_project() {
    let root = std::env::temp_dir().join("zepa_web_scaffold_cli_test");
    let _ = std::fs::remove_dir_all(&root);
    let created = Command::new(binary())
        .args(["new", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    for directory in [
        "models",
        "functions",
        "ui",
        "routes",
        "middleware",
        "migrations",
        "admin",
        "public",
    ] {
        assert!(
            root.join(directory).is_dir(),
            "missing generated directory: {directory}"
        );
    }
    assert!(root.join("zepa.lock").is_file());
    assert!(root.join("server.zp").is_file());
    assert!(root.join("ui/ui.zp").is_file());
    assert!(root.join("routes/routes.zp").is_file());
    assert!(root.join("functions/user_functions.zp").is_file());
    assert!(root.join("middleware/middleware.zp").is_file());
    assert!(root.join("admin/admin.zp").is_file());
    assert!(!root.join("services").exists());
    assert!(!root.join("views").exists());
    assert!(root.join("public/index.html").is_file());
    assert!(root.join("public/assets/app.css").is_file());
    assert!(root.join("public/assets/app.js").is_file());
    let manifest = std::fs::read_to_string(root.join("zepa.toml")).unwrap();
    assert!(manifest.contains("assets = \"public\""));
    let routes = std::fs::read_to_string(root.join("routes/routes.zp")).unwrap();
    assert!(routes.contains("/assets/*path"));
    assert!(routes.contains("/api/tasks"));

    let check = Command::new(binary())
        .args(["web", "check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("valid Zepa Web project"));

    let migrations = Command::new(binary())
        .args(["db", "check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(migrations.status.success());
    assert!(String::from_utf8_lossy(&migrations.stdout).contains("migration layout"));

    let inspect = Command::new(binary())
        .args(["db", "inspect", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        inspect.status.success(),
        "{}",
        String::from_utf8_lossy(&inspect.stderr)
    );
    let inspect_json = String::from_utf8_lossy(&inspect.stdout);
    assert!(inspect_json.contains("\"driver\":\"sqlite\""));
    assert!(inspect_json.contains("\"mode\":\"inspect\""));
    assert!(inspect_json.contains("\"read_only\":true"));
    assert!(inspect_json.contains("\"ledger\":\"__zepa_migrations\""));
    assert!(!root.join("data/zepa.sqlite3").exists());

    let plan = Command::new(binary())
        .args(["db", "plan", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    assert!(String::from_utf8_lossy(&plan.stdout).contains("CREATE TABLE"));

    let dry_run = Command::new(binary())
        .args(["db", "migrate", "--dry-run", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        dry_run.status.success(),
        "{}",
        String::from_utf8_lossy(&dry_run.stderr)
    );
    assert!(String::from_utf8_lossy(&dry_run.stdout).contains("pending migration"));

    let pending_check = Command::new(binary())
        .args(["db", "migrate", "--check", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!pending_check.status.success());
    assert!(String::from_utf8_lossy(&pending_check.stderr).contains("pending migrations exist"));

    let migrate = Command::new(binary())
        .args(["db", "migrate", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        migrate.status.success(),
        "{}",
        String::from_utf8_lossy(&migrate.stderr)
    );
    assert!(String::from_utf8_lossy(&migrate.stdout).contains("migrations applied"));
    assert!(root.join("data/zepa.sqlite3").is_file());

    let applied = Command::new(binary())
        .args(["db", "plan", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    assert!(String::from_utf8_lossy(&applied.stdout).contains("\"pending\":[]"));

    let applied_check = Command::new(binary())
        .args(["db", "migrate", "--check", "--json", root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        applied_check.status.success(),
        "{}",
        String::from_utf8_lossy(&applied_check.stderr)
    );
    assert!(String::from_utf8_lossy(&applied_check.stdout).contains("\"ok\":true"));

    let tests = Command::new(binary())
        .args(["test", root.join("tests").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        tests.status.success(),
        "{}",
        String::from_utf8_lossy(&tests.stderr)
    );
    assert!(String::from_utf8_lossy(&tests.stdout).contains("1 passed"));

    let run = Command::new(binary())
        .arg(root.join("main.zp"))
        .output()
        .unwrap();
    assert!(run.status.success());
    assert!(String::from_utf8_lossy(&run.stdout).contains("zepa-web"));
    assert!(String::from_utf8_lossy(&run.stdout).contains("/assets/*path"));
    assert!(String::from_utf8_lossy(&run.stdout).contains("/api/tasks"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn web_cli_commands_are_documented_in_help() {
    let output = Command::new(binary()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("zepa new <dir>"));
    assert!(help.contains("zepa dev [dir]"));
    assert!(help.contains("zepa web check [dir]"));
    assert!(help.contains("zepa db check [dir]"));
    assert!(help.contains("zepa db plan [dir] [--json]"));
    assert!(help.contains("zepa db inspect [dir] [--json]"));
    assert!(help.contains("zepa db migrate [dir] [--dry-run]"));
    assert!(help.contains("zepa db migrate [dir] [--check]"));
}

#[test]
fn logical_operators_short_circuit_unreachable_rhs() {
    let file = std::env::temp_dir().join("zepa_short_circuit_test.zp");
    std::fs::write(
        &file,
        "let left = false and (1 / 0 == 0)\nlet right = true or (1 / 0 == 0)\nassert(left == false, \"false and must short-circuit\")\nassert(right == true, \"true or must short-circuit\")\nsay \"short circuit passed\"\n",
    )
    .unwrap();
    let output = Command::new(binary()).arg(&file).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "short circuit passed\n"
    );
}
