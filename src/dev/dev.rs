//! Development tooling module for koompi.
//!
//! Provides utilities for developers on Arch Linux:
//! - Development environment detection and overview
//! - Build artifact cleanup across project trees
//! - Development dependency management
//! - Quick project scaffolding helpers

use anyhow::{Context, Result};
use colored::Colorize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use crate::utils::output;

// ─── Dev Environment Info ───────────────────────────────────────────────────

/// Show development environment overview
pub async fn show_env() -> Result<()> {
    output::header("Development Environment");

    // Compilers and runtimes
    println!("{}", "Languages & Runtimes:".bold());
    check_tool("rustc", &["--version"], "Rust");
    check_tool("cargo", &["--version"], "Cargo");
    check_tool("gcc", &["--version"], "GCC");
    check_tool("g++", &["--version"], "G++");
    check_tool("clang", &["--version"], "Clang");
    check_tool("python3", &["--version"], "Python 3");
    check_tool("python", &["--version"], "Python");
    check_tool("node", &["--version"], "Node.js");
    check_tool("go", &["version"], "Go");
    check_tool("java", &["-version"], "Java");
    check_tool("lua", &["-v"], "Lua");
    check_tool("ruby", &["--version"], "Ruby");
    check_tool("zig", &["version"], "Zig");

    // Build systems
    println!();
    println!("{}", "Build Systems:".bold());
    check_tool("cmake", &["--version"], "CMake");
    check_tool("make", &["--version"], "Make");
    check_tool("meson", &["--version"], "Meson");
    check_tool("ninja", &["--version"], "Ninja");
    check_tool("gradle", &["--version"], "Gradle");

    // Package managers
    println!();
    println!("{}", "Package Managers:".bold());
    check_tool("npm", &["--version"], "npm");
    check_tool("yarn", &["--version"], "Yarn");
    check_tool("pnpm", &["--version"], "pnpm");
    check_tool("pip", &["--version"], "pip");
    check_tool("pipx", &["--version"], "pipx");
    check_tool("cargo", &["--version"], "Cargo");

    // Version control
    println!();
    println!("{}", "Version Control:".bold());
    check_tool("git", &["--version"], "Git");
    check_tool("gh", &["--version"], "GitHub CLI");

    // Containers & VMs
    println!();
    println!("{}", "Containers & VMs:".bold());
    check_tool("docker", &["--version"], "Docker");
    check_tool("podman", &["--version"], "Podman");
    check_tool("vagrant", &["--version"], "Vagrant");

    // Editors
    println!();
    println!("{}", "Editors:".bold());
    check_tool("nvim", &["--version"], "Neovim");
    check_tool("vim", &["--version"], "Vim");
    check_tool("code", &["--version"], "VS Code");
    check_tool("hx", &["--version"], "Helix");
    check_tool("emacs", &["--version"], "Emacs");

    // Shell
    println!();
    println!("{}", "Shell:".bold());
    if let Ok(shell) = env::var("SHELL") {
        output::kv("Current shell", &shell);
    }
    check_tool("zsh", &["--version"], "Zsh");
    check_tool("fish", &["--version"], "Fish");
    check_tool("tmux", &["-V"], "tmux");

    Ok(())
}

// ─── Clean Build Artifacts ──────────────────────────────────────────────────

/// Clean build artifacts from projects under a directory
pub async fn clean_artifacts(path: Option<&str>, dry_run: bool, verbose: bool) -> Result<()> {
    let base = match path {
        Some(p) => PathBuf::from(p),
        None => env::current_dir()?,
    };

    output::header("Clean Build Artifacts");
    output::kv("Scanning", &base.display().to_string());
    if dry_run {
        output::warning("DRY RUN — no files will be deleted");
    }
    println!();

    let mut total_freed: u64 = 0;
    let mut dirs_cleaned = 0u32;

    // Patterns to look for: (directory name, description, parent marker)
    let patterns: Vec<(&str, &str, &[&str])> = vec![
        ("target", "Rust (cargo)", &["Cargo.toml"]),
        ("node_modules", "Node.js (npm/yarn)", &["package.json"]),
        ("__pycache__", "Python cache", &[]),
        (".pytest_cache", "Python pytest", &[]),
        ("build", "Build output", &["CMakeLists.txt", "build.gradle", "meson.build"]),
        ("dist", "Distribution", &["setup.py", "pyproject.toml", "webpack.config.js"]),
        (".next", "Next.js", &["next.config.js", "next.config.mjs"]),
        (".nuxt", "Nuxt.js", &[".nuxtrc", "nuxt.config.ts"]),
        ("zig-cache", "Zig cache", &["build.zig"]),
        ("zig-out", "Zig output", &["build.zig"]),
        (".gradle", "Gradle cache", &["build.gradle", "build.gradle.kts"]),
    ];

    // Walk directory recursively (with depth limit)
    scan_for_artifacts(&base, &patterns, dry_run, verbose, &mut total_freed, &mut dirs_cleaned, 0, 6)?;

    output::separator();
    if dirs_cleaned == 0 {
        output::info("No build artifacts found.");
    } else if dry_run {
        output::info(&format!(
            "Would free ~{} from {} directories",
            output::format_bytes(total_freed),
            dirs_cleaned,
        ));
    } else {
        output::success(&format!(
            "Freed ~{} from {} directories",
            output::format_bytes(total_freed),
            dirs_cleaned,
        ));
    }

    Ok(())
}

