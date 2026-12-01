# Running projects and development services

`ube run .` or `ube run <project-directory>` reads exactly that directory's
manifest. `ube run` searches the current directory and its parents, as before.
Supported manifests are `ube.toml`, `ube.yaml`, and `ube.json`; exactly one must
exist. The existing package and dependency validation applies. `[build].entry`
is a relative `.ube` path inside the project and defaults to `src/App.ube` when
omitted. Missing entries report the path and how to configure it.

Project runs use the project root as the application working directory. Source
runs (`ube run src/App.ube`) retain the caller's working directory and do not
load `[run]` configuration. Arguments after `--` are forwarded unchanged:

```sh
ube run . -- --port 8080 'two words'
ube run ../Backend --app-only -- --port 8080
```

Running a project **executes commands declared by that project**, including
prerequisites before compilation. Review unfamiliar manifests before running
them. `--app-only` skips tasks and companions but retains shared environment
configuration and the application working directory. `ube build` never runs
startup tasks or services and never loads these environment files.

## Complete backend example

Prepare Python and npm dependencies and application configuration explicitly
before running. Dependency installation, database migrations, and account
bootstrap are operator actions; Ube does not add them automatically. This
configuration replaces the development launcher's environment loading, import
check, frontend build, verifier startup, server run, and shutdown:

```toml
[package]
name = "backend"
version = "0.1.0"
edition = "2026"

[build]
entry = "src/App.ube"

[run]
env_files = [{ path = ".env", optional = true }]
# Use optional = false (the default) for required files.
shutdown_timeout_ms = 2000
cwd = "."

[run.env]
PYTHONPATH = "${project}/.build/passkeys-python"

[[run.tasks]]
name = "check-webauthn"
command = ["python3", "-c", "import webauthn"]

[[run.tasks]]
name = "build-platform-admin"
command = ["npm", "--prefix", "../Frontend/PlatformAdmin", "run", "build"]
cwd = "."

[[run.companions]]
name = "passkey-verifier"
command = ["python3", "src/Admin/passkey-verifier.py"]
cwd = "."
ready = { tcp = "127.0.0.1:5012", timeout_ms = 10000 }
# Optional command-specific overrides:
env = { PYTHONUNBUFFERED = "1" }
```

Then run `cd Backend` and `ube run .`. Normal temporary compilation is used;
this does not produce a persistent `.build` server executable. Existing encrypted
Ube runtime environment configuration remains supported independently.

## Schema and paths

All `[run]` fields are optional. `env_files` is an ordered array of `{path,
optional}` objects; `env` maps variable names to strings. `tasks` and `companions`
are ordered arrays of objects containing a unique `name`, a nonempty `command`
array, optional `cwd`, and optional `env` overrides. Every companion is required.
Only companions accept `ready = {tcp, timeout_ms}`. Unknown fields and incorrect
types are rejected. Names must not contain control characters.

File paths and all `cwd` settings are relative to the project root; absolute
paths are also allowed. A task's `cwd` defaults to the project root, independently
of `run.cwd`, which only controls the application. Relative command arguments
and paths such as `./script` resolve in that command's working directory. Bare
executable names use `PATH`. Commands receive executable/argument arrays without
shell expansion. To request a shell explicitly, use e.g.
`command = ["sh", "-c", "first && second"]` on Unix. Ube does not infer shell
syntax or split arguments on whitespace.

The only interpolation is the fixed `${project}` token in manifest environment
**values**, replaced with the absolute project root. Other tokens remain literal;
there is no variable lookup or missing-variable expansion. There is no
interpolation in dotenv, commands, file paths, or `cwd`. Use the project token in
an environment value to pass an absolute project path to a helper.

Environment precedence, lowest to highest:

1. Environment files, in declaration order (later files win).
2. Inherited process environment, including empty values.
3. `[run.env]` overrides.
4. Command-specific `env` overrides.

Optional files may be absent; unreadable or malformed existing files still fail.
Dotenv supports blank lines, full-line `#` comments, and `KEY=value` assignments.
Keys use ASCII letters/underscore followed by letters/digits/underscore.
Whitespace surrounding keys and values is ignored. Values may be empty, unquoted
without whitespace, or enclosed in matching single/double quotes on one line.
Quoted values preserve interior spaces. Duplicate keys use the last assignment.
`export`, inline comments, escapes, multiline values, dollar expressions,
backticks, embedded matching quotes, and unquoted semicolons are rejected.
Files are never sourced or evaluated. Parse errors omit values; Ube does not
print environment values or command arguments. Configured programs may themselves
print secrets and should be configured accordingly.

## Startup, output, and shutdown

Tasks run sequentially and must succeed. A failed task stops startup and reports
its name and status. Companions start sequentially before the compiler/application
worker. Readiness polls a numeric IPv4/IPv6 TCP address with a required timeout
of 1–600000 ms. A reachable listener is **not** proof of application health or
listener identity. Without `ready`, startup only verifies process creation;
there is no service-readiness guarantee. All started companions are monitored
while subsequent companions become ready and while the application compiles/runs.
Prerequisites have no automatic timeout; Ctrl+C can cancel them.

Task and companion output is forwarded to stderr with `[name]` prefixes (in
bounded chunks, including output without newlines). Application stdout/stderr
remain unchanged for compatibility. On application exit, all companions stop.
An unexpected companion exit, including status zero, stops the application and
other companions. Partial startup failures also clean up already-started children.

On Unix, Ctrl+C/SIGINT and SIGTERM are forwarded to each child process group.
Ordinary cleanup sends SIGTERM. Ube waits up to `shutdown_timeout_ms` (default
2000, allowed 1–60000) before sending SIGKILL to surviving groups and reaping
immediate children. This covers descendants that remain in those process groups,
including compiler/linker children and background children of prerequisite tasks.
Processes that deliberately detach into separate sessions/groups cannot be
managed this way. SIGKILL of Ube itself cannot trigger cleanup. The runner owns
worker temporary files and removes them after managed shutdown.

Linux is the primary toolchain platform. On other Unix systems the same process
group mechanism applies, subject to the existing native linker support. Non-Unix
builds have only immediate-child forced cleanup; signal forwarding, graceful
termination, and descendant cleanup are not supported there. This feature does
not expand the compiler's existing platform/linker support.

Normal application exit codes are preserved; application signal termination
retains the existing source runner's code 1. Manifest, task, compilation, and
startup failures and unexpected companion exits return 1 with a diagnostic.
A signal received by the supervisor returns `128 + signal` (130 for SIGINT,
143 for SIGTERM). If application completion and a companion exit are observed
in the same monitoring pass, application completion takes precedence.
