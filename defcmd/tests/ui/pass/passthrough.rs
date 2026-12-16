use defcmd::command;

/// The root.
#[command]
fn main() {}

#[command]
fn passthrough(#[rest(passthrough)] args: Vec<String>) {
    let _ = args;
}

#[command]
fn required(#[rest(required)] args: Vec<String>) {
    let _ = args;
}

#[command]
fn both(#[rest(passthrough, required)] args: Vec<String>) {
    let _ = args;
}

#[command]
fn both_reversed(#[rest(required, passthrough)] args: Vec<String>) {
    let _ = args;
}

#[command]
fn default_positional(#[default(".")] dir: String, #[rest(passthrough)] args: Vec<String>) {
    let _ = (dir, args);
}