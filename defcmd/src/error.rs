//! [`Error`]: a first-party error for command boundaries, rendered by defcmd itself.

use std::fmt::{self, Display};

/// An error a command returns, with everything defcmd needs to report it: a message, a chain of
/// causes, a hint, and an exit code.
///
/// ```
/// use defcmd::Error;
///
/// let err = Error::msg("could not open repo")
///     .hint("run gitkeeper init first")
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
    hint: Option<String>,
    code: Option<u8>,
}

impl Error {
    /// An error with this message.
    pub fn msg(message: impl Display) -> Self {
        Error {
            msg: message.to_string(),
            causes: Vec::new(),
            hint: None,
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

    /// Adds a hint, rendered as a `hint:` line after the chain.
    #[must_use]
    pub fn hint(mut self, hint: impl Display) -> Self {
        self.hint = Some(hint.to_string());
        self
    }

    /// Sets the exit code, instead of the default 1.
    #[must_use]
    pub fn exit_code(mut self, code: u8) -> Self {
        self.code = Some(code);
        self
    }

    /// The fully rendered form: message, cause chain, hint. No trailing newline.
    pub(crate) fn render(&self) -> String {
        let mut out = self.msg.clone();
        if !self.causes.is_empty() {
            out.push_str("\nCaused by:");
            for cause in &self.causes {
                out.push_str("\n    ");
                out.push_str(cause);
            }
        }
        if let Some(hint) = &self.hint {
            out.push_str("\nhint: ");
            out.push_str(hint);
        }
        out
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
            hint: None,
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
        f.write_str(&self.render())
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
        assert_eq!(err.render(), "could not open repo");
        assert_eq!(format!("{err}"), "could not open repo");
        assert_eq!(format!("{err:?}"), "could not open repo");
    }

    #[test]
    fn a_cause_renders_under_caused_by() {
        let err = Error::msg("could not open repo").cause(Simple("no such file"));
        assert_eq!(
            err.render(),
            "could not open repo\nCaused by:\n    no such file"
        );
    }

    #[test]
    fn a_source_chain_follows_the_cause() {
        let err = Error::msg("load failed").cause(Outer(Simple("inner failed")));
        assert_eq!(
            err.render(),
            "load failed\nCaused by:\n    outer failed\n    inner failed"
        );
    }

    #[test]
    fn a_hint_renders_after_everything() {
        let err = Error::msg("no repo").hint("run gitkeeper init first");
        assert_eq!(err.render(), "no repo\nhint: run gitkeeper init first");
    }

    #[test]
    fn the_whole_form_together() {
        let err = Error::msg("could not open repo")
            .cause(Simple("no such file"))
            .hint("run gitkeeper init first")
            .exit_code(3);
        assert_eq!(
            err.render(),
            "could not open repo\nCaused by:\n    no such file\nhint: run gitkeeper init first"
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
        assert_eq!(err.render(), "outer failed\nCaused by:\n    inner failed");
        let err: Error = Simple("standalone").into();
        assert_eq!(err.render(), "standalone");
    }

    #[test]
    fn bail_returns_a_msg_error() {
        fn inner() -> Result<(), Error> {
            bail!("no such command: {}", "frobnicate")
        }
        let err = inner().unwrap_err();
        assert_eq!(err.render(), "no such command: frobnicate");
    }
}
