use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Run an HTTP tunnel agent for a local port.",
    long_about = "Run an HTTP tunnel agent for a local port and request a stable public \
endpoint on the shared wildcard domain. By default this command stays running until interrupted \
so edge traffic can be forwarded to your local service. While running, the CLI periodically \
checks tunnel registration and re-registers it if edge restarts clear in-memory state.",
    after_help = "\
Examples:
  grip http 3000
  grip http 8080 --path /api
  grip http 8080 --tunnel-id 01khnmrv31bsawtp3k4t0p44dv
  grip http 8080 --oneshot
"
)]
pub struct HttpCommand {
    #[arg(value_name = "PORT", value_parser = clap::value_parser!(u16).range(1..))]
    pub port: u16,
    #[arg(
        long,
        default_value = "/",
        value_name = "PATH",
        help = "Path prefix on the public endpoint."
    )]
    pub path: String,
    #[arg(
        long,
        default_value_t = false,
        help = "Create the HTTP tunnel and exit without running the local relay agent."
    )]
    pub oneshot: bool,
    #[arg(
        long,
        value_name = "ULID",
        help = "Optional tunnel ULID to reserve instead of auto-generating one."
    )]
    pub tunnel_id: Option<String>,
}
