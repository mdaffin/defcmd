//! A parsed view of a `#[command]` function: its doc comments and parameters.

use syn::ext::IdentExt;
use syn::parse::ParseStream;
use syn::{
    Attribute, Expr, ExprLit, FnArg, Ident, ItemFn, Lit, LitInt, LitStr, Meta, Pat, Token, Type,
};

/// How a parameter's type is treated, decided syntactically by the last path segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeKind {
    Bool,
    Option,
    Vec,
    Other,
}

/// What `#[parse(..)]` asked for.
#[derive(Clone)]
pub enum ParseAttr {
    /// `#[parse(from_str)]`: `T: FromStr`.
    FromStr,
    /// `#[parse(path::to::fn)]`: `fn(&OsStr) -> Result<T, E>` with `E: Display`.
    Function(syn::Path),
}

pub struct Param {
    /// The converter named by `#[parse(..)]`.
    pub parse: Option<ParseAttr>,
    pub ident: Ident,
    /// The parameter name without `r#`.
    pub name: String,
    pub doc: String,
    /// Marked `#[flag]`.
    pub flag: bool,
    /// Marked `#[rest]`.
    pub rest: bool,
    /// `#[rest(passthrough)]`: the rest collects the remaining tokens as they are.
    pub passthrough: bool,
    /// `#[rest(required)]`: the rest needs at least one value.
    pub required: bool,
    /// The long name given in `#[flag(--long)]`; the derived name is used when `None`.
    pub explicit_long: Option<String>,
    /// The short name given in `#[flag(-x)]`.
    pub short: Option<char>,
    /// Marked `#[flag(global)]`.
    pub global: bool,
    /// The env var name of `#[flag(env = "NAME")]`.
    pub env: Option<String>,
    /// The expression of `#[default(expr)]`.
    pub default: Option<Expr>,
    pub ty: Type,
    pub kind: TypeKind,
}

pub struct Command {
    pub doc: String,
    pub params: Vec<Param>,
}

/// The doc comment: each `#[doc]` line with one leading space removed, joined with `\n`, trimmed.
pub fn doc_of(attrs: &[Attribute]) -> String {
    let lines: Vec<String> = attrs
        .iter()
        .filter_map(|a| match &a.meta {
            Meta::NameValue(nv) if nv.path.is_ident("doc") => match &nv.value {
                Expr::Lit(ExprLit {
                    lit: Lit::Str(s), ..
                }) => {
                    let text = s.value();
                    Some(text.strip_prefix(' ').unwrap_or(&text).to_string())
                }
                _ => None,
            },
            _ => None,
        })
        .collect();
    lines.join("\n").trim().to_string()
}

/// The kind of `ty`, by the last segment of its path.
pub fn classify(ty: &Type) -> TypeKind {
    let Type::Path(path) = ty else {
        return TypeKind::Other;
    };
    match path.path.segments.last() {
        Some(seg) if seg.ident == "bool" => TypeKind::Bool,
        Some(seg) if seg.ident == "Option" => TypeKind::Option,
        Some(seg) if seg.ident == "Vec" => TypeKind::Vec,
        _ => TypeKind::Other,
    }
}

/// `T` of `Option<T>` or `Vec<T>` (by the last path segment), if `ty` has exactly one type argument.
pub fn inner_type(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    let seg = path.path.segments.last()?;
    let syn::PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    match (args.args.len(), args.args.first()) {
        (1, Some(syn::GenericArgument::Type(inner))) => Some(inner),
        _ => None,
    }
}

/// The names given in `#[flag(..)]`.
#[derive(Default)]
struct FlagNames {
    long: Option<String>,
    short: Option<char>,
    global: bool,
    env: Option<String>,
}

/// The words given in `#[rest(..)]`.
#[derive(Default)]
struct RestArgs {
    passthrough: bool,
    required: bool,
}

/// One word of a flag name: an identifier (keywords allowed) or an integer.
fn name_word(input: ParseStream) -> syn::Result<String> {
    if input.peek(LitInt) {
        let lit: LitInt = input.parse()?;
        Ok(lit.to_string())
    } else {
        Ok(Ident::parse_any(input)?.unraw().to_string())
    }
}