fn scan_for_artifacts(
    dir: &Path,
    patterns: &[(&str, &str, &[&str])],
    dry_run: bool,
    verbose: bool,
    total_freed: &mut u64,
    dirs_cleaned: &mut u32,
    depth: u32,
    max_depth: u32,
) -> Result<()> {
    if depth > max_depth {
        return Ok(());
    }

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };

    for entry in entries.flatten() {
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };

        if !file_type.is_dir() {
            continue;
        }

        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        // Skip hidden directories (except the patterns we care about)
        if name_str.starts_with('.') && !patterns.iter().any(|(p, _, _)| *p == &*name_str) {
            continue;
        }

        // Check if this directory matches any pattern
        let mut matched = false;
        for (pattern, desc, parent_markers) in patterns {
            if *pattern == &*name_str {
                // If parent markers are specified, verify at least one exists
                if !parent_markers.is_empty() {
                    let has_marker = parent_markers
                        .iter()
                        .any(|m| dir.join(m).exists());
                    if !has_marker {
                        continue;
                    }
                }

                let size = dir_size_fast(&entry.path());
                *total_freed += size;
                *dirs_cleaned += 1;

                let rel_path = entry.path();
                let display_path = rel_path.display();

                if dry_run || verbose {
                    println!(
                        "  {} {} ({}) — {}",
                        if dry_run { "○".dimmed().to_string() } else { "✓".green().to_string() },
                        display_path,
                        desc.dimmed(),
                        output::format_bytes(size).yellow(),
                    );
                }

                if !dry_run {
                    if let Err(e) = fs::remove_dir_all(&entry.path()) {
                        output::warning(&format!("Failed to remove {}: {}", display_path, e));
                    }
                }

                matched = true;
                break;
            }
        }

        // Recurse into subdirectories (but not into matched artifact dirs)
        if !matched {
            scan_for_artifacts(
                &entry.path(),
                patterns,
                dry_run,
                verbose,
                total_freed,
                dirs_cleaned,
                depth + 1,
                max_depth,
            )?;
        }
    }

    Ok(())
}

// ─── Development Dependencies ──────────────────────────────────────────────

/// Check and optionally install common development dependencies
pub async fn check_deps(install: bool) -> Result<()> {
    output::header("Development Dependencies");

    let essential_pkgs = [
        ("base-devel", "Meta package for building from source"),
        ("git", "Version control system"),
        ("cmake", "Cross-platform build system"),
        ("pkg-config", "Library configuration helper"),
        ("openssl", "TLS/SSL library"),
    ];

    let lang_pkgs = [
        ("rust", "Rust programming language"),
        ("python", "Python 3 interpreter"),
        ("nodejs", "Node.js JavaScript runtime"),
        ("go", "Go programming language"),
    ];

    let tool_pkgs = [
        ("gdb", "GNU debugger"),
        ("valgrind", "Memory debugging tool"),
        ("strace", "System call tracer"),
        ("perf", "Performance analysis tools"),
        ("docker", "Container runtime"),
    ];

    let mut missing: Vec<&str> = Vec::new();

    println!("{}", "Essential:".bold());
    for (pkg, desc) in &essential_pkgs {
        let installed = is_pkg_installed(pkg);
        if installed {
            println!("  {} {} — {}", "✓".green(), pkg.cyan(), desc.dimmed());
        } else {
            println!("  {} {} — {}", "✗".red(), pkg.yellow(), desc.dimmed());
            missing.push(pkg);
        }
    }

    println!();
    println!("{}", "Language Toolchains:".bold());
    for (pkg, desc) in &lang_pkgs {
        let installed = is_pkg_installed(pkg);
        if installed {
            println!("  {} {} — {}", "✓".green(), pkg.cyan(), desc.dimmed());
        } else {
            println!("  {} {} — {}", "○".dimmed(), pkg, desc.dimmed());
        }
    }

    println!();
    println!("{}", "Dev Tools:".bold());
    for (pkg, desc) in &tool_pkgs {
        let installed = is_pkg_installed(pkg);
        if installed {
            println!("  {} {} — {}", "✓".green(), pkg.cyan(), desc.dimmed());
        } else {
            println!("  {} {} — {}", "○".dimmed(), pkg, desc.dimmed());
        }
    }

    if !missing.is_empty() {
        println!();
        if install {
            output::info(&format!(
                "Installing {} missing essential packages...",
                missing.len()
            ));
            let status = Command::new("sudo")
                .args(["pacman", "-S", "--needed", "--noconfirm"])
                .args(&missing)
                .status()?;
            if status.success() {
                output::success("Essential dependencies installed!");
            } else {
                output::error("Some packages failed to install.");
            }
        } else {
            output::warning(&format!(
                "{} essential packages missing. Run 'koompi dev deps --install' to install.",
                missing.len()
            ));
        }
    } else {
        println!();
        output::success("All essential development dependencies are installed!");
    }

    Ok(())
}

