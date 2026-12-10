use std::process::ExitCode;

use jaqen::composition::logging::log_layer;
use jaqen::composition::panic_guard::{guarded, install_panic_hook};
use jaqen::composition::pseudonymize::pseudonymize;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

fn main() -> ExitCode {
    install_panic_hook();
    guarded(run)
}

fn run() -> ExitCode {
    tracing_subscriber::registry()
        .with(log_layer(EnvFilter::from_default_env(), std::io::stderr))
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => pseudonymize(),
        ["--version"] => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: jaqen [--version] (reads {{\"texts\": [...]}} on standard input)");
            ExitCode::from(2)
        }
    }
}
