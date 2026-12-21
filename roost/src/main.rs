use clap::Parser;

use roost::cli::{print_error, run, Cli};

fn main() {
    let cli = Cli::parse();
    match run(cli) {
        Ok(Some(result)) => {
            match serde_json::to_string_pretty(&result) {
                Ok(text) => println!("{text}"),
                Err(err) => {
                    eprintln!("roost: failed to encode result: {err}");
                    std::process::exit(1);
                }
            }
        }
        Ok(None) => {}
        Err(err) => {
            print_error(&err);
            std::process::exit(1);
        }
    }
}
