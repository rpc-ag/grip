use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Show tunnel and reconnect status.",
    long_about = "Show tunnel and reconnect status. Non-interactive output is the \
default for scripts; opt in with --live for the interactive dashboard.",
    after_help = "\
Examples:
  grip status
  grip status --live
"
)]
pub struct StatusCommand {
    #[arg(
        long,
        default_value_t = false,
        help = "Enable live ratatui dashboard output (opt-in)."
    )]
    pub live: bool,
}
