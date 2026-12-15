mod steps;

use cucumber::World as _;
use steps::ErpWorld;

#[tokio::main]
async fn main() {
    let features_path = std::env::var("BDD_FEATURES_PATH")
        .unwrap_or_else(|_| "specs-workspace/specs".to_string());
    ErpWorld::cucumber()
        .max_concurrent_scenarios(1)
        .fail_on_skipped()
        .run_and_exit(features_path)
        .await;
}
