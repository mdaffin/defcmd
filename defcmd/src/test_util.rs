//! Helpers for building descriptors by hand in tests.

use crate::spec::{ParamKind, ParamSpec};
use crate::value::FromArg;

pub const fn positional(name: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        kind: ParamKind::Positional,
        long: None,
        short: None,
        doc: "",
        type_name: <String as FromArg>::type_name,
        possible_values: <String as FromArg>::possible_values,
        default_display: None,
        optional: false,
        rest: false,
        passthrough: false,
        required: false,
        repeatable: false,
        negatable: false,
        global: false,
        env: None,
    }
}

pub const fn switch(name: &'static str, long: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        kind: ParamKind::Switch,
        long: Some(long),
        short: None,
        doc: "",
        type_name: <bool as FromArg>::type_name,
        possible_values: <bool as FromArg>::possible_values,
        default_display: None,
        optional: false,
        rest: false,
        passthrough: false,
        required: false,
        repeatable: false,
        negatable: false,
        global: false,
        env: None,
    }
}

pub const fn documented(p: ParamSpec, doc: &'static str) -> ParamSpec {
    ParamSpec { doc, ..p }
}

/// A value flag (`--long <string>`).
pub const fn flag(name: &'static str, long: &'static str) -> ParamSpec {
    ParamSpec {
        kind: ParamKind::Flag,
        type_name: <String as FromArg>::type_name,
        possible_values: <String as FromArg>::possible_values,
        ..switch(name, long)
    }
}

pub const fn with_short(p: ParamSpec, short: char) -> ParamSpec {
    ParamSpec {
        short: Some(short),
        ..p
    }
}

pub const fn optional(p: ParamSpec) -> ParamSpec {
    ParamSpec {
        optional: true,
        ..p
    }
}

pub const fn rest(p: ParamSpec) -> ParamSpec {
    ParamSpec { rest: true, ..p }
}

/// The macro never emits `passthrough` without `rest`, so this sets both.
pub const fn rest_passthrough(p: ParamSpec) -> ParamSpec {
    ParamSpec {
        rest: true,
        passthrough: true,
        ..p
    }
}

/// The macro never emits `required` without `rest`, so this sets both.
pub const fn rest_required(p: ParamSpec) -> ParamSpec {
    ParamSpec {
        rest: true,
        required: true,
        ..p
    }
}

pub const fn repeatable(p: ParamSpec) -> ParamSpec {
    ParamSpec {
        repeatable: true,
        ..p
    }
}

/// `p` marked as a switch that also accepts `--no-<long>`.
pub const fn negatable(p: ParamSpec) -> ParamSpec {
    ParamSpec {
        negatable: true,
        ..p
    }
}

pub const fn global(p: ParamSpec) -> ParamSpec {
    ParamSpec { global: true, ..p }
}

pub const fn with_env(p: ParamSpec, env: &'static str) -> ParamSpec {
    ParamSpec {
        env: Some(env),
        ..p
    }
}
