//! What a command may return: `()`, `ExitCode`, and `Result` of either.

use std::any::Any;
use std::fmt::{self, Debug};
use std::process::ExitCode;

use crate::parse::UsageError;

/// A command's error, erased: defcmd neither interprets nor prints it, except a [`crate::Error`]
/// with the `errors` feature on. The generated `fn main` returns it, so its `Debug` reaches
/// `Termination` (or a test harness) unchanged: `anyhow` shows its chain, `color-eyre` runs its
/// hook, whatever the error's own `Debug` does.
///
/// [`crate::Error`]: crate::Error
pub struct CommandError {
    inner: Box<dyn Erased>,
}

impl CommandError {
    pub(crate) fn new<E: Debug + 'static>(e: E) -> Self {
        CommandError { inner: Box::new(e) }
    }

    /// The contained [`crate::Error`], if the command returned one.
    ///
    /// UFCS through `&*`, not a method call on the box: the blanket impl below also covers
    /// `Box<dyn Erased>` itself, and a method call would find that one first.
    #[cfg(feature = "errors")]
    pub(crate) fn defcmd_error(&self) -> Option<&crate::Error> {
        Erased::as_any(&*self.inner).downcast_ref::<crate::Error>()
    }
}

/// `Debug` and `Any` together: `dyn Any + Debug` is not a valid trait object (`Debug` is not an
/// auto trait), and the downcast to [`crate::Error`] needs `Any`.
trait Erased: Any + Debug {
    fn as_any(&self) -> &(dyn Any + 'static);
}

impl<T: Debug + 'static> Erased for T {
    fn as_any(&self) -> &(dyn Any + 'static) {
        self
    }
}

impl Debug for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// What generated glue returns: a usage error found while converting values, or the command's
/// own error on its way to `main`.
pub enum GlueError {
    /// A usage error: defcmd prints it and exits 2.
    Usage(UsageError),
    /// The command's error: returned to `main` untouched, exit 1.
    Command(CommandError),
}

impl From<UsageError> for GlueError {
    fn from(e: UsageError) -> Self {
        GlueError::Usage(e)
    }
}

impl From<CommandError> for GlueError {
    fn from(e: CommandError) -> Self {
        GlueError::Command(e)
    }
}

/// A command's return value, turned into an exit code. An `Err` is carried to `main` instead of
/// being printed.
pub trait Output {
    /// Turns the value into an exit code; a command's `Err` becomes a [`CommandError`].
    fn report(self) -> Result<ExitCode, CommandError>;
}

/// The success types a `Result` may carry: `()` and `ExitCode`. Keeps `Result<Result<..>>` from
/// being an `Output`.
pub trait Success {
    fn exit_code(self) -> ExitCode;
}

impl Success for () {
    fn exit_code(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

impl Success for ExitCode {
    fn exit_code(self) -> ExitCode {
        self
    }
}

impl Output for () {
    fn report(self) -> Result<ExitCode, CommandError> {
        Ok(ExitCode::SUCCESS)
    }
}

impl Output for ExitCode {
    fn report(self) -> Result<ExitCode, CommandError> {
        Ok(self)
    }
}

impl<T: Success, E: Debug + 'static> Output for Result<T, E> {
    fn report(self) -> Result<ExitCode, CommandError> {
        match self {
            Ok(value) => Ok(value.exit_code()),
            Err(e) => Err(CommandError::new(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt;

    #[test]
    fn unit_is_success() {
        assert_eq!(().report().unwrap(), ExitCode::SUCCESS);
    }

    #[test]
    fn exit_code_passes_through() {
        assert_eq!(ExitCode::from(7).report().unwrap(), ExitCode::from(7));
    }

    #[test]
    fn ok_unit_and_ok_exit_code() {
        assert_eq!(Ok::<(), String>(()).report().unwrap(), ExitCode::SUCCESS);
        assert_eq!(
            Ok::<ExitCode, String>(ExitCode::from(3)).report().unwrap(),
            ExitCode::from(3)
        );
    }

    #[test]
    fn err_reaches_the_caller_with_the_errors_debug() {
        let err = Err::<(), _>(String::from("boom")).report().unwrap_err();
        // A plain `String` prints with its own `Debug`, quotes and all, like `main` would.
        assert_eq!(format!("{err:?}"), "\"boom\"");
    }

    #[test]
    fn err_boxed_error() {
        let boxed: Box<dyn std::error::Error> = "bad thing".into();
        let err = Err::<ExitCode, _>(boxed).report().unwrap_err();
        assert_eq!(format!("{err:?}"), "\"bad thing\"");
    }

    #[test]
    fn the_formatter_flags_reach_the_original_error() {
        struct Custom;
        impl fmt::Debug for Custom {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                if f.alternate() {
                    write!(f, "outer: inner")
                } else {
                    write!(f, "outer")
                }
            }
        }
        let err = Err::<(), _>(Custom).report().unwrap_err();
        assert_eq!(format!("{err:?}"), "outer");
        assert_eq!(format!("{err:#?}"), "outer: inner");
    }

    #[test]
    fn glue_errors_convert_from_both_kinds() {
        let usage: GlueError = UsageError::new("bad").into();
        let command: GlueError = CommandError::new("boom").into();
        assert!(matches!(usage, GlueError::Usage(_)));
        assert!(matches!(command, GlueError::Command(_)));
    }

    #[cfg(feature = "errors")]
    #[test]
    fn a_defcmd_error_is_recognised_among_the_erased() {
        let ce = CommandError::new(crate::Error::msg("x"));
        assert!(ce.defcmd_error().is_some());
        let ce = CommandError::new(String::from("x"));
        assert!(ce.defcmd_error().is_none());
    }
}
