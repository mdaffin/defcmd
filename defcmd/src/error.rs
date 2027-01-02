//! [`Error`]: a first-party error for command boundaries, rendered by defcmd itself.

use std::fmt::{self, Display};

/// An error a command returns, with everything defcmd needs to report it: a message, a chain of
/// causes, tips, a footer, and an exit code.
///
/// ```
/// use defcmd::Error;
///
/// let err = Error::msg("could not open repo")
///     .tip("run gitkeeper init first")
///     .exit_code(3);
/// ```
///
/// `Debug` is the fully rendered form (what defcmd prints, and what `Termination` prints even
/// without the `errors` feature); `Display` is the message alone. `defcmd::Error` deliberately
/// does not implement `std::error::Error`, so the blanket `From<E: std::error::Error>` below
/// stays coherent — the trade-off is no `Box<dyn Error>` interop.
pub struct Error {
    msg: String,
    causes: Vec<String>,
    tips: Vec<String>,
    footer: Option<String>,
    code: Option<u8>,
}

impl Error {
    /// An error with this message.
    pub fn msg(message: impl Display) -> Self {
        Error {
            msg: message.to_string(),
            causes: Vec::new(),
            tips: Vec::new(),
            footer: None,
            code: None,
        }
    }

    /// Adds a cause, rendered as a `Caused by:` link. The error's own `source()` chain follows.
    #[must_use]
    pub fn cause(mut self, cause: impl std::error::Error) -> Self {
        self.causes.push(cause.to_string());
        self.causes.extend(source_chain(&cause));
        self
    }

    /// Adds a tip, rendered as a `tip:` line after the chain. Repeatable: every tip gets its own
    /// line, in order.
    #[must_use]
    pub fn tip(mut self, tip: impl Display) -> Self {
        self.tips.push(tip.to_string());
        self
    }

    /// Sets the app's own final block, rendered after the tips. Command errors get no automatic
    /// footer: the app knows better what more information means.
    #[must_use]
    pub fn footer(mut self, footer: impl Display) -> Self {
        self.footer = Some(footer.to_string());
        self
    }

    /// Sets the exit code, instead of the default 1.
    #[must_use]
    pub fn exit_code(mut self, code: u8) -> Self {
        self.code = Some(code);
        self
    }

    /// The fully rendered form: message, cause chain, tips, footer. No trailing newline.
    pub(crate) fn render(&self, style: crate::style::Style) -> String {
        crate::report::render_command_error(
            style,
            &self.msg,
            &self.causes,
            &self.tips,
            self.footer.as_deref(),
        )
    }

    /// The process exit code: the error's own, or 1.
    pub(crate) fn exit_status(&self) -> u8 {
        self.code.unwrap_or(1)
    }
}

/// Every `source()` link of `e`, in order.
fn source_chain(e: &dyn std::error::Error) -> Vec<String> {
    let mut causes = Vec::new();
    let mut source = e.source();
    while let Some(next) = source {
        causes.push(next.to_string());
        source = next.source();
    }
    causes
}

impl<E: std::error::Error + 'static> From<E> for Error {
    /// The error's `Display` is the message; its `source()` chain becomes the causes, so a
    /// thiserror error keeps its chain through `?`.
    fn from(e: E) -> Self {
        Error {
            msg: e.to_string(),
            causes: source_chain(&e),
            tips: Vec::new(),
            footer: None,
            code: None,
        }
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render(crate::style::Style::plain()))
    }
}

/// `return Err(Error::msg(..))`, with `format!`-style arguments.
///
/// ```
/// use defcmd::{Error, bail};
///
/// fn open() -> Result<(), Error> {
///     bail!("no such command");
/// }
/// ```
#[macro_export]
macro_rules! bail {
    ($($arg:tt)*) => {
        return Err($crate::Error::msg(format!($($arg)*)))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Style;

    /// Deterministic stand-in for a `std::error::Error` with a plain message.
    #[derive(Debug)]
    struct Simple(&'static str);

    impl Display for Simple {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }

    impl std::error::Error for Simple {}

    #[derive(Debug)]
    struct Outer(Simple);

    impl Display for Outer {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "outer failed")
        }
    }

    impl std::error::Error for Outer {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn a_message_alone_renders_as_itself() {
        let err = Error::msg("could not open repo");
        assert_eq!(err.render(Style::plain()), "error: could not open repo");
        assert_eq!(format!("{err}"), "could not open repo");
        assert_eq!(format!("{err:?}"), "error: could not open repo");
    }

    #[test]
    fn a_cause_renders_under_caused_by() {
        let err = Error::msg("could not open repo").cause(Simple("no such file"));
        assert_eq!(
            err.render(Style::plain()),
            "error: could not open repo\n\nCaused by:\n    no such file"
        );
    }

    #[test]
    fn a_source_chain_follows_the_cause() {
        let err = Error::msg("load failed").cause(Outer(Simple("inner failed")));
        assert_eq!(
            err.render(Style::plain()),
            "error: load failed\n\nCaused by:\n    outer failed\n    inner failed"
        );
    }

    #[test]
    fn tips_render_after_everything_and_repeat() {
        let err = Error::msg("no repo").tip("run gitkeeper init first");
        assert_eq!(
            err.render(Style::plain()),
            "error: no repo\n\n  tip: run gitkeeper init first"
        );
        let err = err.tip("or clone one");
        assert_eq!(
            err.render(Style::plain()),
            "error: no repo\n\n  tip: run gitkeeper init first\n  tip: or clone one"
        );
    }

    #[test]
    fn the_whole_form_together() {
        let err = Error::msg("could not open repo")
            .cause(Simple("no such file"))
            .tip("run gitkeeper init first")
            .footer("see the docs")
            .exit_code(3);
        assert_eq!(
            err.render(Style::plain()),
            "error: could not open repo\n\nCaused by:\n    no such file\n\n  \
             tip: run gitkeeper init first\n\nsee the docs"
        );
        assert_eq!(err.exit_status(), 3);
    }

    #[test]
    fn the_exit_code_defaults_to_one() {
        assert_eq!(Error::msg("x").exit_status(), 1);
    }

    #[test]
    fn display_is_the_message_alone() {
        let err = Error::msg("outer").cause(Simple("inner failed"));
        assert_eq!(format!("{err}"), "outer");
    }

    #[test]
    fn a_std_error_converts_with_its_chain_intact() {
        let err: Error = Outer(Simple("inner failed")).into();
        assert_eq!(
            err.render(Style::plain()),
            "error: outer failed\n\nCaused by:\n    inner failed"
        );
        let err: Error = Simple("standalone").into();
        assert_eq!(err.render(Style::plain()), "error: standalone");
    }

    #[test]
    fn bail_returns_a_msg_error() {
        fn inner() -> Result<(), Error> {
            bail!("no such command: {}", "frobnicate")
        }
        let err = inner().unwrap_err();
        assert_eq!(
            err.render(Style::plain()),
            "error: no such command: frobnicate"
        );
    }
}
