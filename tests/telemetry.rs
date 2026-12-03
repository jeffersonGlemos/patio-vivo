use app::services::telemetry::Telemetry;
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_measures_its_own_process_and_the_host(_app: Application) -> laravel::Result<()> {
    let telemetry = laravel::resolve::<Telemetry>().await?;

    let load = telemetry.sample();

    assert!(load.app.memory_mb > 1.0);
    assert!(load.host_memory_total_mb >= load.host_memory_used_mb);
    assert!(load.cores > 0);
    assert_eq!(telemetry.latest(), load);

    Ok(())
}