pub const LONG_NAME_RULE: &str =
    "a long flag name is ASCII letters, digits and hyphens, starting with a letter";

/// Whether `long` (without the leading `--`) is a legal long flag name.
pub fn valid_long_name(long: &str) -> bool {
    long.starts_with(|c: char| c.is_ascii_alphabetic())
        && long.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Parses the arguments of `#[flag(..)]`: `global`, `-x`, `--long`, `--long-name` and
/// `env = "NAME"`, comma separated, at most one of each. `-x` and `--long` are not Rust
/// expressions, so the tokens are read by hand.
fn parse_flag_names(input: ParseStream) -> syn::Result<FlagNames> {
    let mut names = FlagNames::default();
    while !input.is_empty() {
        // `global` is the one bare word: `#[flag(global)]`, `#[flag(global, -v, --verbose)]`.
        if input.peek(Ident) && input.fork().parse::<Ident>()? == "global" {
            let word: Ident = input.parse()?;
            if std::mem::replace(&mut names.global, true) {
                return Err(syn::Error::new(word.span(), "a flag is global only once"));
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
            continue;
        }
        // `env = "NAME"`: the value can also be given by an environment variable.
        if input.peek(Ident) && input.fork().parse::<Ident>()? == "env" {
            let word: Ident = input.parse()?;
            if !input.peek(Token![=]) {
                return Err(syn::Error::new(
                    word.span(),
                    "`env` needs a name: `env = \"NAME\"`",
                ));
            }
            input.parse::<Token![=]>()?;
            let lit: LitStr = input.parse()?;
            let name = lit.value();
            if name.is_empty() {
                return Err(syn::Error::new(
                    lit.span(),
                    "the env var name must not be empty",
                ));
            }
            if names.env.replace(name).is_some() {
                return Err(syn::Error::new(
                    word.span(),
                    "a flag reads its env var only once",
                ));
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
            continue;
        }
        let first: Token![-] = input.parse()?;
        if input.peek(Token![-]) {
            input.parse::<Token![-]>()?;
            let start = input.span();
            let mut long = name_word(input)?;
            while input.peek(Token![-]) {
                input.parse::<Token![-]>()?;
                long.push('-');
                long.push_str(&name_word(input)?);
            }
            if !valid_long_name(&long) {
                return Err(syn::Error::new(start, LONG_NAME_RULE));
            }
            if names.long.replace(long).is_some() {
                return Err(syn::Error::new(start, "a flag has only one long name"));
            }
        } else {
            let start = input.span();
            let word = name_word(input)?;
            let mut chars = word.chars();
            let short = match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => c,
                _ => {
                    return Err(syn::Error::new(
                        start,
                        "a short flag name is exactly one ASCII letter or digit",
                    ));
                }
            };
            if names.short.replace(short).is_some() {
                return Err(syn::Error::new_spanned(
                    first,
                    "a flag has only one short name",
                ));
            }
        }
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    Ok(names)
}

/// Parses the arguments of `#[rest(..)]`: `passthrough` and `required`, comma separated, at most
/// one each, in any order.
fn parse_rest_args(input: ParseStream) -> syn::Result<RestArgs> {
    let mut args = RestArgs::default();
    while !input.is_empty() {
        let word: Ident = input.parse()?;
        match word.to_string().as_str() {
            "passthrough" => {
                if std::mem::replace(&mut args.passthrough, true) {
                    return Err(syn::Error::new(
                        word.span(),
                        "a rest is passthrough only once",
                    ));
                }
            }
            "required" => {
                if std::mem::replace(&mut args.required, true) {
                    return Err(syn::Error::new(word.span(), "a rest is required only once"));
                }
            }
            other => {
                return Err(syn::Error::new(
                    word.span(),
                    format!("`#[rest]` takes only `passthrough` and `required`, not `{other}`"),
                ));
            }
        }
        if input.peek(Token![=]) {
            return Err(syn::Error::new(
                word.span(),
                format!("`{word}` takes no value"),
            ));
        }
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    Ok(args)
}

impl Command {
    pub fn from_fn(f: &ItemFn) -> syn::Result<Command> {
        let mut params = Vec::new();
        for arg in &f.sig.inputs {
            let FnArg::Typed(pat_type) = arg else {
                return Err(syn::Error::new_spanned(arg, "a command cannot take `self`"));
            };
            let Pat::Ident(pat) = &*pat_type.pat else {
                return Err(syn::Error::new_spanned(
                    &pat_type.pat,
                    "command parameters must be plain names",
                ));
            };
            let mut flag = false;
            let mut rest = false;
            let mut passthrough = false;
            let mut required = false;
            let mut optional = false;
            let mut names = FlagNames::default();
            let mut default = None;
            let mut parse = None;
            for attr in &pat_type.attrs {
                if attr.path().is_ident("doc") {
                    continue;
                }
                if attr.path().is_ident("flag") {
                    if flag {
                        return Err(syn::Error::new_spanned(attr, "duplicate `#[flag]`"));
                    }
                    flag = true;
                    names = match &attr.meta {
                        Meta::Path(_) => FlagNames::default(),
                        Meta::List(_) => attr.parse_args_with(parse_flag_names)?,
                        Meta::NameValue(_) => {
                            return Err(syn::Error::new_spanned(
                                attr,
                                "use `#[flag]` or `#[flag(-x, --long)]`",
                            ));
                        }
                    };
                } else if attr.path().is_ident("rest") {
                    if rest {
                        return Err(syn::Error::new_spanned(attr, "duplicate `#[rest]`"));
                    }
                    let args = match &attr.meta {
                        Meta::Path(_) => RestArgs::default(),
                        Meta::List(_) => attr.parse_args_with(parse_rest_args)?,
                        Meta::NameValue(_) => {
                            return Err(syn::Error::new_spanned(
                                attr,
                                "use `#[rest]` or `#[rest(passthrough, required)]`",
                            ));
                        }
                    };
                    rest = true;
                    passthrough = args.passthrough;
                    required = args.required;
                } else if attr.path().is_ident("optional") {
                    if optional {
                        return Err(syn::Error::new_spanned(attr, "duplicate `#[optional]`"));
                    }
                    let Meta::Path(_) = &attr.meta else {
                        return Err(syn::Error::new_spanned(
                            attr,
                            "`#[optional]` takes no arguments",
                        ));
                    };
                    optional = true;
                } else if attr.path().is_ident("count") {
                    return Err(syn::Error::new_spanned(
                        attr,
                        "`#[count]` is reserved: counted flags are not supported yet",
                    ));
                } else if attr.path().is_ident("parse") {
                    if parse.is_some() {
                        return Err(syn::Error::new_spanned(attr, "duplicate `#[parse]`"));
                    }
                    let Meta::List(_) = &attr.meta else {
                        return Err(syn::Error::new_spanned(
                            attr,
                            "`#[parse]` needs an argument: `#[parse(from_str)]` or `#[parse(path::to::fn)]`",
                        ));
                    };
                    let path: syn::Path = attr.parse_args()?;
                    parse = Some(if path.is_ident("from_str") {
                        ParseAttr::FromStr
                    } else {
                        ParseAttr::Function(path)
                    });
                } else if attr.path().is_ident("default") {
                    if default.is_some() {
                        return Err(syn::Error::new_spanned(attr, "duplicate `#[default]`"));
                    }
                    let Meta::List(_) = &attr.meta else {
                        return Err(syn::Error::new_spanned(
                            attr,
                            "`#[default]` needs a value: `#[default(expr)]`",
                        ));
                    };
                    default = Some(attr.parse_args::<Expr>()?);
                } else {
                    let name = attr
                        .path()
                        .get_ident()
                        .map_or_else(|| "?".to_string(), |i| i.to_string());
                    return Err(syn::Error::new_spanned(
                        attr,
                        format!("unknown parameter attribute `{name}`"),
                    ));
                }
            }
            let mut kind = classify(&pat_type.ty);
            if optional {
                // `type Maybe<T> = Option<T>`: the alias is not recognised syntactically, so
                // the attribute says to treat it as `Option<T>`. It needs the `T` to convert.
                if kind != TypeKind::Other || inner_type(&pat_type.ty).is_none() {
                    return Err(syn::Error::new_spanned(
                        &pat_type.ty,
                        "`#[optional]` marks a type alias of `Option<T>` written with one type \
                         argument, like `Maybe<String>`",
                    ));
                }
                kind = TypeKind::Option;
            }
            params.push(Param {
                parse,
                ident: pat.ident.clone(),
                name: pat.ident.unraw().to_string(),
                doc: doc_of(&pat_type.attrs),
                flag,
                rest,
                passthrough,
                required,
                explicit_long: names.long,
                short: names.short,
                global: names.global,
                env: names.env,
                default,
                ty: (*pat_type.ty).clone(),
                kind,
            });
        }
        Ok(Command {
            doc: doc_of(&f.attrs),
            params,
        })
    }
}

/// The words of `#[command("remote add")]`: one per level, relative to the root. Each must be
/// non-empty, free of whitespace, must not start with `-` and must not be `main`.
pub fn parse_path(lit: &syn::LitStr) -> syn::Result<Vec<String>> {
    let text = lit.value();
    let bad = |why: &str| Err(syn::Error::new(lit.span(), format!("command path {why}")));
    if text.trim().is_empty() {
        return bad("must not be empty");
    }
    // Split on single spaces so that doubled spaces show up as empty words.
    let words: Vec<String> = text.split(' ').map(str::to_string).collect();
    for word in &words {
        if word.is_empty() {
            return bad("must have exactly one space between words and none at the ends");
        }
        if word.chars().any(char::is_whitespace) {
            return bad("words must be separated by single spaces only");
        }
        if word.starts_with('-') {
            return bad(&format!("word `{word}` must not start with `-`"));
        }
        if word == "main" {
            return bad("must not contain `main`: the root is implied, so `main` is not a word");
        }
    }
    Ok(words)
}

/// What `#[command(..)]` says: an optional path string, then `alias = name` any number of times.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CommandAttr {
    pub path: Option<Vec<String>>,
    pub aliases: Vec<String>,
}

/// Parses the arguments of `#[command(..)]`: `"remote add", alias = rm, alias = "r-add"`.
pub fn parse_command_attr(input: ParseStream) -> syn::Result<CommandAttr> {
    let mut attr = CommandAttr::default();
    let mut first = true;
    while !input.is_empty() {
        if input.peek(syn::LitStr) {
            let lit: syn::LitStr = input.parse()?;
            if !first {
                return Err(syn::Error::new(
                    lit.span(),
                    "the path string must come first in `#[command(..)]`",
                ));
            }
            attr.path = Some(parse_path(&lit)?);
        } else {
            let key = Ident::parse_any(input)?;
            if key != "alias" {
                return Err(syn::Error::new(
                    key.span(),
                    "`#[command(..)]` takes a path string, like \"remote add\", and `alias = name`",
                ));
            }
            input.parse::<Token![=]>()?;
            let (word, span) = if input.peek(syn::LitStr) {
                let lit: syn::LitStr = input.parse()?;
                (lit.value(), lit.span())
            } else {
                let ident = Ident::parse_any(input)?;
                (ident.unraw().to_string(), ident.span())
            };
            check_alias(&word, span)?;
            if attr.aliases.contains(&word) {
                return Err(syn::Error::new(span, format!("duplicate alias `{word}`")));
            }
            attr.aliases.push(word);
        }
        first = false;
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    Ok(attr)
}

/// An alias is one word: non-empty, no whitespace, not starting with `-`, not `main`.
fn check_alias(word: &str, span: proc_macro2::Span) -> syn::Result<()> {
    let bad = |why: &str| Err(syn::Error::new(span, format!("alias `{word}` {why}")));
    if word.is_empty() {
        return bad("must not be empty");
    }
    if word.chars().any(char::is_whitespace) {
        return bad("must not contain whitespace");
    }
    if word.starts_with('-') {
        return bad("must not start with `-`");
    }
    if word == "main" {
        return bad("must not be `main`");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn command(f: ItemFn) -> Command {
        Command::from_fn(&f).unwrap()
    }

    fn error(f: ItemFn) -> String {
        match Command::from_fn(&f) {
            Ok(_) => panic!("expected an error"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn doc_lines_lose_one_leading_space_and_are_joined() {
        let f: ItemFn = parse_quote! {
            /// Print a greeting.
            ///
            /// Longer text,
            ///   indented.
            fn main() {}
        };
        assert_eq!(
            doc_of(&f.attrs),
            "Print a greeting.\n\nLonger text,\n  indented."
        );
    }

    #[test]
    fn no_doc_is_empty() {
        let f: ItemFn = parse_quote! { fn main() {} };
        assert_eq!(doc_of(&f.attrs), "");
    }

    #[test]
    fn non_doc_attributes_are_not_part_of_the_doc() {
        let f: ItemFn = parse_quote! {
            /// Text.
            #[allow(dead_code)]
            fn main() {}
        };
        assert_eq!(doc_of(&f.attrs), "Text.");
    }

    #[test]
    fn classifies_by_last_path_segment() {
        let kind = |t: Type| classify(&t);
        assert_eq!(kind(parse_quote!(bool)), TypeKind::Bool);
        assert_eq!(kind(parse_quote!(Option<String>)), TypeKind::Option);
        assert_eq!(
            kind(parse_quote!(std::option::Option<u8>)),
            TypeKind::Option
        );
        assert_eq!(kind(parse_quote!(Vec<String>)), TypeKind::Vec);
        assert_eq!(kind(parse_quote!(String)), TypeKind::Other);
        assert_eq!(kind(parse_quote!(std::path::PathBuf)), TypeKind::Other);
        assert_eq!(kind(parse_quote!(&str)), TypeKind::Other);
        // Aliases are not recognised.
        assert_eq!(kind(parse_quote!(Maybe<u8>)), TypeKind::Other);
    }

    #[test]
    fn inner_type_is_the_single_type_argument() {
        let ty: Type = parse_quote!(Option<std::path::PathBuf>);
        let inner = inner_type(&ty).unwrap();
        assert_eq!(quote::quote!(#inner).to_string(), "std :: path :: PathBuf");
        assert!(inner_type(&parse_quote!(String)).is_none());
        assert!(inner_type(&parse_quote!(HashMap<String, u8>)).is_none());
    }

    #[test]
    fn collects_params_with_docs_and_flags() {
        let c = command(parse_quote! {
            /// Print a greeting.
            fn main(
                /// Who to greet.
                name: String,
                /// Print in upper case.
                #[flag]
                shout: bool,
                times: Option<u8>,
            ) {}
        });
        assert_eq!(c.doc, "Print a greeting.");
        assert_eq!(c.params.len(), 3);
        let p = &c.params[0];
        assert_eq!(
            (p.name.as_str(), p.doc.as_str(), p.flag),
            ("name", "Who to greet.", false)
        );
        assert_eq!(p.kind, TypeKind::Other);
        let p = &c.params[1];
        assert_eq!(
            (p.name.as_str(), p.doc.as_str(), p.flag),
            ("shout", "Print in upper case.", true)
        );
        assert_eq!(p.kind, TypeKind::Bool);
        let p = &c.params[2];
        assert_eq!(
            (p.doc.as_str(), p.flag, p.kind),
            ("", false, TypeKind::Option)
        );
    }

    #[test]
    fn raw_identifiers_lose_the_prefix() {
        let c = command(parse_quote! { fn main(r#type: String) {} });
        assert_eq!(c.params[0].name, "type");
    }

    #[test]
    fn mut_bindings_are_fine() {
        let c = command(parse_quote! { fn main(mut x: String) {} });
        assert_eq!(c.params[0].name, "x");
    }

    #[test]
    fn rejects_self() {
        assert_eq!(
            error(parse_quote! { fn main(&self) {} }),
            "a command cannot take `self`"
        );
    }

    #[test]
    fn rejects_patterns_that_are_not_names() {
        assert_eq!(
            error(parse_quote! { fn main((a, b): (u8, u8)) {} }),
            "command parameters must be plain names"
        );
    }

    #[test]
    fn rejects_unknown_parameter_attributes() {
        assert_eq!(
            error(parse_quote! { fn main(#[bogus] x: String) {} }),
            "unknown parameter attribute `bogus`"
        );
    }

    fn names(f: ItemFn) -> (Option<String>, Option<char>) {
        let p = &command(f).params[0];
        (p.explicit_long.clone(), p.short)
    }

    #[test]
    fn flag_names_in_every_form() {
        let none = (None, None);
        assert_eq!(names(parse_quote! { fn main(#[flag] x: bool) {} }), none);
        assert_eq!(
            names(parse_quote! { fn main(#[flag(-f)] x: bool) {} }),
            (None, Some('f'))
        );
        assert_eq!(
            names(parse_quote! { fn main(#[flag(--jobs)] x: bool) {} }),
            (Some("jobs".into()), None)
        );
        assert_eq!(
            names(parse_quote! { fn main(#[flag(--jobs, -j)] x: bool) {} }),
            (Some("jobs".into()), Some('j'))
        );
        assert_eq!(
            names(parse_quote! { fn main(#[flag(-j, --jobs,)] x: bool) {} }),
            (Some("jobs".into()), Some('j'))
        );
    }

    #[test]
    fn global_is_a_bare_word_among_the_flag_names() {
        let global = |f: ItemFn| command(f).params[0].global;
        assert!(!global(parse_quote! { fn main(#[flag] x: bool) {} }));
        assert!(global(parse_quote! { fn main(#[flag(global)] x: bool) {} }));
        assert!(global(
            parse_quote! { fn main(#[flag(global, -v, --verbose)] x: bool) {} }
        ));
        assert!(global(
            parse_quote! { fn main(#[flag(-v, global)] x: bool) {} }
        ));
        assert_eq!(
            names(parse_quote! { fn main(#[flag(-v, global, --loud)] x: bool) {} }),
            (Some("loud".into()), Some('v'))
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(global, global)] x: bool) {} }),
            "a flag is global only once"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(globl)] x: bool) {} }),
            "expected `-`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(global -v)] x: bool) {} }),
            "expected `,`"
        );
    }
    #[test]
    fn env_name_comes_from_the_attribute() {
        let env = |f: ItemFn| command(f).params[0].env.clone();
        assert_eq!(env(parse_quote! { fn main(#[flag] x: bool) {} }), None);
        assert_eq!(
            env(parse_quote! { fn main(#[flag(env = "JOBS")] x: u8) {} }).as_deref(),
            Some("JOBS")
        );
        assert_eq!(
            env(parse_quote! { fn main(#[flag(-j, env = "JOBS")] x: u8) {} }).as_deref(),
            Some("JOBS")
        );
        assert_eq!(
            env(parse_quote! { fn main(#[flag(env = "JOBS", -j, --jobs)] x: u8) {} }).as_deref(),
            Some("JOBS")
        );
        assert_eq!(
            env(parse_quote! { fn main(#[flag(global, env = "DEPLOY_ENV")] x: String) {} })
                .as_deref(),
            Some("DEPLOY_ENV")
        );
    }

    #[test]
    fn bad_env_attributes_are_errors() {
        assert_eq!(
            error(parse_quote! { fn main(#[flag(env)] x: bool) {} }),
            "`env` needs a name: `env = \"NAME\"`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(env = "")] x: bool) {} }),
            "the env var name must not be empty"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(env = "A", env = "B")] x: bool) {} }),
            "a flag reads its env var only once"
        );
        // A near miss is still read as a bad flag name, not as `env`.
        assert_eq!(
            error(parse_quote! { fn main(#[flag(envv = "A")] x: bool) {} }),
            "expected `-`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(-j env = "A")] x: bool) {} }),
            "expected `,`"
        );
    }

    #[test]
    fn hyphenated_and_keyword_long_names() {
        let long = |f: ItemFn| names(f).0.unwrap();
        assert_eq!(
            long(parse_quote! { fn main(#[flag(--dry-run)] x: bool) {} }),
            "dry-run"
        );
        assert_eq!(
            long(parse_quote! { fn main(#[flag(--no-color-at-all)] x: bool) {} }),
            "no-color-at-all"
        );
        assert_eq!(
            long(parse_quote! { fn main(#[flag(--type)] x: bool) {} }),
            "type"
        );
        assert_eq!(
            long(parse_quote! { fn main(#[flag(--utf-8)] x: bool) {} }),
            "utf-8"
        );
    }

    #[test]
    fn bad_flag_names_are_errors() {
        let long = "a long flag name is ASCII letters, digits and hyphens, starting with a letter";
        let short = "a short flag name is exactly one ASCII letter or digit";
        assert_eq!(
            error(parse_quote! { fn main(#[flag(-ab)] x: bool) {} }),
            short
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(-é)] x: bool) {} }),
            short
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(--é)] x: bool) {} }),
            long
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(--r#a_b)] x: bool) {} }),
            long
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(--9a)] x: bool) {} }),
            long
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(-a, -b)] x: bool) {} }),
            "a flag has only one short name"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(--a, --b)] x: bool) {} }),
            "a flag has only one long name"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(-a --b)] x: bool) {} }),
            "expected `,`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag(a)] x: bool) {} }),
            "expected `-`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag = "x"] x: bool) {} }),
            "use `#[flag]` or `#[flag(-x, --long)]`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[flag] #[flag] x: bool) {} }),
            "duplicate `#[flag]`"
        );
    }

    #[test]
    fn default_keeps_its_expression() {
        let c = command(parse_quote! {
            fn main(#[flag] #[default(1 + 2)] n: u8, #[default("x")] s: String, t: String) {}
        });
        let shown = |p: &Param| p.default.as_ref().map(|e| quote::quote!(#e).to_string());
        assert_eq!(shown(&c.params[0]).as_deref(), Some("1 + 2"));
        assert_eq!(shown(&c.params[1]).as_deref(), Some("\"x\""));
        assert!(c.params[2].default.is_none());
    }

    #[test]
    fn bad_default_attributes_are_errors() {
        assert_eq!(
            error(parse_quote! { fn main(#[default] x: u8) {} }),
            "`#[default]` needs a value: `#[default(expr)]`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[default = 1] x: u8) {} }),
            "`#[default]` needs a value: `#[default(expr)]`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[default(1)] #[default(2)] x: u8) {} }),
            "duplicate `#[default]`"
        );
    }

    #[test]
    fn rest_arguments_are_bare_words_in_any_order() {
        let flags = |f: ItemFn| {
            let p = &command(f).params[0];
            (p.rest, p.passthrough, p.required)
        };
        assert_eq!(
            flags(parse_quote! { fn main(a: Vec<String>) {} }),
            (false, false, false)
        );
        assert_eq!(
            flags(parse_quote! { fn main(#[rest] a: Vec<String>) {} }),
            (true, false, false)
        );
        assert_eq!(
            flags(parse_quote! { fn main(#[rest(passthrough)] a: Vec<String>) {} }),
            (true, true, false)
        );
        assert_eq!(
            flags(parse_quote! { fn main(#[rest(required)] a: Vec<String>) {} }),
            (true, false, true)
        );
        assert_eq!(
            flags(parse_quote! { fn main(#[rest(passthrough, required)] a: Vec<String>) {} }),
            (true, true, true)
        );
        assert_eq!(
            flags(parse_quote! { fn main(#[rest(required, passthrough)] a: Vec<String>) {} }),
            (true, true, true)
        );
        assert_eq!(
            flags(parse_quote! { fn main(#[rest(passthrough,)] a: Vec<String>) {} }),
            (true, true, false)
        );
    }

    #[test]
    fn bad_rest_arguments_are_errors() {
        assert_eq!(
            error(parse_quote! { fn main(#[rest(passthrough, passthrough)] a: Vec<String>) {} }),
            "a rest is passthrough only once"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[rest(required, required)] a: Vec<String>) {} }),
            "a rest is required only once"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[rest(nope)] a: Vec<String>) {} }),
            "`#[rest]` takes only `passthrough` and `required`, not `nope`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[rest(passthrough = true)] a: Vec<String>) {} }),
            "`passthrough` takes no value"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[rest(passthrough required)] a: Vec<String>) {} }),
            "expected `,`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[rest = true] a: Vec<String>) {} }),
            "use `#[rest]` or `#[rest(passthrough, required)]`"
        );
        assert_eq!(
            error(parse_quote! { fn main(#[rest] #[rest] a: Vec<String>) {} }),
            "duplicate `#[rest]`"
        );
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    fn path(s: &str) -> Result<Vec<String>, String> {
        parse_path(&syn::LitStr::new(s, proc_macro2::Span::call_site())).map_err(|e| e.to_string())
    }

    #[test]
    fn words_are_split_on_spaces() {
        assert_eq!(path("add").unwrap(), ["add"]);
        assert_eq!(path("remote add").unwrap(), ["remote", "add"]);
        assert_eq!(path("a-b c_d").unwrap(), ["a-b", "c_d"]);
    }

    #[test]
    fn bad_paths_are_errors() {
        for bad in [
            "",
            " ",
            "a  b",
            " a",
            "a ",
            "a\tb",
            "a\nb",
            "-x",
            "a -x",
            "main",
            "remote main",
        ] {
            assert!(path(bad).is_err(), "{bad:?} should be rejected");
        }
        assert!(path("main").unwrap_err().contains("main"));
        assert!(path("a -x").unwrap_err().contains("-x"));
    }
    fn attr(tokens: proc_macro2::TokenStream) -> Result<CommandAttr, String> {
        syn::parse::Parser::parse2(parse_command_attr, tokens).map_err(|e| e.to_string())
    }

    #[test]
    fn command_attr_reads_path_and_aliases() {
        let a = attr(quote::quote!(
            "remote add",
            alias = rm,
            alias = "r-add",
            alias = r#type
        ))
        .unwrap();
        assert_eq!(a.path, Some(vec!["remote".to_string(), "add".to_string()]));
        assert_eq!(a.aliases, ["rm", "r-add", "type"]);
        assert_eq!(attr(quote::quote!()).unwrap(), CommandAttr::default());
        assert_eq!(attr(quote::quote!(alias = rm)).unwrap().path, None);
        // `fn` is a keyword and still a fine alias.
        assert_eq!(attr(quote::quote!(alias = fn)).unwrap().aliases, ["fn"]);
    }

    #[test]
    fn command_attr_rejects_bad_aliases_and_unknown_keys() {
        let err = |t| attr(t).unwrap_err();
        assert_eq!(err(quote::quote!(alias = "")), "alias `` must not be empty");
        assert_eq!(
            err(quote::quote!(alias = "a b")),
            "alias `a b` must not contain whitespace"
        );
        assert_eq!(
            err(quote::quote!(alias = "-x")),
            "alias `-x` must not start with `-`"
        );
        assert_eq!(
            err(quote::quote!(alias = main)),
            "alias `main` must not be `main`"
        );
        assert_eq!(
            err(quote::quote!(alias = rm, alias = rm)),
            "duplicate alias `rm`"
        );
        assert_eq!(
            err(quote::quote!(alias = rm, "a")),
            "the path string must come first in `#[command(..)]`"
        );
        assert!(err(quote::quote!(name = x)).starts_with("`#[command(..)]` takes a path string"));
        assert!(err(quote::quote!(alias rm)).contains("expected `=`"));
    }
}
