//! Deterministic input traversal (SPEC §7.3).

use std::collections::VecDeque;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use image_bench_core::models::Issue;

use crate::paths::{absolute, display, is_reparse_point, sort_candidates, Candidate};

pub struct WalkOptions {
    pub recursive: bool,
    pub max_files: usize,
    pub max_depth: usize,
}

pub struct WalkResult {
    pub inputs: Vec<String>,
    pub candidates: Vec<Candidate>,
    pub truncated: bool,
    pub warnings: Vec<Issue>,
    pub errors: Vec<Issue>,
}

pub fn collect(inputs: &[PathBuf], options: &WalkOptions) -> WalkResult {
    let mut result = WalkResult {
        inputs: Vec::new(),
        candidates: Vec::new(),
        truncated: false,
        warnings: Vec::new(),
        errors: Vec::new(),
    };
    let mut remaining = options.max_files;

    for input in inputs {
        let normalized = match absolute(input) {
            Ok(path) => path,
            Err(error) => {
                result.errors.push(Issue::with_path(
                    "IO_ERROR",
                    error.to_string(),
                    input.to_string_lossy().into_owned(),
                ));
                result.inputs.push(display(input));
                continue;
            }
        };
        let input_display = display(&normalized);
        result.inputs.push(input_display.clone());

        if remaining == 0 {
            result.truncated = true;
            push_unique(
                &mut result.warnings,
                Issue::new("SCAN_TRUNCATED", "max files limit reached"),
            );
            continue;
        }

        let metadata = match fs::symlink_metadata(&normalized) {
            Ok(metadata) => metadata,
            Err(error) => {
                result.errors.push(io_issue(&error, &input_display));
                continue;
            }
        };

        if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
            push_unique(
                &mut result.warnings,
                Issue::with_path("LINK_SKIPPED", "input is a link or reparse point", &input_display),
            );
            continue;
        }

        let mut candidates = if metadata.is_file() {
            vec![Candidate::new(normalized)]
        } else if metadata.is_dir() {
            match enumerate_dir(
                &normalized,
                options,
                &mut result.errors,
                &mut result.warnings,
                &mut result.truncated,
            ) {
                Ok(found) => found,
                Err(error) => {
                    result.errors.push(error);
                    Vec::new()
                }
            }
        } else {
            result.errors.push(Issue::with_path(
                "IO_ERROR",
                "input is neither a regular file nor a directory",
                &input_display,
            ));
            Vec::new()
        };

        sort_candidates(&mut candidates);

        if candidates.len() > remaining {
            result.truncated = true;
            push_unique(
                &mut result.warnings,
                Issue::new("SCAN_TRUNCATED", "max files limit reached"),
            );
        }
        let take = candidates.len().min(remaining);
        result.candidates.extend(candidates.into_iter().take(take));
        remaining -= take;
    }

    result
}

fn enumerate_dir(
    root: &Path,
    options: &WalkOptions,
    errors: &mut Vec<Issue>,
    warnings: &mut Vec<Issue>,
    truncated: &mut bool,
) -> Result<Vec<Candidate>, Issue> {
    let root_display = display(root);
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((root.to_path_buf(), 0));
    let mut candidates = Vec::new();
    let mut depth_cut_reported = false;

    while let Some((directory, depth)) = queue.pop_front() {
        let directory_display = display(&directory);
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if depth == 0 => return Err(io_issue(&error, &root_display)),
            Err(error) => {
                errors.push(io_issue(&error, &directory_display));
                continue;
            }
        };

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    errors.push(io_issue(&error, &directory_display));
                    continue;
                }
            };
            let path = entry.path();
            let entry_metadata = match entry.metadata() {
                Ok(metadata) => metadata,
                Err(error) => {
                    errors.push(io_issue(&error, &display(&path)));
                    continue;
                }
            };
            let file_type = entry_metadata.file_type();

            if file_type.is_symlink() || is_reparse_point(&entry_metadata) {
                push_unique(
                    warnings,
                    Issue::with_path("LINK_SKIPPED", "link or reparse point skipped", &display(&path)),
                );
                continue;
            }

            if file_type.is_dir() {
                if !options.recursive {
                    continue;
                }
                if depth + 1 > options.max_depth {
                    *truncated = true;
                    if !depth_cut_reported {
                        depth_cut_reported = true;
                        push_unique(
                            warnings,
                            Issue::with_path(
                                "SCAN_TRUNCATED",
                                "max depth reached",
                                &display(&path),
                            ),
                        );
                    }
                    continue;
                }
                queue.push_back((path, depth + 1));
                continue;
            }

            if file_type.is_file() {
                candidates.push(Candidate::new(path));
            }
        }
    }

    Ok(candidates)
}

fn io_issue(error: &std::io::Error, path: &str) -> Issue {
    let code = match error.kind() {
        ErrorKind::NotFound => "FILE_NOT_FOUND",
        ErrorKind::PermissionDenied => "PERMISSION_DENIED",
        _ => "IO_ERROR",
    };
    Issue::with_path(code, error.to_string(), path)
}

pub fn push_unique(list: &mut Vec<Issue>, issue: Issue) {
    if !list
        .iter()
        .any(|existing| existing.code == issue.code && existing.path == issue.path)
    {
        list.push(issue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let unique = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "image-bench-walk-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("temp dir");
        path
    }

    fn options() -> WalkOptions {
        WalkOptions {
            recursive: false,
            max_files: 100,
            max_depth: 8,
        }
    }

    #[test]
    fn missing_input_is_an_error() {
        let dir = temp_dir();
        let missing = dir.join("missing.png");
        let result = collect(&[missing.clone()], &options());
        assert_eq!(result.errors.len(), 1);
        assert_eq!(result.errors[0].code, "FILE_NOT_FOUND");
        assert!(result.candidates.is_empty());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn duplicate_inputs_are_kept() {
        let dir = temp_dir();
        let file = dir.join("a.png");
        fs::write(&file, b"x").expect("write");
        let result = collect(&[file.clone(), file.clone()], &options());
        assert_eq!(result.candidates.len(), 2);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn max_files_truncates_after_sorting() {
        let dir = temp_dir();
        for name in ["d.png", "b.png", "c.png", "a.png"] {
            fs::write(dir.join(name), b"x").expect("write");
        }
        let mut limit = options();
        limit.max_files = 2;
        let result = collect(&[dir.clone()], &limit);
        assert!(result.truncated);
        assert_eq!(result.candidates.len(), 2);
        let names: Vec<String> = result
            .candidates
            .iter()
            .map(|candidate| {
                candidate
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        assert_eq!(names, vec!["a.png", "b.png"]);
        assert!(result
            .warnings
            .iter()
            .any(|warning| warning.code == "SCAN_TRUNCATED"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn recursion_respects_depth() {
        let dir = temp_dir();
        fs::create_dir_all(dir.join("one/two")).expect("dirs");
        fs::write(dir.join("root.png"), b"x").expect("write");
        fs::write(dir.join("one/mid.png"), b"x").expect("write");
        fs::write(dir.join("one/two/deep.png"), b"x").expect("write");

        let mut recursive = options();
        recursive.recursive = true;
        recursive.max_depth = 0;
        let result = collect(&[dir.clone()], &recursive);
        assert_eq!(result.candidates.len(), 1);
        assert!(result.truncated);

        recursive.max_depth = 2;
        let result = collect(&[dir.clone()], &recursive);
        assert_eq!(result.candidates.len(), 3);
        assert!(!result.truncated);
        fs::remove_dir_all(&dir).ok();
    }
}