// ─── Project Scaffolding ────────────────────────────────────────────────────

/// Initialize a new project from templates
pub async fn init_project(template: &str, name: &str) -> Result<()> {
    output::header(&format!("Initialize Project: {}", name));

    let project_dir = PathBuf::from(name);
    if project_dir.exists() {
        anyhow::bail!("Directory '{}' already exists", name);
    }

    match template {
        "rust" | "rs" => init_rust_project(name)?,
        "python" | "py" => init_python_project(name)?,
        "node" | "js" | "ts" => init_node_project(name)?,
        "c" | "cpp" => init_c_project(name, template == "cpp")?,
        "go" => init_go_project(name)?,
        _ => {
            output::error(&format!("Unknown template: {}", template));
            println!();
            println!("{}", "Available templates:".bold());
            println!("  {} — Rust project (cargo)", "rust".cyan());
            println!("  {} — Python project (pyproject.toml)", "python".cyan());
            println!("  {} — Node.js project (package.json)", "node".cyan());
            println!("  {} — C project (CMakeLists.txt)", "c".cyan());
            println!("  {} — C++ project (CMakeLists.txt)", "cpp".cyan());
            println!("  {} — Go project (go.mod)", "go".cyan());
            return Ok(());
        }
    }

    output::success(&format!("Project '{}' created!", name));
    output::kv("Template", template);
    output::kv("Directory", &format!("./{}", name));

    Ok(())
}

fn init_rust_project(name: &str) -> Result<()> {
    let status = Command::new("cargo")
        .args(["init", name])
        .status()
        .context("Failed to run cargo init. Is Rust installed?")?;
    if !status.success() {
        anyhow::bail!("cargo init failed");
    }

    // Add .editorconfig
    write_editorconfig(&PathBuf::from(name))?;

    Ok(())
}

fn init_python_project(name: &str) -> Result<()> {
    let dir = PathBuf::from(name);
    fs::create_dir_all(&dir)?;
    fs::create_dir_all(dir.join("src").join(name))?;
    fs::create_dir_all(dir.join("tests"))?;

    // pyproject.toml
    let pyproject = format!(
        r#"[build-system]
requires = ["setuptools>=64", "setuptools-scm>=8"]
build-backend = "setuptools.backends._legacy:_Backend"

[project]
name = "{name}"
version = "0.1.0"
description = ""
readme = "README.md"
requires-python = ">=3.10"
license = {{text = "MIT"}}
dependencies = []

[project.optional-dependencies]
dev = ["pytest", "ruff", "mypy"]
"#
    );
    fs::write(dir.join("pyproject.toml"), pyproject)?;

    // __init__.py
    fs::write(
        dir.join("src").join(name).join("__init__.py"),
        &format!("\"\"\"{}.\"\"\"\n\n__version__ = \"0.1.0\"\n", name),
    )?;

    // README
    fs::write(dir.join("README.md"), &format!("# {}\n", name))?;

    // .gitignore
    fs::write(
        dir.join(".gitignore"),
        "__pycache__/\n*.egg-info/\ndist/\nbuild/\n.venv/\n*.pyc\n.mypy_cache/\n",
    )?;

    // git init
    let _ = Command::new("git").args(["init", name]).output();

    write_editorconfig(&dir)?;
    Ok(())
}

