pub mod http;
pub mod login;
pub mod logout;
pub mod status;
pub mod tcp;

use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum Command {
    Login(login::LoginCommand),
    Http(http::HttpCommand),
    Tcp(tcp::TcpCommand),
    Status(status::StatusCommand),
    Logout(logout::LogoutCommand),
}
