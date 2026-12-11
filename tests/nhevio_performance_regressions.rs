use zalo_rust::performance::{Hardware, Profile};

#[test]
fn balanced_keeps_the_existing_texture_budget_when_hardware_is_unknown() {
    let policy = Profile::Balanced.policy(Hardware::default());
    assert_eq!(policy.texture_bytes, 24 * 1024 * 1024);
    assert!(policy.animate);
    assert!(!policy.faster_transitions);
}

#[test]
fn memory_pressure_limits_cache_without_forcing_animations() {
    let hardware = Hardware {
        memory_load_percent: Some(94),
        on_ac: Some(true),
        ..Hardware::default()
    };
    let policy = Profile::Eco.policy(hardware);
    assert_eq!(policy.texture_bytes, 8 * 1024 * 1024);
    assert!(!policy.animate);
}

#[test]
fn faster_transitions_require_performance_mode_and_known_ac_power() {
    let on_battery = Hardware {
        on_ac: Some(false),
        ..Hardware::default()
    };
    assert!(!Profile::Performance.policy(on_battery).faster_transitions);
    assert!(
        !Profile::Performance
            .policy(Hardware::default())
            .faster_transitions
    );
    assert!(
        Profile::Performance
            .policy(Hardware {
                on_ac: Some(true),
                ..Hardware::default()
            })
            .faster_transitions
    );
}
