use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Start an HTTP tunnel to a local port.",
    long_about = "Start an HTTP tunnel to a local port and request a stable public \
endpoint on the shared wildcard domain.",
    after_help = "\
Examples:
  grip http 3000
  grip http 8080 --path /api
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
}
