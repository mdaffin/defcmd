//! Environment variables: a flag can take its value from the environment.
//!
//! ```text
//! $ serve                            # every value from its default
//! $ PORT=9000 serve                 # `PORT` fills `--port`
//! $ HOST=0.0.0.0 serve              # `HOST` fills `--host`
//! $ VERBOSE=true serve              # `VERBOSE` fills `--verbose`
//! $ PORT=9000 serve --port 3000     # the flag wins over the env var
//! $ PORT=abc serve                  # exit 2: a bad value is reported like a CLI one
//! ```
//!
//! Rules:
//! - `#[flag(env = "NAME")]` lets the environment variable `NAME` provide the flag's value.
//!   It works for switches, value flags, flags with a `#[default]` and repeatable flags; a
//!   global flag's env var is read by every command that repeats it.
//! - A flag given on the command line wins over the env var; the env var wins over
//!   `#[default]`.
//! - A value that does not parse is a usage error (exit 2) that names the flag, exactly like
//!   a bad value on the command line.
//! - Only flags read the environment; positionals never do. `--help` and `--version` print
//!   before the env vars are read.
//!
//! `serve --help` shows each env var next to its flag:
//!
//! ```text
//! Serve a directory over HTTP.
//!
//! Usage:
//!   > serve {flags} (dir)
//!
//! Flags:
//!   -h, --help: Display the help message for this command
//!   -V, --version: Print the version
//!   --port <int>: Port to listen on. (default: 8080, env: PORT)
//!   --host <string>: Address to bind. (default: '127.0.0.1', env: HOST)
//!   -v, --verbose: Log every request. (env: VERBOSE)
//!
//! Parameters:
//!   dir <path>: Directory to serve. (optional, default: '.')
//! ```

use defcmd::command;
use std::path::PathBuf;

/// Serve a directory over HTTP.
#[command]
fn main(
    /// Directory to serve.
    #[default(PathBuf::from("."))]
    dir: PathBuf,
    /// Port to listen on.
    #[flag(env = "PORT")]
    #[default(8080)]
    port: u16,
    /// Address to bind.
    #[flag(env = "HOST")]
    #[default("127.0.0.1")]
    host: String,
    /// Log every request.
    #[flag(-v, env = "VERBOSE")]
    verbose: bool,
) {
    println!(
        "serving {} on {host}:{port} verbose={verbose}",
        dir.display()
    );
}
