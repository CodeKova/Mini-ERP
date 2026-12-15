mod steps;

use cucumber::World as _;
use steps::ErpWorld;

#[tokio::main]
async fn main() {
    ErpWorld::cucumber()
        .fail_on_skipped()
        .run_and_exit("specs-workspace/specs")
        .await;
}
