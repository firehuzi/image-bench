//! Path normalization and deterministic ordering (SPEC §7.2, §7.3).

use std::path::{Component, Path, PathBuf};

/// Make a path absolute and lexically clean it. Components are not resolved
/// against the filesystem, so this never follows links.
pub fn absolute(path: &Path) -> std::io::Result<PathBuf> {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    Ok(clean(&joined))
}

fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(std::path::MAIN_SEPARATOR.to_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(segment) => out.push(segment),
        }
    }
    out
}

/// True for Windows reparse points, including junctions that
/// `FileType::is_symlink` does not report (SPEC §10.4).
pub fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        let _ = metadata;
        false
    }
}

/// Render a path for JSON output: absolute, forward slashes.
pub fn display(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text
    }
}

/// Declared extension, lowercased, without the dot. `None` when absent.
pub fn declared_extension(path: &Path) -> Option<String> {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .filter(|extension| !extension.is_empty())
}

/// One candidate file produced by traversal.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    /// Absolute path with forward slashes; also used in output.
    pub display: String,
}

impl Candidate {
    pub fn new(path: PathBuf) -> Self {
        let display = display(&path);
        Self { path, display }
    }
}

/// Sort candidates by "Unicode lowercase bytes, then original bytes"
/// (SPEC §7.3 step 5). Keys are precomputed so the comparison is cheap.
pub fn sort_candidates(candidates: &mut Vec<Candidate>) {
    let mut keyed: Vec<(String, String, Candidate)> = std::mem::take(candidates)
        .into_iter()
        .map(|candidate| {
            (
                candidate.display.to_lowercase(),
                candidate.display.clone(),
                candidate,
            )
        })
        .collect();
    keyed.sort_by(|left, right| {
        left.0
            .as_bytes()
            .cmp(right.0.as_bytes())
            .then_with(|| left.1.as_bytes().cmp(right.1.as_bytes()))
    });
    candidates.extend(keyed.into_iter().map(|(_, _, candidate)| candidate));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_extension_is_lowercase() {
        assert_eq!(
            declared_extension(Path::new("D:/a/Photo.JPG")),
            Some("jpg".to_string())
        );
        assert_eq!(declared_extension(Path::new("D:/a/README")), None);
        assert_eq!(declared_extension(Path::new("D:/a/.hidden")), None);
        assert_eq!(declared_extension(Path::new("D:/a/archive.tar.gz")), Some("gz".to_string()));
    }

    #[test]
    fn sorting_is_case_insensitive_then_byte_order() {
        let mut candidates = vec![
            Candidate::new(PathBuf::from("/tmp/b.PNG")),
            Candidate::new(PathBuf::from("/tmp/A.jpg")),
            Candidate::new(PathBuf::from("/tmp/a.jpg")),
        ];
        sort_candidates(&mut candidates);
        let names: Vec<String> = candidates
            .iter()
            .map(|candidate| {
                candidate
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        // Lowercase bytes compare equal for "a.jpg" and "A.jpg"; the original
        // bytes decide, and uppercase sorts first.
        assert_eq!(names, vec!["A.jpg", "a.jpg", "b.PNG"]);
    }
}
