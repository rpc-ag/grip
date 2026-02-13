use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Start a TCP tunnel to a local port.",
    long_about = "Start a TCP tunnel to a local port for protocols that require raw \
socket forwarding.",
    after_help = "\
Examples:
  grip tcp 5432
  grip tcp 6379
"
)]
pub struct TcpCommand {
    #[arg(value_name = "PORT", value_parser = clap::value_parser!(u16).range(1..))]
    pub port: u16,
}
