pub mod commands;
pub mod validation;

use clap::Parser;

pub const HELP_CONVENTIONS: &str = "\
Help conventions:
  - Commands use verb-first names and stable argument ordering.
  - Long help includes concrete examples for copy/paste workflows.

Exit codes:
  0 = success
  2 = usage/configuration error
  10+ = runtime/operator error
";

#[derive(Debug, Parser)]
#[command(
    name = "grip",
    bin_name = "grip",
    version,
    about = "Expose local services through a self-hosted tunnel.",
    long_about = "Expose local services through a self-hosted tunnel. Use `grip http` for HTTP/gRPC services, `grip tcp` for TCP tunnel lifecycle operations, and `grip ssh` to share a local terminal with a browser. Run `grip <COMMAND> --help` for examples and option details.",
    after_help = HELP_CONVENTIONS,
    subcommand_required = true,
    arg_required_else_help = true
)]
pub struct Cli {
    #[arg(
        long,
        global = true,
        value_name = "PROFILE",
        help = "Runtime profile (`production`, `debug`, `chaos`, `introspection`).",
        long_help = "Runtime profile (`production`, `debug`, `chaos`, `introspection`). Resolution order: `--profile` > `GRIP_PROFILE` > config file > `production`."
    )]
    pub profile: Option<String>,

    #[arg(
        long,
        global = true,
        value_name = "EDGE_URL",
        help = "Edge base URL (default: http://localhost:8787).",
        long_help = "Edge base URL used by CLI commands that call the control API. Resolution order: `--edge-url` > `GRIP_EDGE_BASE_URL` > `http://localhost:8787`."
    )]
    pub edge_url: Option<String>,

    #[command(subcommand)]
    pub command: commands::Command,
}
