//! Development-only project runner. Builds and direct source runs do not enter here.
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    net::{SocketAddr, TcpStream},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicI32, Ordering},
    thread,
    time::{Duration, Instant},
};
use ube_compiler::project;
type Result<T> = std::result::Result<T, String>;
type Environment = BTreeMap<OsString, OsString>;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Run {
    env_files: Vec<EnvFile>,
    env: BTreeMap<String, String>,
    cwd: Option<String>,
    tasks: Vec<Task>,
    companions: Vec<Task>,
    shutdown_timeout_ms: Option<u64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvFile {
    path: String,
    #[serde(default)]
    optional: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    name: String,
    command: Vec<String>,
    cwd: Option<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    ready: Option<Ready>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ready {
    tcp: SocketAddr,
    timeout_ms: u64,
}

fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
fn dotenv(text: &str) -> Result<BTreeMap<String, String>> {
    let mut values = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parse = || -> Option<(String, String)> {
            let (key, value) = line.split_once('=')?;
            let key = key.trim();
            let value = value.trim();
            if !valid_key(key) {
                return None;
            }
            let value = if value.starts_with(['\'', '"']) {
                let quote = value.chars().next()?;
                let inside = value.strip_prefix(quote)?.strip_suffix(quote)?;
                if inside.contains(quote) {
                    return None;
                }
                inside
            } else {
                if value.contains(char::is_whitespace) || value.contains(['#', '\'', '"', ';']) {
                    return None;
                }
                value
            };
            if value.contains(['$', '`', '\\', '\0']) {
                return None;
            }
            Some((key.into(), value.into()))
        };
        let (key, value) = parse().ok_or_else(|| {
            format!(
                "Unsupported dotenv syntax at line {} (expected literal KEY=value)",
                index + 1
            )
        })?;
        values.insert(key, value);
    }
    Ok(values)
}
fn overrides(
    environment: &mut Environment,
    values: &BTreeMap<String, String>,
    root: &Path,
) -> Result<()> {
    for (key, value) in values {
        if !valid_key(key) || value.contains('\0') {
            return Err("Invalid environment key or NUL value".into());
        }
        // Only this fixed token is expanded; no shell or environment evaluation.
        environment.insert(
            key.into(),
            value.replace("${project}", &root.to_string_lossy()).into(),
        );
    }
    Ok(())
}
fn environment(config: &Run, root: &Path) -> Result<Environment> {
    let mut result = Environment::new();
    for file in &config.env_files {
        let path = root.join(&file.path);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if file.optional && e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("Environment file {}: {e}", path.display())),
        };
        let values = dotenv(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        result.extend(values.into_iter().map(|(k, v)| (k.into(), v.into())));
    }
    result.extend(env::vars_os());
    overrides(&mut result, &config.env, root)?;
    Ok(result)
}

