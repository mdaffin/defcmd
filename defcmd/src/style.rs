use std::io::IsTerminal;

/// Whether and how the report style decorates its labels.
///
/// Built by [`Style::detect`] at real-stdio entry points, so library-driven
/// runs can pick the style themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    color: bool,
}

impl Style {
    /// Resolve the style from the environment and whether `stream` is a terminal.
    ///
    /// `CLICOLOR_FORCE=1` forces colour even when piped; otherwise `NO_COLOR`,
    /// `CLICOLOR=0`, `TERM=dumb`, or a non-terminal stream mean plain.
    pub(crate) fn detect(stream: &impl IsTerminal) -> Self {
        if std::env::var_os("CLICOLOR_FORCE") == Some("1".into()) {
            return Self::colored();
        }
        let off = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
            || std::env::var_os("CLICOLOR") == Some("0".into())
            || std::env::var_os("TERM") == Some("dumb".into())
            || !stream.is_terminal();
        if off { Self::plain() } else { Self::colored() }
    }

    /// Plain text, no escapes.
    pub(crate) fn plain() -> Self {
        Self { color: false }
    }

    /// Always emit colour, whatever the environment says.
    pub(crate) fn colored() -> Self {
        Self { color: true }
    }

    pub(crate) fn red(&self, s: &str) -> String {
        self.paint("\x1b[31m", s)
    }

    pub(crate) fn green(&self, s: &str) -> String {
        self.paint("\x1b[32m", s)
    }

    pub(crate) fn bold(&self, s: &str) -> String {
        self.paint("\x1b[1m", s)
    }

    fn paint(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("{code}{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_is_plain() {
        let s = Style::plain();
        assert_eq!(s.red("error:"), "error:");
        assert_eq!(s.green("tip:"), "tip:");
        assert_eq!(s.bold("Caused by:"), "Caused by:");
    }

    #[test]
    fn colored_wraps_labels() {
        let s = Style::colored();
        assert_eq!(s.red("error:"), "\x1b[31merror:\x1b[0m");
        assert_eq!(s.green("tip:"), "\x1b[32mtip:\x1b[0m");
        assert_eq!(s.bold("Caused by:"), "\x1b[1mCaused by:\x1b[0m");
    }
}
