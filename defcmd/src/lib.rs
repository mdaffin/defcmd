//! A command is a plain function marked [`command`]; its signature is the command line.
//!
//! defcmd is modelled on nushell's `def main [...]`: parameters, flags, subcommands, help text
//! and error output follow nushell's conventions. There is no builder API and no boilerplate.
//!
//! ```no_run
//! use defcmd::command;
//!
//! /// Print a greeting.
//! #[command]
//! fn main(
//!     /// Who to greet.
//!     name: String,
//!     /// Print in upper case.
//!     #[flag]
//!     shout: bool,
//! ) {
//!     let msg = format!("Hello, {name}!");
//!     println!("{}", if shout { msg.to_uppercase() } else { msg });
//! }
//! ```
//!
//! `fn main` is the root command and the program entry point. Any other `#[command]` function
//! is a subcommand, named after the function or by a path such as `#[command("remote add")]`.
//! Doc comments on the command and on its parameters are the help text.
//!
//! # Parameters
//!
//! | Declaration | Meaning |
//! |---|---|
//! | `x: T` | required positional |
//! | `x: Option<T>` | optional positional |
//! | `#[default(expr)] x: T` | optional positional with a default |
//! | `x: Vec<T>` or `#[rest] x: Vec<T>` | variadic positionals, last |
//! | `#[rest(passthrough)] x: Vec<T>` | rest; words after the first are verbatim, no `--` |
//! | `#[rest(required)] x: Vec<T>` | rest; needs at least one argument |
//! | `#[flag] x: bool` | switch |
//! | `#[flag] x: Option<T>` | value flag |
//! | `#[flag] #[default(expr)] x: T` | value flag with a default |
//! | `#[flag] x: Vec<T>` | repeatable value flag |
//! | `#[flag] x: Option<bool>` | tri-state switch (also `--no-x`) |
//! | `#[flag(global)] x: T` | global flag, on the root and repeated on the commands that read it |
//! | `#[flag(env = "NAME")] x: T` | flag whose value the env var `NAME` can provide |
//!
//! `#[flag(-j)]`, `#[flag(--jobs)]` and `#[flag(--jobs, -j)]` choose the short and long names.
//! Values are parsed with [`FromArg`], which is provided for strings, paths, integers, floats,
//! `bool`, `char`, `Duration` and the `std::net` addresses. `#[derive(FromArg)]` handles
//! fieldless enums, and `#[parse(from_str)]` or `#[parse(path::to::fn)]` handle foreign types.
//! A `#[rest(passthrough)]` rest parses its first word as usual, then takes every following word
//! verbatim, as if after `--`, so the flags of a wrapped command need no `--`. A first word that
//! names one of the command's subcommands still goes to the subcommand, not to the rest. A
//! `#[rest(required)]` rest run with no argument is a usage error.
//!
//! # Global flags
//!
//! A flag of the root marked `#[flag(global)]` is accepted by every command, before or after the
//! subcommand word. A command that wants its value repeats the flag, with the same names and
//! type; [`check`] reports a flag that does not match the root's. A command that does not repeat
//! it still accepts it, and its help lists it. A root flag that is not global cannot come before
//! a subcommand word, since the root's body does not run then: that is a usage error.
//!
//! ```no_run
//! use defcmd::command;
//!
//! #[command]
//! fn main(#[flag(global, -v)] verbose: bool) {}
//!
//! #[command]
//! fn build(#[flag(global, -v)] verbose: bool) {}
//! ```
//!
//! # Environment variables
//!
//! `#[flag(env = "NAME")]` lets the environment variable `NAME` provide a flag's value. The
//! command line wins over the env var, and the env var over `#[default]`; help shows the env var
//! next to the default. Only flags read the environment, and `--help`/`--version` print before the
//! env vars are read. A value that does not parse is a usage error that names the flag, like a bad
//! value on the command line. A redeclared global flag reads its own env var, falling back to the
//! root's.
//!
//! ```no_run
//! use defcmd::command;
//!
//! #[command]
//! fn main(
//!     #[flag(env = "PORT")]
//!     #[default(8080)]
//!     port: u16,
//! ) {
//!     let _ = port;
//! }
//! ```
//!
//! # Return values and exit codes
//!
//! A command returns `()`, [`std::process::ExitCode`], or a `Result` of either with a `Debug`
//! error (see [`Output`]). An `Err` is returned to the generated `fn main` unprinted, so the
//! error's own `Debug` reports it — `anyhow` shows its chain, `color-eyre` runs its hook — and
//! the exit code is 1, exactly like any `Result` from `fn main`. A usage error prints a sectioned
//! `error:` report — the usage line and a `--help` pointer — to stderr and exits 2. `--help` and
//! `--version` exit 0.
//!
//! The default `errors` feature makes defcmd report a returned [`Error`] itself: the `error:`
//! header, the `Caused by:` chain, the `tip:` lines and any footer, and the error's own exit code
//! go to stderr. [`Error`] converts from any `std::error::Error` with its `source()` chain intact, so
//! `?` on a thiserror error keeps the chain, and [`bail`] is `Err(Error::msg(format!(..)))`.
//! `Error`'s `Debug` is its rendered form, so a program built without the feature still prints
//! something sensible through `Termination`, exit 1. `Error` does not implement
//! `std::error::Error`, which keeps the conversion blanket.
//!
//! The default `human-panic` feature makes the generated `main` install human-panic's hook, so a
//! panic in a release build prints a crash report naming the program and writes a report file.
//! Debug builds and `RUST_BACKTRACE=1` keep the plain panic; `default-features = false` opts out.
//!
//! The optional `color-eyre` feature makes the generated `main` install color-eyre's handler
//! (and panic hook) once, so eyre-based errors are reported with color-eyre without the program
//! calling `color_eyre::install()` itself. The `Location:` and backtrace-hint sections are
//! suppressed; `RUST_BACKTRACE=1` still shows a backtrace. With both features on, panics and
//! eyre reports go to color-eyre's hook and a returned [`Error`] is still rendered by defcmd.
//!
//! # Testing
//!
//! [`try_run`] and [`try_run_with`] run the registered commands from an explicit argument list
//! and return the exit code. [`check`] validates the command tree and belongs in one `#[test]`.
//! Every command other than `main` stays callable under its own name.
//!
//! # Examples
//!
//! The `defcmd/examples` directory of the repository holds runnable documentation:
//!
//! | Example | Shows |
//! |---|---|
//! | `hello.rs` | the smallest possible command |
//! | `flags_and_arguments.rs` | parameters, flags, parsing rules, alias |
//! | `values.rs` | value types, enums, `FromStr` types, custom parsers |
//! | `nushell_style.rs` | a subcommand tree from names |
//! | `global_flags.rs` | root flags that every command accepts |
//! | `env_vars.rs` | flags that read their value from an env var |
//! | `error_handling.rs` | return types, errors, exit codes |
#![warn(missing_docs)]

