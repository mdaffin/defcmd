use defcmd::command;

type Maybe<T> = Option<T>;

#[command]
fn copy(target: Option<String>, #[rest(passthrough)] sources: Vec<String>) {
    let _ = (target, sources);
}

#[command]
fn rename(#[optional] target: Maybe<String>, #[rest(passthrough)] sources: Vec<String>) {
    let _ = (target, sources);
}

fn main() {}