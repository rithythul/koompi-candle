use koompi::pkg::safety;

#[test]
fn test_critical_packages_detected() {
    assert!(safety::is_critical("linux"));
    assert!(safety::is_critical("pacman"));
    assert!(safety::is_critical("glibc"));
    assert!(safety::is_critical("systemd"));
    assert!(safety::is_critical("base"));
    assert!(safety::is_critical("sudo"));
}

#[test]
fn test_non_critical_packages() {
    assert!(!safety::is_critical("firefox"));
    assert!(!safety::is_critical("neovim"));
    assert!(!safety::is_critical("htop"));
    assert!(!safety::is_critical("koompi"));
}

#[test]
fn test_critical_packages_list_not_empty() {
    let list = safety::critical_packages();
    assert!(list.len() > 10);
    assert!(list.contains(&"base"));
    assert!(list.contains(&"systemd"));
    assert!(list.contains(&"linux"));
}
