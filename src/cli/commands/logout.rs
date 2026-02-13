use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Clear local auth state for this CLI.",
    long_about = "Clear local auth state for this CLI and require re-authentication \
before creating new tunnels.",
    after_help = "\
Examples:
  grip logout
"
)]
pub struct LogoutCommand {}
