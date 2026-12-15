mod steps;

use cucumber::World as _;
use steps::ErpWorld;

#[tokio::main]
async fn main() {
    ErpWorld::cucumber()
        .max_concurrent_scenarios(1)
        .fail_on_skipped()
        .run_and_exit("specs-workspace/specs")
        .await;
}
