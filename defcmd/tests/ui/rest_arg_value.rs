use defcmd::command;

#[command]
fn copy(#[rest(passthrough = true)] sources: Vec<String>) {
    let _ = sources;
}

fn main() {}