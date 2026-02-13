use clap::Parser;
use grip::cli::validation::{validate, ValidatedCommand};
use grip::cli::Cli;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let validated = match validate(cli) {
        Ok(validated) => validated,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(2);
        }
    };

    match validated.command {
        ValidatedCommand::Login(_) => println!("login command accepted"),
        ValidatedCommand::Http(http) => {
            println!("http tunnel requested on local port {}", http.port)
        }
        ValidatedCommand::Tcp(tcp) => println!("tcp tunnel requested on local port {}", tcp.port),
        ValidatedCommand::Status(status) => {
            if status.live {
                println!("status requested in live mode")
            } else {
                println!("status requested in plain mode")
            }
        }
        ValidatedCommand::Logout => println!("logout command accepted"),
    }
    ExitCode::SUCCESS
}
