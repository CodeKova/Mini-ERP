mod steps;

use cucumber::World as _;
use steps::ErpWorld;

fn main() {
    let handle = std::thread::Builder::new()
        .name("bdd-runner".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(async {
                let features_path = std::env::var("BDD_FEATURES_PATH")
                    .unwrap_or_else(|_| "specs-workspace/specs".to_string());
                ErpWorld::cucumber()
                    .max_concurrent_scenarios(1)
                    .fail_on_skipped()
                    .run_and_exit(features_path)
                    .await;
            });
        })
        .expect("spawn bdd-runner");
    handle.join().expect("join bdd-runner");
}
