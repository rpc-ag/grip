use grip::runtime::actor_graph::{
    load_mailbox_capacities_from_path, ActorMailboxCapacities, MailboxCapacityProfile,
};
use std::io::Write;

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
    let mut config_file = tempfile::NamedTempFile::new().expect("temp config file should exist");
    write!(
        config_file,
        "mailbox_capacity_profile = \"{config_profile}\"\n"
    )
    .expect("config file should be writable");
    config_file
        .flush()
        .expect("config file should be flushed before read");
    let config_path = config_file.path();

    let capacities = load_mailbox_capacities_from_path(&config_path)
        .expect("capacity profile should load from config");
    assert_eq!(
        capacities,
        ActorMailboxCapacities::for_profile(expected_profile)
    );
}
