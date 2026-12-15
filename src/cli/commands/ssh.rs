use clap::{Args, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Args)]
#[command(
    about = "Share a local terminal through a browser session.",
    long_about = "Start a locally managed PTY (or bridge an OpenSSH target) and share it through a browser terminal. The owner watches output in this terminal. The local agent connects outward, so no inbound port is required. The browser participant does not need Grip or Cargo installed. The participant can run commands with the permissions of the selected target; visible terminal output is shared with the owner. Non-echoed password input is not mirrored. Exiting the default local shell starts a fresh shell on the same share. An exited SSH or Docker target leaves the share open and can be restarted by the owner with Ctrl+R. Use `grip ssh invite <SHARE_ID>` to mint a separate one-use link for another participant; every invite joins the same shared PTY, with one driver and other viewers read-only. macOS and Linux are supported for the local PTY.",
    after_help = "\
Examples:
  grip ssh
  grip ssh list
  grip ssh sessions <SHARE_ID>
  grip ssh invite <SHARE_ID>
  grip ssh stop <SHARE_ID>
  grip ssh --cwd ./project
  grip ssh --docker dev-container
  grip ssh --ssh user@staging-box
  grip ssh --readonly --approve --ttl-secs 1800

Owner controls:
  Ctrl+W  Toggle local PTY output watch (off by default)
  Ctrl+G  Toggle owner input control (the browser is notified)
  Ctrl+R  Restart an exited SSH/Docker target
  Ctrl+K  End the share and terminate the local PTY
  Ctrl+C  Also ends the share while the owner is watching
  q       End the share while the owner is watching

Authentication:
  `--ssh user@host` uses your local OpenSSH config and keys. OpenSSH may ask
  for a password or key passphrase in the terminal; Grip does not store it.
"
)]
pub struct SshCommand {
    #[command(subcommand)]
    pub action: Option<SshAction>,

    #[arg(
        long,
        value_name = "PATH",
        help = "Start the local PTY in this directory."
    )]
    pub cwd: Option<PathBuf>,

    #[arg(
        long,
        value_name = "CONTAINER",
        conflicts_with = "ssh",
        help = "Run the terminal inside this Docker container."
    )]
    pub docker: Option<String>,

    #[arg(
        long,
        value_name = "USER@HOST",
        conflicts_with_all = ["docker", "cwd"],
        help = "Bridge an SSH client session to this target using local SSH config/keys."
    )]
    pub ssh: Option<String>,

    #[arg(
        long,
        default_value_t = false,
        help = "Let the participant watch without sending terminal input."
    )]
    pub readonly: bool,

    #[arg(
        long,
        default_value_t = false,
        help = "Require the owner to approve each participant before they can join."
    )]
    pub approve: bool,

    #[arg(
        long,
        default_value_t = 3_600,
        value_name = "SECONDS",
        help = "Share lifetime in seconds (60–86400)."
    )]
    pub ttl_secs: u64,
}

#[derive(Debug, Subcommand)]
pub enum SshAction {
    /// List your active SSH agents/shares and participant connection states.
    List,
    /// List participants in one SSH share.
    Sessions {
        #[arg(value_name = "SHARE_ID")]
        share_id: String,
    },
    /// Mint a new one-time browser invite for an active share.
    Invite {
        #[arg(value_name = "SHARE_ID")]
        share_id: String,
    },
    /// Stop an SSH share and invalidate its browser links.
    Stop {
        #[arg(value_name = "SHARE_ID")]
        share_id: String,
    },
}
