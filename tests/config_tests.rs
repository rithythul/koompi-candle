use koompi::config::settings::KoompiConfig;

#[test]
fn test_default_config_ai() {
    let config = KoompiConfig::default();
    assert_eq!(config.ai.port, 8000);
    assert_eq!(config.ai.host, "127.0.0.1");
    assert_eq!(config.ai.context_length, 4096);
    assert_eq!(config.ai.max_tokens, 2048);
    assert_eq!(config.ai.temperature, 0.7);
    assert_eq!(config.ai.batch_size, 32);
    assert!(config.ai.model_dir.is_empty());
}

#[test]
fn test_default_config_pkg() {
    let config = KoompiConfig::default();
    assert!(config.pkg.aur_enabled);
    assert_eq!(config.pkg.aur_helper, "auto");
    assert!(config.pkg.confirm);
    assert!(config.pkg.color);
}

#[test]
fn test_default_config_general() {
    let config = KoompiConfig::default();
    assert_eq!(config.general.log_level, "info");
}

#[test]
fn test_default_config_sys() {
    let config = KoompiConfig::default();
    assert!(config.sys.health_warnings);
}

#[test]
fn test_config_dir_paths() {
    let config_dir = koompi::config::settings::config_dir();
    assert!(config_dir.to_string_lossy().contains("koompi"));

    let config_file = koompi::config::settings::config_file();
    assert!(config_file.to_string_lossy().ends_with("config.toml"));

    let models_dir = koompi::config::settings::models_dir();
    assert!(models_dir.to_string_lossy().contains("koompi"));
    assert!(models_dir.to_string_lossy().contains("models"));
}