fn init_node_project(name: &str) -> Result<()> {
    let dir = PathBuf::from(name);
    fs::create_dir_all(dir.join("src"))?;

    let package_json = format!(
        r#"{{
  "name": "{name}",
  "version": "0.1.0",
  "description": "",
  "main": "src/index.js",
  "scripts": {{
    "start": "node src/index.js",
    "test": "echo \"Error: no test specified\" && exit 1"
  }},
  "license": "MIT"
}}
"#
    );
    fs::write(dir.join("package.json"), package_json)?;

    fs::write(dir.join("src").join("index.js"), "console.log('Hello, world!');\n")?;

    fs::write(
        dir.join(".gitignore"),
        "node_modules/\ndist/\n.env\n*.log\n",
    )?;

    fs::write(dir.join("README.md"), &format!("# {}\n", name))?;

    let _ = Command::new("git").args(["init", name]).output();

    write_editorconfig(&dir)?;
    Ok(())
}

fn init_c_project(name: &str, cpp: bool) -> Result<()> {
    let dir = PathBuf::from(name);
    fs::create_dir_all(dir.join("src"))?;
    fs::create_dir_all(dir.join("include"))?;

    let lang = if cpp { "CXX" } else { "C" };
    let std_ver = if cpp { "set(CMAKE_CXX_STANDARD 17)" } else { "set(CMAKE_C_STANDARD 11)" };
    let ext = if cpp { "cpp" } else { "c" };

    let cmake = format!(
        r#"cmake_minimum_required(VERSION 3.16)
project({name} LANGUAGES {lang})

{std_ver}

add_executable({name} src/main.{ext})
target_include_directories({name} PRIVATE include)
"#
    );
    fs::write(dir.join("CMakeLists.txt"), cmake)?;

    let main_content = if cpp {
        "#include <iostream>\n\nint main() {\n    std::cout << \"Hello, world!\" << std::endl;\n    return 0;\n}\n"
    } else {
        "#include <stdio.h>\n\nint main(void) {\n    printf(\"Hello, world!\\n\");\n    return 0;\n}\n"
    };
    fs::write(dir.join("src").join(format!("main.{}", ext)), main_content)?;

    fs::write(
        dir.join(".gitignore"),
        "build/\n*.o\n*.a\n*.so\n*.dylib\nCMakeCache.txt\nCMakeFiles/\n",
    )?;

    fs::write(dir.join("README.md"), &format!("# {}\n", name))?;

    let _ = Command::new("git").args(["init", name]).output();

    write_editorconfig(&dir)?;
    Ok(())
}

fn init_go_project(name: &str) -> Result<()> {
    let dir = PathBuf::from(name);
    fs::create_dir_all(&dir)?;

    let go_mod = format!("module {}\n\ngo 1.21\n", name);
    fs::write(dir.join("go.mod"), go_mod)?;

    let main_go = r#"package main

import "fmt"

func main() {
	fmt.Println("Hello, world!")
}
"#;
    fs::write(dir.join("main.go"), main_go)?;

    fs::write(dir.join(".gitignore"), &format!("{}\n", name))?;
    fs::write(dir.join("README.md"), &format!("# {}\n", name))?;

    let _ = Command::new("git").args(["init", name]).output();

    write_editorconfig(&dir)?;
    Ok(())
}

fn write_editorconfig(dir: &Path) -> Result<()> {
    let content = r#"root = true

[*]
indent_style = space
indent_size = 4
end_of_line = lf
charset = utf-8
trim_trailing_whitespace = true
insert_final_newline = true

[*.{yml,yaml,json}]
indent_size = 2

[Makefile]
indent_style = tab
"#;
    fs::write(dir.join(".editorconfig"), content)?;
    Ok(())
}

// ─── Helpers ────────────────────────────────────────────────────────────────

/// Check if a tool is available and print its version
fn check_tool(cmd: &str, args: &[&str], label: &str) {
    match Command::new(cmd).args(args).output() {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Some tools (like java) output version to stderr
            let version_line = stdout
                .lines()
                .next()
                .or_else(|| stderr.lines().next())
                .unwrap_or("installed");
            // Truncate long version strings
            let version_short = if version_line.len() > 60 {
                &version_line[..60]
            } else {
                version_line
            };
            println!("  {} {}: {}", "✓".green(), label.cyan(), version_short.dimmed());
        }
        _ => {
            // Tool not found — silently skip (not an error)
        }
    }
}

/// Check if a pacman package is installed
fn is_pkg_installed(pkg: &str) -> bool {
    Command::new("pacman")
        .args(["-Qi", pkg])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Fast directory size calculation
fn dir_size_fast(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total += meta.len();
                } else if meta.is_dir() {
                    total += dir_size_fast(&entry.path());
                }
            }
        }
    }
    total
}
