use defcmd::command;

#[command]
fn copy(#[rest(passthrough, passthrough)] sources: Vec<String>) {
    let _ = sources;
}

fn main() {}