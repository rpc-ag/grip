use grip::runtime::actor_graph::{
    load_mailbox_capacities_from_path, ActorMailboxCapacities, MailboxCapacityProfile,
};
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn config_smoke_loads_dev_capacity_profile() {
    assert_profile_loads("dev", MailboxCapacityProfile::Dev);
}

#[test]
fn config_smoke_loads_default_capacity_profile() {
    assert_profile_loads("default", MailboxCapacityProfile::Default);
}

#[test]
fn config_smoke_loads_high_throughput_capacity_profile() {
    assert_profile_loads("high-throughput", MailboxCapacityProfile::HighThroughput);
}

fn assert_profile_loads(config_profile: &str, expected_profile: MailboxCapacityProfile) {
    let config_path = temp_config_path();
    std::fs::write(
        &config_path,
        format!("mailbox_capacity_profile = \"{config_profile}\"\n"),
    )
    .expect("config file should be writable");

    let capacities = load_mailbox_capacities_from_path(&config_path)
        .expect("capacity profile should load from config");
    assert_eq!(
        capacities,
        ActorMailboxCapacities::for_profile(expected_profile)
    );

    let _ = std::fs::remove_file(config_path);
}

fn temp_config_path() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be monotonic")
        .as_nanos();
    std::env::temp_dir().join(format!("grip-capacity-profile-{nanos}.toml"))
}
