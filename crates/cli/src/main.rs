//! Image Bench command-line entry point.

mod args;
mod commands;
mod paths;
mod table;
mod timefmt;
mod walk;

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::Parser;
use serde::Serialize;

use image_bench_core::models::{
    Envelope, IdentifyData, IdentifyItem, Issue, MetaData, MetaItem, Status,
};

use args::{Cli, Command, OutputFormat, RedactWhat};
use commands::CommandResult;

fn main() {
    std::process::exit(real_main());
}

fn real_main() -> i32 {
    let raw_args: Vec<OsString> = std::env::args_os().collect();
    let raw: Vec<String> = raw_args
        .iter()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();

    let cli = match Cli::try_parse_from(raw_args.clone()) {
        Ok(cli) => cli,
        Err(error) => return handle_parse_error(&error, &raw),
    };

    let Cli {
        format,
        recursive,
        max_files,
        max_depth,
        quiet,
        verbose,
        command,
    } = cli;

    if let Some(message) = validate(max_files, max_depth) {
        return usage_error(format, command_name(&command), message);
    }

    match command {
        None => usage_error(format, None, "no command given; try --help"),
        Some(Command::Identify { paths }) => run_identify(
            format, recursive, max_files, max_depth, quiet, verbose, paths,
        ),
        Some(Command::Meta { paths, redact }) => run_meta(
            format,
            recursive,
            max_files,
            max_depth,
            quiet,
            verbose,
            paths,
            matches!(redact, Some(RedactWhat::Gps)),
        ),
    }
}

fn handle_parse_error(error: &clap::Error, raw: &[String]) -> i32 {
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            let _ = error.print();
            0
        }
        _ => {
            let format = args::raw_format(raw);
            let command = args::raw_command(raw);
            usage_error(format, command, error.to_string())
        }
    }
}

fn validate(max_files: usize, max_depth: usize) -> Option<String> {
    if max_files == 0 || max_files > 100_000 {
        return Some(format!(
            "--max-files must be between 1 and 100000 (got {max_files})"
        ));
    }
    if max_depth > 64 {
        return Some(format!("--max-depth must be at most 64 (got {max_depth})"));
    }
    None
}

fn command_name(command: &Option<Command>) -> Option<&'static str> {
    match command {
        Some(Command::Identify { .. }) => Some("identify"),
        Some(Command::Meta { .. }) => Some("meta"),
        None => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_identify(
    format: OutputFormat,
    recursive: bool,
    max_files: usize,
    max_depth: usize,
    quiet: bool,
    verbose: bool,
    paths: Vec<PathBuf>,
) -> i32 {
    let walk_options = walk::WalkOptions {
        recursive,
        max_files,
        max_depth,
    };
    let walked = walk::collect(&paths, &walk_options);
    let result = commands::identify(walked, recursive, verbose && !quiet);
    finish_identify(format, quiet, result)
}

fn finish_identify(format: OutputFormat, quiet: bool, result: CommandResult<IdentifyItem>) -> i32 {
    let CommandResult {
        inputs,
        recursive,
        truncated,
        items,
        warnings,
        errors,
    } = result;
    let status = status_for(!items.is_empty(), &errors);
    let exit = exit_for(status);
    let data = if status == Status::Error {
        None
    } else {
        Some(IdentifyData {
            inputs,
            recursive,
            truncated,
            count: items.len(),
            items,
        })
    };

    match format {
        OutputFormat::Json => {
            let envelope = Envelope::new(Some("identify"), data, status, errors, warnings);
            if print_json(&envelope) {
                exit
            } else {
                2
            }
        }
        OutputFormat::Table => {
            if let Some(data) = &data {
                print!("{}", table::identify(&data.items));
            }
            report_issues(&errors, if quiet { None } else { Some(&warnings) });
            exit
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_meta(
    format: OutputFormat,
    recursive: bool,
    max_files: usize,
    max_depth: usize,
    quiet: bool,
    verbose: bool,
    paths: Vec<PathBuf>,
    redact_gps: bool,
) -> i32 {
    let walk_options = walk::WalkOptions {
        recursive,
        max_files,
        max_depth,
    };
    let walked = walk::collect(&paths, &walk_options);
    let result = commands::meta(walked, recursive, redact_gps, verbose && !quiet);
    finish_meta(format, quiet, result)
}

fn finish_meta(format: OutputFormat, quiet: bool, result: CommandResult<MetaItem>) -> i32 {
    let CommandResult {
        inputs,
        recursive,
        truncated,
        items,
        warnings,
        errors,
    } = result;
    let status = status_for(!items.is_empty(), &errors);
    let exit = exit_for(status);
    let data = if status == Status::Error {
        None
    } else {
        Some(MetaData {
            inputs,
            recursive,
            truncated,
            count: items.len(),
            items,
        })
    };

    match format {
        OutputFormat::Json => {
            let envelope = Envelope::new(Some("meta"), data, status, errors, warnings);
            if print_json(&envelope) {
                exit
            } else {
                2
            }
        }
        OutputFormat::Table => {
            if let Some(data) = &data {
                print!("{}", table::meta(&data.items));
            }
            report_issues(&errors, if quiet { None } else { Some(&warnings) });
            exit
        }
    }
}

fn status_for(has_items: bool, errors: &[Issue]) -> Status {
    if errors.is_empty() {
        Status::Success
    } else if has_items {
        Status::Partial
    } else {
        Status::Error
    }
}

fn exit_for(status: Status) -> i32 {
    match status {
        Status::Success => 0,
        Status::Partial => 3,
        Status::Error => 2,
    }
}

fn usage_error(
    format: OutputFormat,
    command: Option<&str>,
    message: impl Into<String>,
) -> i32 {
    match format {
        OutputFormat::Json => {
            let envelope = Envelope::<()>::usage_error(command, message);
            let _ = print_json(&envelope);
        }
        OutputFormat::Table => {
            eprintln!("{}", message.into().trim());
        }
    }
    1
}

fn print_json<T: Serialize>(envelope: &Envelope<T>) -> bool {
    match serde_json::to_string(envelope) {
        Ok(text) => {
            let stdout = std::io::stdout();
            let mut lock = stdout.lock();
            let _ = writeln!(lock, "{text}");
            true
        }
        Err(error) => {
            eprintln!("image-bench: failed to encode JSON: {error}");
            false
        }
    }
}

fn report_issues(errors: &[Issue], warnings: Option<&[Issue]>) {
    for issue in errors {
        eprintln!("{}", format_issue("error", issue));
    }
    if let Some(warnings) = warnings {
        for issue in warnings {
            eprintln!("{}", format_issue("warning", issue));
        }
    }
}

fn format_issue(level: &str, issue: &Issue) -> String {
    match &issue.path {
        Some(path) => format!("{level} {} ({}): {}", issue.code, path, issue.message),
        None => format!("{level} {}: {}", issue.code, issue.message),
    }
}
