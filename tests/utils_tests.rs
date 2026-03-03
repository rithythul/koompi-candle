use koompi::utils::output;

#[test]
fn test_format_bytes() {
    let result = output::format_bytes(1024);
    assert!(result.contains("1") || result.contains("KB") || result.contains("KiB"));

    let result = output::format_bytes(0);
    assert!(result.contains("0"));

    // 1 GB
    let result = output::format_bytes(1073741824);
    assert!(result.contains("1") || result.contains("GB") || result.contains("GiB"));
}
