use std::{env, process::ExitCode};

use colored::Colorize;

fn main() -> ExitCode {
    let mut read_path: Option<String> = None;
    let mut dry_run = false;

    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--dry-run" | "-n" => dry_run = true,
            _ if arg.starts_with('-') => {
                eprintln!("Unknown flag: {arg}");
                return ExitCode::FAILURE;
            }
            _ => {
                if read_path.is_none() {
                    read_path = Some(arg);
                } else {
                    eprintln!("Unexpected extra argument: {arg}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }

    let Some(read_path) = read_path else {
        eprintln!("No path to read provided");
        return ExitCode::FAILURE;
    };

    let config_path = match env::var("FRELOC_CONFIG") {
        Ok(s) => s,
        Err(_) => {
            println!(
                "FRELOC_CONFIG variable not found, loading default config path: ~/.config/freloc.yaml"
            );
            String::from("~/.config/freloc.yaml")
        }
    };

    match freloc::run(read_path, config_path, dry_run) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", "Freloc Error".red().bold());
            ExitCode::FAILURE
        }
    }
}
