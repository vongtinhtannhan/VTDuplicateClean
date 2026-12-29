//! A portable copy keeps its settings beside the program instead of in %APPDATA%.

use std::path::{Path, PathBuf};

/// Put next to the program to make it portable.
pub const MARKER: &str = "portable.txt";

/// The `data` folder beside a portable program, or `None` for an installed one and for a
/// portable one sitting somewhere it cannot write.
pub fn data_dir(exe_dir: &Path) -> Option<PathBuf> {
    if !exe_dir.join(MARKER).is_file() {
        return None;
    }
    let data = exe_dir.join("data");
    std::fs::create_dir_all(&data).ok()?;
    tempfile::tempfile_in(&data).ok()?;
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_marked_folder_keeps_its_own_data() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(data_dir(t.path()), None);
        assert!(!t.path().join("data").exists());
        std::fs::write(t.path().join(MARKER), "").unwrap();
        assert_eq!(data_dir(t.path()), Some(t.path().join("data")));
    }

    #[test]
    fn unusable_data_folder_falls_back() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join(MARKER), "").unwrap();
        std::fs::write(t.path().join("data"), "a file is in the way").unwrap();
        assert_eq!(data_dir(t.path()), None);
    }
}
