use defcmd::command;

#[command]
fn copy(#[rest(nope)] sources: Vec<String>) {
    let _ = sources;
}

fn main() {}