use clap::Args;

#[derive(Debug, Args)]
#[command(
    about = "Authenticate this CLI with an access token.",
    long_about = "Authenticate this CLI with an access token so tunnel commands can \
create and manage resources on the target edge.",
    after_help = "\
Examples:
  grip login --token <TOKEN>
"
)]
pub struct LoginCommand {
    #[arg(long, value_name = "TOKEN", help = "Access token issued by the edge.")]
    pub token: String,
}
