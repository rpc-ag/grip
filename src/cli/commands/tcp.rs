use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Start a TCP tunnel to a local port.",
    long_about = "Start a TCP tunnel to a local port for protocols that require raw \
socket forwarding. By default this command stays running until interrupted and \
periodically re-registers the tunnel if edge restarts clear in-memory state.",
    after_help = "\
Examples:
  grip tcp 5432
  grip tcp 6379
  grip tcp 5432 --tunnel-id 01khnmrv31bsawtp3k4t0p44dv
  grip tcp 5432 --oneshot
"
)]
pub struct TcpCommand {
    #[arg(value_name = "PORT", value_parser = clap::value_parser!(u16).range(1..))]
    pub port: u16,
    #[arg(
        long,
        default_value_t = false,
        help = "Create the TCP tunnel and exit without running the registration heartbeat."
    )]
    pub oneshot: bool,
    #[arg(
        long,
        value_name = "ULID",
        help = "Optional tunnel ULID to reserve instead of auto-generating one."
    )]
    pub tunnel_id: Option<String>,
}
