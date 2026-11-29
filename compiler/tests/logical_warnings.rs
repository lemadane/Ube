use std::{fs, process::Command};

#[test]
fn logical_warnings_do_not_fail_cli_commands() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join(".gitignore"), ".build/\n").unwrap();
    let entry = directory.path().join("App.ube");
    let body = "if true and true and true and true { print('ok') }";
    fs::write(&entry, format!("class App {{ start() {{ {body} }} }}")).unwrap();
    for command in ["check", "build", "run", "test"] {
        if command == "test" {
            fs::write(&entry, format!("class App {{ testLogic() {{ {body} }} }}")).unwrap();
        }
        let mut process = Command::new(env!("CARGO_BIN_EXE_ube-compiler"));
        process
            .current_dir(directory.path())
            .arg(command)
            .arg(&entry);
        if command == "build" {
            process.arg("-o").arg(directory.path().join("app"));
        }
        let output = process.output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{command}: {stderr}\n{stdout}");
        assert_eq!(
            stderr.matches("extract this logic into a method").count(),
            1,
            "{command}: {stderr}"
        );
        if command == "run" {
            assert_eq!(stdout.trim(), "ok");
        }
    }
}

#[test]
fn logical_warning_threshold_grouping_and_separate_expressions() {
    use ube_compiler::diagnostics::DiagnosticLevel;
    use ube_compiler::{Lexer, Parser, TypeChecker};

    for (body, expected) in [
        ("final value = true and false or true", 0),
        ("final value = true and true and true and true", 1),
        ("final value = true or false or false or false or false", 1),
        ("final value = (true and false) or (true and false)", 1),
        ("final value = not (true and true and true and true)", 1),
        (
            "final a = true and true and true and true final b = false or false or false or false",
            2,
        ),
    ] {
        let source = format!("class App {{ start() {{ {body} }} }}");
        let mut parser = Parser::new(Lexer::new(&source));
        let program = parser.parse_program();
        assert!(parser.diagnostics.is_empty());
        let mut checker = TypeChecker::new();
        assert!(
            checker.check_program(&program),
            "{body}: {:?}",
            checker.diagnostics
        );
        assert_eq!(checker.diagnostics.len(), expected, "{body}");
        assert!(checker
            .diagnostics
            .iter()
            .all(|d| d.level == DiagnosticLevel::Warning && d.span.is_some()));
        // Reusing a checker must not accumulate warnings across compilations.
        assert!(checker.check_program(&program));
        assert_eq!(checker.diagnostics.len(), expected);
    }
}

#[test]
fn real_errors_still_fail_when_a_warning_is_present() {
    let directory = tempfile::tempdir().unwrap();
    let entry = directory.path().join("App.ube");
    fs::write(
        &entry,
        "class App { start() { final value = true and true and true and 42 } }",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ube-compiler"))
        .arg("check")
        .arg(&entry)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[warning]"), "{stderr}");
    assert!(stderr.contains("requires Bool operands"), "{stderr}");
}

#[test]
fn test_runner_emits_shared_source_warning_once() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join(".gitignore"), ".build/\n").unwrap();
    let entry = directory.path().join("LogicTests.ube");
    fs::write(
        &entry,
        r#"
        class LogicTests {
            bool condition() { return true and true and true and true }
            testFirst() { Testicle.isTrue(this.condition()) }
            testSecond() { Testicle.isTrue(this.condition()) }
        }
    "#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ube-compiler"))
        .current_dir(directory.path())
        .arg("test")
        .arg(&entry)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stderr}\n{stdout}");
    assert_eq!(
        stderr.matches("extract this logic into a method").count(),
        1,
        "{stderr}"
    );
    assert!(
        stdout.contains("PASS") && stdout.contains("testSecond"),
        "{stdout}"
    );
}
