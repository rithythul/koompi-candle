use anyhow::Result;
use colored::Colorize;

use crate::pkg::pacman;

/// Highlight search matches in text
pub fn highlight_search(text: &str, query: &str) -> String {
    text.replace(query, &query.yellow().bold().to_string())
}

/// Search packages and format results nicely
pub fn formatted_search(query: &str) -> Result<String> {
    let raw = pacman::search_repos(query)?;
    Ok(highlight_search(&raw, query))
}
