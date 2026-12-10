mod steps;

use cucumber::writer::Stats;
use cucumber::{World, cli};

use crate::steps::world::JaqenWorld;

#[tokio::main]
async fn main() {
    let failed = JaqenWorld::cucumber()
        .with_cli(cli::Opts::<_, _, _, cli::Empty>::default())
        .fail_on_skipped()
        .max_concurrent_scenarios(1)
        .run("tests/features")
        .await
        .execution_has_failed();
    if failed {
        std::process::exit(1);
    }
}
