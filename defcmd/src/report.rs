//! The error report: one sectioned, lightly-coloured style for usage errors and command errors.

use std::fmt::Write;

use crate::help::{command_line, render_usage};
use crate::spec::{CommandSpec, ParamSpec};
use crate::style::Style;

/// Sections joined by blank lines, empty ones left out. No trailing newline.
fn join(sections: impl Iterator<Item = String>) -> String {
    sections
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A command error as defcmd prints it: the `error:` header, then the `Caused by:` chain, the
/// `tip:` lines and the app's own footer, each section optional. No trailing newline.
pub(crate) fn render_command_error(
    style: Style,
    message: &str,
    causes: &[String],
    tips: &[String],
    footer: Option<&str>,
) -> String {
    let mut sections = vec![format!("{} {message}", style.red("error:"))];
    if !causes.is_empty() {
        let mut chain = style.bold("Caused by:");
        for cause in causes {
            let _ = write!(chain, "\n    {cause}");
        }
        sections.push(chain);
    }
    if !tips.is_empty() {
        let lines: Vec<String> = tips
            .iter()
            .map(|tip| format!("  {} {tip}", style.green("tip:")))
            .collect();
        sections.push(lines.join("\n"));
    }
    if let Some(footer) = footer {
        sections.push(footer.to_string());
    }
    join(sections.into_iter())
}

/// A usage error as printed to stderr: the `error:` header, then the usage footer — the usage
/// line, unless the error is self-contained — and the `--help` pointer. Ends in a newline.
/// `inherited` are the root's global flags that `spec` does not declare itself.
pub(crate) fn render_usage_error(
    style: Style,
    spec: &CommandSpec,
    program: &str,
    message: &str,
    inherited: &[&ParamSpec],
    show_usage: bool,
) -> String {
    let mut sections = vec![format!("{} {message}", style.red("error:"))];
    if show_usage {
        let mut usage = style.green("Usage:");
        let _ = write!(usage, "\n  {}", render_usage(spec, program, inherited));
        sections.push(usage);
    }
    sections.push(format!(
        "For more information, try `{} --help`.",
        command_line(spec, program)
    ));
    let mut text = join(sections.into_iter());
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::positional;

    static PARAMS: [ParamSpec; 2] = [positional("file"), positional("key")];
    static GET: CommandSpec = CommandSpec {
        path: &["get"],
        aliases: &[],
        doc: "",
        params: &PARAMS,
        version: None,
    };

    #[test]
    fn a_usage_error_has_the_header_usage_and_pointer() {
        // From the `error_handling.rs` example docs.
        assert_eq!(
            render_usage_error(
                Style::plain(),
                &GET,
                "conf",
                "missing required argument 'key'",
                &[],
                true
            ),
            "error: missing required argument 'key'\n\nUsage:\n  conf get <file> <key>\n\n\
             For more information, try `conf get --help`.\n"
        );
    }

    #[test]
    fn a_self_contained_usage_error_keeps_only_the_pointer() {
        assert_eq!(
            render_usage_error(
                Style::plain(),
                &GET,
                "conf",
                "a value is required for '--jobs <int>' but none was supplied",
                &[],
                false
            ),
            "error: a value is required for '--jobs <int>' but none was supplied\n\n\
             For more information, try `conf get --help`.\n"
        );
    }

    #[test]
    fn colour_lands_on_the_labels_only() {
        assert_eq!(
            render_usage_error(Style::colored(), &GET, "conf", "oops", &[], true),
            "\x1b[31merror:\x1b[0m oops\n\n\x1b[32mUsage:\x1b[0m\n  conf get <file> <key>\n\n\
             For more information, try `conf get --help`.\n"
        );
        assert_eq!(
            render_command_error(
                Style::colored(),
                "no repo",
                &["no such file".to_string()],
                &["run gitkeeper init first".to_string()],
                None
            ),
            "\x1b[31merror:\x1b[0m no repo\n\n\x1b[1mCaused by:\x1b[0m\n    no such file\n\n  \
             \x1b[32mtip:\x1b[0m run gitkeeper init first"
        );
    }

    #[test]
    fn a_command_error_renders_every_section() {
        let causes = vec!["no such file".to_string()];
        let tips = vec![
            "check the path".to_string(),
            "check permissions".to_string(),
        ];
        assert_eq!(
            render_command_error(
                Style::plain(),
                "cannot read app.conf",
                &causes,
                &tips,
                Some("run `conf refresh` first")
            ),
            "error: cannot read app.conf\n\nCaused by:\n    no such file\n\n  \
             tip: check the path\n  tip: check permissions\n\nrun `conf refresh` first"
        );
    }

    #[test]
    fn empty_sections_are_left_out() {
        assert_eq!(
            render_command_error(Style::plain(), "boom", &[], &[], None),
            "error: boom"
        );
    }
}
