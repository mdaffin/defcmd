use defcmd::command;

#[command]
fn run(#[flag(env = "A", env = "B")] verbose: bool) {
    let _ = verbose;
}

fn main() {}