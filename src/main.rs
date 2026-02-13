use clap::Parser;
use grip::cli::validation::{validate, ValidatedCommand};
use grip::cli::Cli;
use grip::error::GripError;
use grip::status::{render_live, render_plain, StatusSnapshot};
use miette::Report;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let exit_code = err.exit_code();
            eprintln!("{:?}", Report::new(err));
            ExitCode::from(exit_code)
        }
    }
}

fn run() -> Result<(), GripError> {
    let cli = Cli::parse();
    let validated = validate(cli)?;

    match validated.command {
        ValidatedCommand::Login(_) => println!("login command accepted"),
        ValidatedCommand::Http(http) => {
            println!("http tunnel requested on local port {}", http.port)
        }
        ValidatedCommand::Tcp(tcp) => println!("tcp tunnel requested on local port {}", tcp.port),
        ValidatedCommand::Status(status) => {
            let snapshot = StatusSnapshot::sample();
            if status.live {
                println!("{}", render_live(&snapshot))
            } else {
                println!("{}", render_plain(&snapshot))
            }
        }
        ValidatedCommand::Logout => println!("logout command accepted"),
    }
    Ok(())
}
