use defcmd::command;

/// The root.
#[command]
fn main(
    /// Number of jobs.
    #[flag(env = "JOBS")]
    #[default(4)]
    jobs: usize,
    /// Print extra detail.
    #[flag(-v, env = "VERBOSE")]
    verbose: bool,
) {
    let _ = (jobs, verbose);
}