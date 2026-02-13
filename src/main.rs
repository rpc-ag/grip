use clap::Parser;
use grip::cli::{commands::Command, Cli};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Login(_) => println!("login command accepted"),
        Command::Http(http) => println!("http tunnel requested on local port {}", http.port),
        Command::Tcp(tcp) => println!("tcp tunnel requested on local port {}", tcp.port),
        Command::Status(status) => {
            if status.live {
                println!("status requested in live mode")
            } else {
                println!("status requested in plain mode")
            }
        }
        Command::Logout(_) => println!("logout command accepted"),
    }
    ExitCode::SUCCESS
}
