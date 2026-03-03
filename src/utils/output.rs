use colored::Colorize;

/// Print a success message
pub fn success(msg: &str) {
    println!("{} {}", "✓".green().bold(), msg);
}

/// Print an error message
pub fn error(msg: &str) {
    eprintln!("{} {}", "✗".red().bold(), msg);
}

/// Print a warning message
pub fn warning(msg: &str) {
    println!("{} {}", "⚠".yellow().bold(), msg);
}

/// Print an info message
pub fn info(msg: &str) {
    println!("{} {}", "ℹ".blue().bold(), msg);
}

/// Print a section header
pub fn header(title: &str) {
    println!();
    println!("{}", title.bold().underline());
    println!();
}

/// Print a key-value pair
pub fn kv(key: &str, value: &str) {
    println!("  {}: {}", key.cyan(), value);
}

/// Print a key-value pair with custom formatting
pub fn kv_colored(key: &str, value: &str, good: bool) {
    let formatted_value = if good {
        value.green().to_string()
    } else {
        value.red().to_string()
    };
    println!("  {}: {}", key.cyan(), formatted_value);
}

/// Print a separator line
pub fn separator() {
    println!("{}", "─".repeat(60).dimmed());
}

/// Print the koompi banner
pub fn banner() {
    println!(
        "{}",
        r#"
  ██╗  ██╗ ██████╗  ██████╗ ███╗   ███╗██████╗ ██╗
  ██║ ██╔╝██╔═══██╗██╔═══██╗████╗ ████║██╔══██╗██║
  █████╔╝ ██║   ██║██║   ██║██╔████╔██║██████╔╝██║
  ██╔═██╗ ██║   ██║██║   ██║██║╚██╔╝██║██╔═══╝ ██║
  ██║  ██╗╚██████╔╝╚██████╔╝██║ ╚═╝ ██║██║     ██║
  ╚═╝  ╚═╝ ╚═════╝  ╚═════╝ ╚═╝     ╚═╝╚═╝     ╚═╝
"#
        .cyan()
        .bold()
    );
}

/// Format bytes into human-readable size
pub fn format_bytes(bytes: u64) -> String {
    bytesize::ByteSize(bytes).to_string()
}
