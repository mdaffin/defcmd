//! The `#[rest(..)]` arguments reach the descriptor the macro emits, and the parser honours
//! `#[rest(passthrough)]`.
//!
//! One root per process (the registry is global), so every test here uses this one tree.

use std::process::ExitCode;

mod app {
    use defcmd::command;
    use std::cell::RefCell;

    // What the commands recorded, per test thread: `try_run_with` runs a command on the calling
    // thread, so a thread-local log never mixes two tests.
    thread_local! {
        pub static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn record(line: String) {
        SEEN.with(|seen| seen.borrow_mut().push(line));
    }

    /// The root.
    #[command]
    pub fn main() {}

    /// Run a command on a branch.
    #[command]
    pub fn run_in(
        /// The branch.
        branch: String,
        /// The command to run.
        #[rest(passthrough)]
        args: Vec<String>,
    ) {
        record(format!("run_in {branch} {}", args.join(" ")));
    }

    /// Take what is given.
    #[command]
    pub fn need(#[rest(required)] args: Vec<String>) {
        record(format!("need {}", args.join(" ")));
    }

    /// Take what is given, verbatim.
    #[command]
    pub fn both(#[rest(passthrough, required)] args: Vec<String>) {
        record(format!("both {}", args.join(" ")));
    }
}

fn spec_of(function: &str) -> &'static defcmd::CommandSpec {
    defcmd::__private::inventory::iter::<defcmd::Registration>()
        .find(|reg| reg.location.function == function)
        .map(|reg| reg.spec)
        .unwrap_or_else(|| panic!("no command `{function}`"))
}

fn run(args: &[&str]) -> (ExitCode, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = defcmd::try_run_with(args.iter().copied(), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// What the commands recorded on this thread, in order.
fn ran() -> Vec<String> {
    app::SEEN.with(|seen| seen.borrow_mut().drain(..).collect())
}

#[test]
fn the_macro_emits_the_rest_flags() {
    let args = &spec_of("run_in").params[1];
    assert_eq!(args.name, "args");
    assert!(args.rest);
    assert!(args.passthrough);
    assert!(!args.required);

    let args = &spec_of("need").params[0];
    assert!(args.rest);
    assert!(!args.passthrough);
    assert!(args.required);

    let args = &spec_of("both").params[0];
    assert!(args.rest && args.passthrough && args.required);
}

#[test]
fn the_commands_still_parse_and_run() {
    // Plain words reach the rest as before; `#[rest(passthrough)]` only changes what happens
    // to words that look like flags after the rest starts.
    let (code, _out, err) = run(&["app", "run-in", "feat", "log"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(ran(), ["run_in feat log"]);
    let (code, _out, err) = run(&["app", "need", "x"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(ran(), ["need x"]);
}

#[test]
fn a_required_rest_needs_at_least_one_argument() {
    let (code, out, err) = run(&["app", "need"]);
    assert_eq!(code, ExitCode::from(2));
    assert_eq!(out, "");
    assert!(
        err.starts_with("Error: missing required argument 'args'\n"),
        "{err}"
    );
    assert_eq!(ran(), Vec::<String>::new());
}

#[test]
fn a_wrapped_command_needs_no_double_dash() {
    let (code, _out, err) = run(&["app", "run-in", "feat", "git", "log", "--oneline", "-5"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(ran(), ["run_in feat git log --oneline -5"]);
}

#[test]
fn help_before_the_rest_starts_still_prints_help() {
    let (code, out, err) = run(&["app", "run-in", "--help"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert!(out.starts_with("Run a command on a branch.\n"), "{out}");
    assert_eq!(err, "");
    assert_eq!(ran(), Vec::<String>::new());
}

#[test]
fn help_after_the_rest_starts_is_a_rest_word() {
    // This printed help before passthrough was parsed; the rest has started, so `-h` belongs
    // to the wrapped command.
    let (code, _out, err) = run(&["app", "run-in", "feat", "log", "-h"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(ran(), ["run_in feat log -h"]);
}

#[test]
fn double_dash_before_the_rest_starts_is_the_separator() {
    let (code, _out, err) = run(&["app", "run-in", "feat", "--", "log", "-h"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(ran(), ["run_in feat log -h"]);
}

#[test]
fn the_first_word_is_still_parsed_normally() {
    let (code, out, err) = run(&["app", "both", "-x"]);
    assert_eq!(code, ExitCode::from(2));
    assert_eq!(out, "");
    assert!(err.starts_with("Error: unknown flag '-x'\n"), "{err}");
    assert_eq!(ran(), Vec::<String>::new());
}

#[test]
fn double_dash_makes_an_unknown_flag_a_rest_word() {
    let (code, _out, err) = run(&["app", "both", "--", "-x"]);
    assert_eq!(code, ExitCode::SUCCESS, "{err}");
    assert_eq!(ran(), ["both -x"]);
}
