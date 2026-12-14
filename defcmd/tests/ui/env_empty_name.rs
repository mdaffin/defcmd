use defcmd::command;

#[command]
fn run(#[flag(env = "")] verbose: bool) {
    let _ = verbose;
}

fn main() {}