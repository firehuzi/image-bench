//! Command-line surface (SPEC §7.4, §8, §9).

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Json,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RedactWhat {
    Gps,
}

#[derive(Debug, Parser)]
#[command(
    name = "image-bench",
    version,
    color = clap::ColorChoice::Never,
    about = "Identify true image formats and read common metadata (read-only)."
)]
pub struct Cli {
    /// Output format. `table` is for humans and its columns are not stable.
    #[arg(long, global = true, value_enum, default_value = "json")]
    pub format: OutputFormat,

    /// Recurse into directory inputs.
    #[arg(long, global = true)]
    pub recursive: bool,

    /// Stop after this many candidate files (hard limit 100000).
    #[arg(long, global = true, value_name = "N", default_value_t = 10_000)]
    pub max_files: usize,

    /// Maximum subdirectory depth below each input (hard limit 64).
    #[arg(long, global = true, value_name = "N", default_value_t = 8)]
    pub max_depth: usize,

    /// Keep only error-level diagnostics on stderr.
    #[arg(long, global = true)]
    pub quiet: bool,

    /// Write diagnostic information to stderr.
    #[arg(long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Detect the true format of files, regardless of extension.
    Identify {
        /// Files or directories to inspect.
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<PathBuf>,
    },
    /// Read common metadata from files, read-only.
    Meta {
        /// Files or directories to inspect.
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<PathBuf>,

        /// Hide the listed metadata from output. The file is not modified.
        #[arg(long, value_enum, value_name = "WHAT")]
        redact: Option<RedactWhat>,
    },
}

/// Infer the requested output format from raw arguments. Used only when clap
/// fails, because the parsed value is unavailable then.
pub fn raw_format(raw: &[String]) -> OutputFormat {
    let mut format = OutputFormat::Json;
    let mut index = 0;
    while index < raw.len() {
        let arg = &raw[index];
        if arg == "--format" {
            if let Some(value) = raw.get(index + 1) {
                if value == "table" {
                    format = OutputFormat::Table;
                } else if value == "json" {
                    format = OutputFormat::Json;
                }
            }
            index += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--format=") {
            if value == "table" {
                format = OutputFormat::Table;
            } else if value == "json" {
                format = OutputFormat::Json;
            }
        }
        index += 1;
    }
    format
}

/// Best-effort command name for an envelope when parsing failed.
pub fn raw_command(raw: &[String]) -> Option<&'static str> {
    raw.iter().find_map(|arg| match arg.as_str() {
        "identify" => Some("identify"),
        "meta" => Some("meta"),
        _ => None,
    })
}
