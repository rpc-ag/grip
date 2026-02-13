use grip::transport::profile::{
    load_transport_profile_settings_from_path, TransportProfile, TransportProfileSettings,
};
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn config_smoke_loads_dev_transport_profile() {
    assert_profile_loads("dev", TransportProfile::Dev);
}

#[test]
fn config_smoke_loads_default_transport_profile() {
    assert_profile_loads("default", TransportProfile::Default);
}

#[test]
fn config_smoke_loads_high_throughput_transport_profile() {
    assert_profile_loads("high-throughput", TransportProfile::HighThroughput);
}

fn assert_profile_loads(config_profile: &str, expected_profile: TransportProfile) {
    let config_path = temp_config_path();
    std::fs::write(
        &config_path,
        format!("transport_profile = \"{config_profile}\"\n"),
    )
    .expect("config file should be writable");

    let settings = load_transport_profile_settings_from_path(&config_path)
        .expect("transport profile should load from config");
    assert_eq!(
        settings,
        TransportProfileSettings::for_profile(expected_profile)
    );

    let _ = std::fs::remove_file(config_path);
}

fn temp_config_path() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be monotonic")
        .as_nanos();
    std::env::temp_dir().join(format!("grip-transport-profile-{nanos}.toml"))
}
