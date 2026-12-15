//! The `#[rest(..)]` arguments reach the descriptor the macro emits.
//!
//! One root per process (the registry is global), so every test here uses this one tree.

use std::process::ExitCode;

mod app {
    use defcmd::command;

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
        let _ = (branch, args);
    }

    /// Take what is given.
    #[command]
    pub fn need(#[rest(required)] args: Vec<String>) {
        let _ = args;
    }

    /// Take what is given, verbatim.
    #[command]
    pub fn both(#[rest(passthrough, required)] args: Vec<String>) {
        let _ = args;
    }
}

fn spec_of(function: &str) -> &'static defcmd::CommandSpec {
    defcmd::__private::inventory::iter::<defcmd::Registration>()
        .find(|reg| reg.location.function == function)
        .map(|reg| reg.spec)
        .unwrap_or_else(|| panic!("no command `{function}`"))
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
    // The arguments only reach the descriptor for now; parsing is unchanged, so an unknown flag
    // is still an error and only plain words reach the rest.
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = defcmd::try_run_with(
        ["app", "run-in", "feat", "log"].iter().copied(),
        &mut out,
        &mut err,
    );
    assert_eq!(code, ExitCode::SUCCESS, "{}", String::from_utf8_lossy(&err));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = defcmd::try_run_with(["app", "need", "x"].iter().copied(), &mut out, &mut err);
    assert_eq!(code, ExitCode::SUCCESS, "{}", String::from_utf8_lossy(&err));
}
