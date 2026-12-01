//! Process fixtures use the test executable itself, never external services.
#![cfg(unix)]
use std::{
    fs,
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
fn helper_process() {
    let Ok(mode) = std::env::var("UBE_RUN_FIXTURE") else {
        return;
    };
    let root = std::env::var("UBE_RUN_ROOT").unwrap();
    fs::write(
        Path::new(&root).join(format!("{mode}.pid")),
        std::process::id().to_string(),
    )
    .unwrap();
    match mode.as_str() {
        "early" => std::process::exit(17),
        "listener" | "brief" | "stubborn" => {
            if mode == "stubborn" {
                unsafe {
                    libc::signal(libc::SIGTERM, libc::SIG_IGN);
                }
            }
            let listener = TcpListener::bind(std::env::var("UBE_RUN_ADDRESS").unwrap()).unwrap();
            fs::write(Path::new(&root).join("listening"), "yes").unwrap();
            if mode == "brief" {
                thread::sleep(Duration::from_millis(600));
                std::process::exit(19);
            }
            loop {
                let _ = listener.accept();
            }
        }
        _ => loop {
            thread::sleep(Duration::from_millis(100));
        },
    }
}
struct Fixture {
    dir: tempfile::TempDir,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("ube project spaces ")
            .tempdir()
            .unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::create_dir(dir.path().join("bin")).unwrap();
        fs::create_dir(dir.path().join("work")).unwrap();
        fs::write(dir.path().join("src/App.ube"), "class App { start() {} }").unwrap();
        let compiler = dir.path().join("bin/clang");
        fs::write(
            &compiler,
            "#!/bin/sh\ncp \"$UBE_RUN_ROOT/program\" \"$3\"\nchmod +x \"$3\"\n",
        )
        .unwrap();
        fs::set_permissions(&compiler, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            dir.path().join("program"),
            "#!/bin/sh\nprintf '%s\\n' \"$PWD\" \"$@\"\nexit 23\n",
        )
        .unwrap();
        let f = Self { dir };
        f.manifest("");
        f
    }
    fn root(&self) -> &Path {
        self.dir.path()
    }
    fn manifest(&self, extra: &str) {
        fs::write(self.root().join("ube.toml"), format!("[package]\nname = 'fixture'\nversion = '1'\n[build]\nentry = 'src/App.ube'\n{extra}")).unwrap();
    }
    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ube-compiler"));
        let mut paths = vec![self.root().join("bin")];
        paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        cmd.args(args)
            .current_dir(self.root())
            .env("PATH", std::env::join_paths(paths).unwrap())
            .env("UBE_RUN_ROOT", self.root())
            .env("TMPDIR", self.root().join("work"))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }
    fn run(&self, args: &[&str]) -> Output {
        let mut child = self.cmd(args).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if child.try_wait().unwrap().is_some() {
                let output = child.wait_with_output().unwrap();
                assert_eq!(
                    fs::read_dir(self.root().join("work")).unwrap().count(),
                    0,
                    "temporary artifacts survived"
                );
                return output;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                panic!("runner hung");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    fn companion(&self, name: &str, mode: &str, ready: &str) -> String {
        format!("\n[[run.companions]]\nname = '{name}'\ncommand = [{}, '--exact', 'helper_process', '--nocapture']\nenv = {{ UBE_RUN_FIXTURE = '{mode}' }}\n{ready}\n", serde_json::to_string(&std::env::current_exe().unwrap().to_string_lossy()).unwrap())
    }
    fn dead(&self, mode: &str) {
        let pid: i32 = fs::read_to_string(self.root().join(format!("{mode}.pid")))
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1, "fixture {pid} survived");
    }
}
fn error(output: Output, expected: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn address() -> String {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string()
}
#[test]
fn directories_defaults_spaces_arguments_and_source_compatibility() {
    let f = Fixture::new();
    for args in [
        vec!["run"],
        vec!["run", "."],
        vec!["run", f.root().to_str().unwrap()],
    ] {
        let mut args = args;
        args.extend(["--", "two words", "", "--flag"]);
        let out = f.run(&args);
        assert_eq!(
            out.status.code(),
            Some(23),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("{}\ntwo words\n\n--flag\n", f.root().display())
        );
    }
    f.manifest("[[run.tasks]]\nname='fail'\ncommand=['false']");
    assert_eq!(f.run(&["run", "src/App.ube"]).status.code(), Some(23));
    assert_eq!(f.run(&["run", ".", "--app-only"]).status.code(), Some(23));
    let out = f
        .cmd(&["run"])
        .current_dir(f.root().join("src"))
        .output()
        .unwrap();
    error(out, "Prerequisite task 'fail'");
}
#[test]
fn invalid_manifests_and_entries() {
    let f = Fixture::new();
    fs::remove_file(f.root().join("ube.toml")).unwrap();
    error(f.run(&["run", "."]), "No Ube manifest");
    fs::write(f.root().join("ube.toml"), "[broken").unwrap();
    error(f.run(&["run", "."]), "ube.toml");
    f.manifest("");
    fs::remove_file(f.root().join("src/App.ube")).unwrap();
    error(f.run(&["run", "."]), "set [build].entry");
    fs::write(
        f.root().join("ube.toml"),
        "[package]\nname='a'\nversion='1'\n[build]\nentry='../Outside.ube'",
    )
    .unwrap();
    error(f.run(&["run", "."]), "relative .ube path");
    error(f.run(&["run", "missing"]), "missing");
}
#[test]
fn env_precedence_task_order_cwd_and_failure() {
    let f = Fixture::new();
    fs::write(
        f.root().join(".env"),
        "A=dotenv\nB=dotenv\nC='space value'\n",
    )
    .unwrap();
    f.manifest(
        r#"
[run]
env_files = [{path='.missing', optional=true}, {path='.env'}]
env = { B='manifest', ROOT='${project}' }
[[run.tasks]]
name='one'
command=['sh', '-c', 'printf "%s|%s|%s|%s|%s" "$A" "$B" "$C" "$ROOT" "$PWD" > "$ROOT/result"']
cwd='src'
env={ B='task' }
[[run.tasks]]
name='two'
command=['sh', '-c', 'test -f result && printf second >> result']
[[run.tasks]]
name='fails'
command=['sh', '-c', 'exit 7']
[[run.tasks]]
name='never'
command=['touch', 'unexpected']
"#,
    );
    error(
        f.cmd(&["run", "."]).env("A", "inherited").output().unwrap(),
        "Prerequisite task 'fails' failed",
    );
    assert_eq!(
        fs::read_to_string(f.root().join("result")).unwrap(),
        format!(
            "inherited|task|space value|{}|{}/srcsecond",
            f.root().display(),
            f.root().display()
        )
    );
    assert!(!f.root().join("unexpected").exists());
    f.manifest("[run]\nenv_files=[{path='missing'}]");
    error(f.run(&["run"]), "Environment file");
    fs::write(f.root().join(".env"), "SECRET=$(touch unexpected)").unwrap();
    f.manifest("[run]\nenv_files=[{path='.env'}]");
    let out = f.run(&["run"]);
    assert!(!String::from_utf8_lossy(&out.stderr).contains("touch unexpected"));
    error(out, "Unsupported dotenv syntax");
}
#[test]
fn readiness_and_application_exit_cleanup() {
    let f = Fixture::new();
    let addr = address();
    f.manifest(&format!(
        "[run]\nenv={{UBE_RUN_ADDRESS='{addr}'}}\n{}",
        f.companion(
            "verifier",
            "listener",
            &format!("ready={{tcp='{addr}', timeout_ms=3000}}")
        )
    ));
    let out = f.run(&["run", "."]);
    assert_eq!(
        out.status.code(),
        Some(23),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(f.root().join("listening").exists());
    f.dead("listener");
}
#[test]
fn early_exit_timeout_and_partial_startup_cleanup() {
    for mode in ["early", "idle"] {
        let f = Fixture::new();
        let addr = address();
        let unused = address();
        f.manifest(&format!(
            "[run]\nenv={{UBE_RUN_ADDRESS='{addr}'}}\n{}{}",
            f.companion(
                "first",
                "listener",
                &format!("ready={{tcp='{addr}', timeout_ms=3000}}")
            ),
            f.companion(
                "second",
                mode,
                &format!("ready={{tcp='{unused}', timeout_ms=200}}")
            )
        ));
        error(
            f.run(&["run"]),
            if mode == "early" {
                "exited unexpectedly"
            } else {
                "timed out"
            },
        );
        f.dead("listener");
        f.dead(mode);
    }
}
#[test]
fn companion_exit_and_sigterm_stop_application_and_descendants() {
    for signal in [0, libc::SIGINT, libc::SIGTERM] {
        let f = Fixture::new();
        let addr = address();
        fs::write(f.root().join("program"), "#!/bin/sh\necho $$ > \"$UBE_RUN_ROOT/app.pid\"\nsleep 100 &\necho $! > \"$UBE_RUN_ROOT/descendant.pid\"\nwait\n").unwrap();
        let mode = if signal != 0 { "listener" } else { "brief" };
        f.manifest(&format!(
            "[run]\nshutdown_timeout_ms=100\nenv={{UBE_RUN_ADDRESS='{addr}'}}\n{}",
            f.companion(
                "verifier",
                mode,
                &format!("ready={{tcp='{addr}', timeout_ms=3000}}")
            )
        ));
        let mut child = f.cmd(&["run"]).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !f.root().join("descendant.pid").exists() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
        if signal != 0 {
            unsafe {
                libc::kill(child.id() as i32, signal);
            }
        }
        while child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(if signal != 0 { 128 + signal } else { 1 })
        );
        f.dead(mode);
        // Descendants may briefly remain as zombies until the host init reaps them.
        for name in ["app", "descendant"] {
            let pid = fs::read_to_string(f.root().join(format!("{name}.pid"))).unwrap();
            let stat = fs::read_to_string(format!("/proc/{}/stat", pid.trim())).unwrap_or_default();
            assert!(
                stat.is_empty() || stat.contains(") Z "),
                "{name} still running: {stat}"
            );
        }
    }
}

#[test]
fn build_does_not_run_startup_and_default_entry_works() {
    let f = Fixture::new();
    fs::write(f.root().join(".gitignore"), ".build/\n").unwrap();
    fs::write(f.root().join("ube.toml"), "[package]\nname='fixture'\nversion='1'\n[run]\nenv_files=[{path='missing-required-env'}]\n[[run.tasks]]\nname='fail'\ncommand=['false']").unwrap();
    let out = f.run(&["build"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    fs::write(
        f.root().join("ube.toml"),
        "[package]\nname='fixture'\nversion='1'\n[run]\ncwd='src'",
    )
    .unwrap();
    let out = f.run(&["run"]);
    assert_eq!(out.status.code(), Some(23));
    assert!(
        String::from_utf8_lossy(&out.stdout).starts_with(&format!("{}/src\n", f.root().display()))
    );
}

#[test]
fn later_spawn_and_compile_failures_clean_up_ready_companions() {
    for compilation in [false, true] {
        let f = Fixture::new();
        let addr = address();
        let mut config = format!(
            "[run]\nenv={{UBE_RUN_ADDRESS='{addr}'}}\n{}",
            f.companion(
                "first",
                "listener",
                &format!("ready={{tcp='{addr}', timeout_ms=3000}}")
            )
        );
        if compilation {
            fs::write(
                f.root().join("src/App.ube"),
                "class App { broken syntax !!! }",
            )
            .unwrap();
        } else {
            config.push_str(
                "\n[[run.companions]]\nname='missing'\ncommand=['/no-such-ube-helper']\n",
            );
        }
        f.manifest(&config);
        let out = f.run(&["run"]);
        assert_eq!(out.status.code(), Some(1));
        f.dead("listener");
    }
}

#[test]
fn graceful_shutdown_is_bounded_for_uncooperative_companion() {
    let f = Fixture::new();
    let addr = address();
    f.manifest(&format!(
        "[run]\nshutdown_timeout_ms=100\nenv={{UBE_RUN_ADDRESS='{addr}'}}\n{}",
        f.companion(
            "stubborn",
            "stubborn",
            &format!("ready={{tcp='{addr}', timeout_ms=3000}}")
        )
    ));
    let start = Instant::now();
    assert_eq!(f.run(&["run"]).status.code(), Some(23));
    assert!(start.elapsed() < Duration::from_secs(5));
    f.dead("stubborn");
}