static SIGNAL: AtomicI32 = AtomicI32::new(0);
#[cfg(unix)]
extern "C" fn handle_signal(signal: i32) {
    SIGNAL.store(signal, Ordering::SeqCst);
}
struct Signals;
impl Signals {
    fn install() -> Result<Self> {
        SIGNAL.store(0, Ordering::SeqCst);
        #[cfg(unix)]
        unsafe {
            // The handler only writes a lock-free atomic. Child exec resets handlers.
            for signal in [libc::SIGINT, libc::SIGTERM] {
                if libc::signal(signal, handle_signal as *const () as libc::sighandler_t)
                    == libc::SIG_ERR
                {
                    return Err("Could not install shutdown signal handlers".into());
                }
            }
        }
        Ok(Self)
    }
}
impl Drop for Signals {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::signal(libc::SIGTERM, libc::SIG_DFL);
        }
    }
}
struct Process {
    name: String,
    child: Child,
    output_done: Option<std::sync::mpsc::Receiver<()>>,
}
struct Supervisor {
    processes: Vec<Process>,
    grace: Duration,
}
impl Supervisor {
    fn spawn(&mut self, name: &str, command: &mut Command, prefix: bool) -> Result<usize> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        if prefix {
            command.stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("Could not start '{name}': {e}"))?;
        let mut output_done = None;
        if prefix {
            fn pipe(
                stream: impl std::io::Read + Send + 'static,
                name: String,
                done: std::sync::mpsc::Sender<()>,
            ) {
                thread::spawn(move || {
                    use std::io::{BufRead, BufReader, Write};
                    // Bounded chunks also handle output without newlines and binary data.
                    let mut reader = BufReader::with_capacity(4096, stream);
                    while let Ok(bytes) = reader.fill_buf() {
                        if bytes.is_empty() {
                            break;
                        }
                        let length = bytes
                            .iter()
                            .position(|b| *b == b'\n')
                            .map_or(bytes.len(), |i| i + 1);
                        let mut out = std::io::stderr().lock();
                        let _ = write!(out, "[{name}] ");
                        let _ = out.write_all(&bytes[..length]);
                        let _ = out.flush();
                        reader.consume(length);
                    }
                    let _ = done.send(());
                });
            }
            let (done, receiver) = std::sync::mpsc::channel();
            pipe(child.stdout.take().unwrap(), name.to_owned(), done.clone());
            pipe(child.stderr.take().unwrap(), name.to_owned(), done);
            output_done = Some(receiver);
        }
        self.processes.push(Process {
            name: name.into(),
            child,
            output_done,
        });
        Ok(self.processes.len() - 1)
    }
    fn check(&mut self, except: usize) -> Result<()> {
        for (index, process) in self.processes.iter_mut().enumerate() {
            if index != except {
                if let Some(status) = process.child.try_wait().map_err(|e| e.to_string())? {
                    return Err(format!(
                        "Required companion '{}' exited unexpectedly ({status})",
                        process.name
                    ));
                }
            }
        }
        Ok(())
    }
    fn status(&mut self, index: usize) -> Result<Option<ExitStatus>> {
        self.processes[index]
            .child
            .try_wait()
            .map_err(|e| e.to_string())
    }
}
impl Drop for Supervisor {
    fn drop(&mut self) {
        let signal = SIGNAL.load(Ordering::SeqCst);
        for process in &mut self.processes {
            #[cfg(unix)]
            unsafe {
                libc::kill(
                    -(process.child.id() as i32),
                    if signal == 0 { libc::SIGTERM } else { signal },
                );
            }
            #[cfg(not(unix))]
            let _ = process.child.kill();
        }
        let deadline = Instant::now() + self.grace;
        while Instant::now() < deadline {
            let mut alive = false;
            for process in &mut self.processes {
                let _ = process.child.try_wait();
                #[cfg(unix)]
                unsafe {
                    alive |= libc::kill(-(process.child.id() as i32), 0) == 0;
                }
            }
            if !alive {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        for process in &mut self.processes {
            #[cfg(unix)]
            unsafe {
                libc::kill(-(process.child.id() as i32), libc::SIGKILL);
            }
            #[cfg(not(unix))]
            let _ = process.child.kill();
            let _ = process.child.wait();
            if let Some(done) = &process.output_done {
                for _ in 0..2 {
                    let _ = done.recv_timeout(Duration::from_millis(200));
                }
            }
        }
    }
}
fn interrupted() -> Option<i32> {
    let signal = SIGNAL.load(Ordering::SeqCst);
    (signal != 0).then_some(128 + signal)
}
fn command(task: &Task, root: &Path, shared: &Environment) -> Result<Command> {
    let mut environment = shared.clone();
    overrides(&mut environment, &task.env, root)?;
    let mut cmd = Command::new(&task.command[0]);
    cmd.args(&task.command[1..])
        .current_dir(root.join(task.cwd.as_deref().unwrap_or(".")))
        .env_clear()
        .envs(environment);
    Ok(cmd)
}
pub fn run_project(path: &str, args: &[String], app_only: bool) -> Result<i32> {
    let root = if path.is_empty() {
        project::find_root(&env::current_dir().map_err(|e| e.to_string())?)?
    } else {
        fs::canonicalize(path).map_err(|e| format!("Project path {path}: {e}"))?
    };
    let manifest = project::manifest(&root)?;
    let entry = root.join(&manifest.entry);
    if !entry.is_file() {
        return Err(format!("Project entry {} is not a file; set [build].entry to an existing .ube file (default: src/App.ube)", entry.display()));
    }
    project::verify_installation(&root)?;
    let config: Run = match manifest.document.get("run") {
        Some(item) => {
            let mut document = toml_edit::DocumentMut::new();
            document["run"] = item.clone();
            #[derive(Deserialize)]
            struct Wrapper {
                run: Run,
            }
            toml_edit::de::from_str::<Wrapper>(&document.to_string()).map_err(|_| "Invalid [run] configuration: check field names and types against docs/project-run.md (values omitted)".to_owned())?.run
        }
        None => Run::default(),
    };
    let grace = config.shutdown_timeout_ms.unwrap_or(2000);
    if grace == 0 || grace > 60000 {
        return Err("run.shutdown_timeout_ms must be 1..60000".into());
    }
    let mut names = std::collections::HashSet::new();
    for task in config.tasks.iter().chain(&config.companions) {
        if task.name.is_empty()
            || task.name.chars().any(char::is_control)
            || !names.insert(&task.name)
            || task.command.is_empty()
            || task.command[0].is_empty()
        {
            return Err(
                "Run commands require unique nonempty names and nonempty command arrays".into(),
            );
        }
        if let Some(ready) = &task.ready {
            if ready.timeout_ms == 0 || ready.timeout_ms > 600000 {
                return Err("Readiness timeout_ms must be 1..600000".into());
            }
        }
    }
    if config.tasks.iter().any(|t| t.ready.is_some()) {
        return Err("Readiness is only valid for companions".into());
    }
    let shared = environment(&config, &root)?;
    let _signals = Signals::install()?;
    // The outer runner owns worker artifacts even if the compiler worker is terminated.
    let temporary = tempfile::Builder::new()
        .prefix("ube-project-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let mut supervisor = Supervisor {
        processes: Vec::new(),
        grace: Duration::from_millis(grace),
    };
    if !app_only {
        for task in &config.tasks {
            eprintln!("[ube] task: {}", task.name);
            let index = supervisor.spawn(&task.name, &mut command(task, &root, &shared)?, true)?;
            loop {
                if let Some(code) = interrupted() {
                    return Ok(code);
                }
                if let Some(status) = supervisor.status(index)? {
                    if !status.success() {
                        return Err(format!(
                            "Prerequisite task '{}' failed ({status})",
                            task.name
                        ));
                    }
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            // Clean up background descendants of completed prerequisite tasks too.
            let process = supervisor.processes.remove(index);
            drop(Supervisor {
                processes: vec![process],
                grace: supervisor.grace,
            });
        }
        for task in &config.companions {
            supervisor.check(usize::MAX)?;
            if let Some(code) = interrupted() {
                return Ok(code);
            }
            eprintln!("[ube] companion: {}", task.name);
            let index = supervisor.spawn(&task.name, &mut command(task, &root, &shared)?, true)?;
            if let Some(ready) = &task.ready {
                let deadline = Instant::now() + Duration::from_millis(ready.timeout_ms);
                loop {
                    if let Some(code) = interrupted() {
                        return Ok(code);
                    }
                    supervisor.check(usize::MAX)?;
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(format!(
                            "Companion '{}' readiness timed out after {} ms",
                            task.name, ready.timeout_ms
                        ));
                    }
                    if TcpStream::connect_timeout(
                        &ready.tcp,
                        remaining.min(Duration::from_millis(50)),
                    )
                    .is_ok()
                    {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            } else if let Some(status) = supervisor.status(index)? {
                return Err(format!(
                    "Companion '{}' exited during startup ({status})",
                    task.name
                ));
            }
        }
    }
    supervisor.check(usize::MAX)?;
    if let Some(code) = interrupted() {
        return Ok(code);
    }
    let mut app = Command::new(env::current_exe().map_err(|e| e.to_string())?);
    app.arg("run")
        .arg(&entry)
        .arg("--")
        .args(args)
        .current_dir(root.join(config.cwd.as_deref().unwrap_or(".")))
        .env_clear()
        .envs(&shared)
        .env("TMPDIR", temporary.path())
        .env("TMP", temporary.path())
        .env("TEMP", temporary.path());
    let index = supervisor.spawn("application", &mut app, false)?;
    loop {
        if let Some(code) = interrupted() {
            return Ok(code);
        }
        // Application completion wins a simultaneous companion exit.
        if let Some(status) = supervisor.status(index)? {
            return Ok(status.code().unwrap_or(1));
        }
        if let Err(error) = supervisor.check(index) {
            eprintln!("Error: {error}");
            return Ok(1);
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dotenv_literals_and_rejected_shell_syntax() {
        let values =
            dotenv("# comment\n A = one \nB='two words'\nC=\nD=\"four\"\nA=last\n").unwrap();
        assert_eq!(values["A"], "last");
        assert_eq!(values["B"], "two words");
        assert_eq!(values["C"], "");
        assert_eq!(values["D"], "four");
        for text in [
            "export A=x",
            "A=$HOME",
            "A=$(id)",
            "A=`id`",
            "A=x #comment",
            "A=one two",
            "A='unterminated",
            "A=\"a\\nb\"",
            "A=x;y",
            "1A=x",
        ] {
            assert!(dotenv(text).is_err(), "accepted {text}");
        }
    }
    #[test]
    fn env_files_merge_before_inheritance_and_overrides() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("first"), "UBE_FIXTURE_MERGE=first\n").unwrap();
        fs::write(dir.path().join("second"), "UBE_FIXTURE_MERGE=second\n").unwrap();
        let mut config = Run {
            env_files: vec![
                EnvFile {
                    path: "first".into(),
                    optional: false,
                },
                EnvFile {
                    path: "second".into(),
                    optional: false,
                },
            ],
            ..Run::default()
        };
        let inherited = env::var_os("UBE_FIXTURE_MERGE").unwrap_or_else(|| "second".into());
        assert_eq!(
            environment(&config, dir.path()).unwrap()[&OsString::from("UBE_FIXTURE_MERGE")],
            inherited
        );
        config
            .env
            .insert("UBE_FIXTURE_MERGE".into(), "${project}/local".into());
        assert_eq!(
            environment(&config, dir.path()).unwrap()[&OsString::from("UBE_FIXTURE_MERGE")],
            dir.path().join("local").as_os_str()
        );
    }
}