// Lets generated code and in-crate tests refer to this crate as `::defcmd`.
extern crate self as defcmd;

#[cfg(not(unix))]
compile_error!("defcmd supports Unix only (Linux and macOS)");

mod error;
mod help;
mod output;
mod parse;
mod report;
mod run;
mod spec;
mod style;
#[cfg(test)]
mod test_util;
mod tree;
mod validate;
mod value;

pub use defcmd_macros::{FromArg, command};
pub use error::Error;
pub use output::Output;
// Used by generated code only: hidden from the docs so they are not mistaken for the API.
#[doc(hidden)]
pub use output::{CommandError, GlueError};
#[doc(hidden)]
pub use parse::{Parsed, UsageError};
pub use run::{try_run, try_run_with};
#[doc(hidden)]
pub use spec::{CommandSpec, Location, ParamKind, ParamSpec, Registration};
pub use validate::check;
pub use value::{ArgError, FromArg, FromStrArg};

/// Items used by generated code.
#[doc(hidden)]
pub mod __private {
    pub use inventory;

    use crate::ArgError;
    use crate::output::CommandError;
    use std::ffi::OsStr;
    use std::fmt::Display;
    use std::str::FromStr;

    pub use crate::value::default_type_name;

    /// `#[parse(from_str)]`: parse with `FromStr`.
    pub fn from_str_arg<T>(arg: &OsStr) -> Result<T, ArgError>
    where
        T: FromStr,
        T::Err: Display,
    {
        <crate::FromStrArg<T> as crate::FromArg>::from_arg(arg).map(|wrapped| wrapped.0)
    }

    /// `#[parse(path::to::fn)]`: turns the error of a user function into an `ArgError`.
    pub fn adapt<T, E: Display>(
        f: impl Fn(&OsStr) -> Result<T, E>,
    ) -> impl Fn(&OsStr) -> Result<T, ArgError> {
        move |arg| f(arg).map_err(ArgError::new)
    }

    /// No fixed spellings: the `possible_values` of a parameter with `#[parse(..)]`.
    #[must_use]
    pub fn no_values() -> &'static [&'static str] {
        &[]
    }

    /// The default of a parameter with `#[parse(..)]` is shown with `Display`, bare.
    pub fn display_parsed<T: Display>(value: &T) -> Option<String> {
        Some(value.to_string())
    }

    /// The body of the generated `fn main`. `bin_name` and `version` are
    /// `option_env!("CARGO_BIN_NAME")` and `option_env!("CARGO_PKG_VERSION")` of the user's
    /// crate. The result is returned, so `main`'s `Termination` reports a command's error.
    /// Panic hooks are installed first: human-panic's, then color-eyre's, which replaces it.
    pub fn main(
        bin_name: Option<&'static str>,
        version: Option<&'static str>,
    ) -> Result<std::process::ExitCode, CommandError> {
        crate::run::main_with_bin_name(bin_name, version)
    }
}

#[cfg(test)]
mod tests {
    use crate::command;

    #[command]
    fn plumbing(x: String) -> Result<(), String> {
        if x.is_empty() { Err(x) } else { Ok(()) }
    }

    #[test]
    fn command_attribute_leaves_function_callable() {
        assert_eq!(plumbing("a".into()), Ok(()));
        assert_eq!(plumbing(String::new()), Err(String::new()));
    }
}
