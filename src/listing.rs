//! Folder listing rendered as plain text.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Include {
    #[default]
    Both,
    Files,
    Folders,
}

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Style {
    #[default]
    Tree,
    Name,
    Relative,
    FullPath,
}

#[derive(Default, Clone, PartialEq)]
pub struct Options {
    pub include: Include,
    /// 0 = unlimited, 1 = direct children.
    pub depth: usize,
    pub patterns: Vec<String>,
    pub skip_hidden: bool,
    pub style: Style,
    pub with_size: bool,
    pub with_modified: bool,
}

#[derive(Default)]
pub struct Listing {
    pub text: String,
    pub files: usize,
    pub folders: usize,
    pub errors: usize,
}

struct Entry {
    path: PathBuf,
    name: String,
    meta: std::fs::Metadata,
    is_dir: bool,
    is_link: bool,
}

fn hidden(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x2 != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

/// Entries of one folder that pass the filters: folders first, each group in natural order.
fn entries(dir: &Path, opts: &Options, errors: &mut usize) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    for item in std::fs::read_dir(dir).ok()? {
        let Ok((item, meta)) = item.and_then(|i| i.metadata().map(|m| (i, m))) else {
            *errors += 1;
            continue;
        };
        if opts.skip_hidden && hidden(&meta) {
            continue;
        }
        let name = item.file_name().to_string_lossy().into_owned();
        let is_link = meta.file_type().is_symlink();
        // A link to a folder is shown as a folder but never entered.
        let is_dir = meta.is_dir() || (is_link && item.path().is_dir());
        if !is_dir && !opts.patterns.is_empty() && !opts.patterns.iter().any(|p| crate::scan::wildcard(p, &name)) {
            continue;
        }
        out.push(Entry { path: item.path(), name, meta, is_dir, is_link });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| crate::rename::natural_cmp(&a.name, &b.name)));
    Some(out)
}

struct Walk<'a> {
    root: &'a Path,
    opts: &'a Options,
    cancel: &'a AtomicBool,
    lines: Vec<String>,
    out: Listing,
}

impl Walk<'_> {
    fn line(&self, e: &Entry, prefix: &str) -> String {
        let shown = match self.opts.style {
            Style::Tree | Style::Name => e.name.clone(),
            Style::Relative => e.path.strip_prefix(self.root).unwrap_or(&e.path).to_string_lossy().into_owned(),
            Style::FullPath => e.path.to_string_lossy().into_owned(),
        };
        let mut s = format!("{prefix}{shown}");
        if e.is_dir {
            s.push('\\');
        }
        if self.opts.with_size && !e.is_dir {
            s.push('\t');
            s += &crate::model::format_size(e.meta.len());
        }
        if self.opts.with_modified {
            if let Ok(t) = e.meta.modified() {
                s.push('\t');
                s += &chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M").to_string();
            }
        }
        s
    }

    fn folder(&mut self, items: Vec<Entry>, level: usize, indent: &str) -> Option<()> {
        let tree = self.opts.style == Style::Tree;
        let items: Vec<Entry> = items.into_iter().filter(|e| e.is_dir || self.opts.include != Include::Folders).collect();
        let count = items.len();
        for (i, e) in items.into_iter().enumerate() {
            if self.cancel.load(Ordering::Relaxed) {
                return None;
            }
            let last = i + 1 == count;
            // In a tree, folders are kept as structure even when only files are wanted.
            if !e.is_dir || tree || self.opts.include != Include::Files {
                let prefix = if tree { format!("{indent}{}", if last { "└── " } else { "├── " }) } else { String::new() };
                let line = self.line(&e, &prefix);
                self.lines.push(line);
                if e.is_dir {
                    self.out.folders += 1;
                } else {
                    self.out.files += 1;
                }
            }
            if e.is_dir && !e.is_link && (self.opts.depth == 0 || level < self.opts.depth) {
                match entries(&e.path, self.opts, &mut self.out.errors) {
                    Some(children) => {
                        let indent = format!("{indent}{}", if last { "    " } else { "│   " });
                        self.folder(children, level + 1, &indent)?;
                    }
                    None => self.out.errors += 1,
                }
            }
        }
        Some(())
    }
}

/// `None` when cancelled or when `root` cannot be read.
pub fn build(root: &Path, opts: &Options, cancel: &AtomicBool) -> Option<Listing> {
    let mut walk = Walk { root, opts, cancel, lines: Vec::new(), out: Listing::default() };
    let top = entries(root, opts, &mut walk.out.errors)?;
    if opts.style == Style::Tree {
        walk.lines.push(root.to_string_lossy().into_owned());
    }
    walk.folder(top, 1, "")?;
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    walk.out.text = walk.lines.join("\n");
    Some(walk.out)
}

/// Bytes for the saved file: UTF-8 with BOM and Windows line endings.
pub fn file_bytes(text: &str) -> Vec<u8> {
    format!("\u{feff}{}", text.replace('\n', "\r\n")).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("sub/deep")).unwrap();
        for f in ["b10.txt", "b2.txt", "sub/c.jpg", "sub/deep/d.txt"] {
            std::fs::write(t.path().join(f), "12345").unwrap();
        }
        t
    }
    fn run(t: &tempfile::TempDir, o: Options) -> Listing { build(t.path(), &o, &AtomicBool::new(false)).unwrap() }

    #[test]
    fn tree_style_folders_first_natural_order() {
        let l = run(&tree(), Options::default());
        let body: Vec<&str> = l.text.lines().skip(1).collect();
        assert_eq!(body, ["├── sub\\", "│   ├── deep\\", "│   │   └── d.txt", "│   └── c.jpg", "├── b2.txt", "└── b10.txt"]);
        assert_eq!((l.files, l.folders, l.errors), (4, 2, 0));
    }

    #[test]
    fn relative_files_with_pattern_and_depth() {
        let o = Options { include: Include::Files, style: Style::Relative, depth: 2, patterns: vec!["*.jpg".into()], ..Default::default() };
        assert_eq!(run(&tree(), o).text, "sub\\c.jpg");
    }

    #[test]
    fn name_folders_only_and_size_column() {
        let o = Options { include: Include::Folders, style: Style::Name, ..Default::default() };
        assert_eq!(run(&tree(), o).text, "sub\\\ndeep\\");
        let o = Options { include: Include::Files, style: Style::Name, depth: 1, with_size: true, ..Default::default() };
        assert_eq!(run(&tree(), o).text.lines().next().unwrap(), format!("b2.txt\t{}", crate::model::format_size(5)));
    }

    #[test]
    fn saved_bytes_have_bom_and_crlf() {
        assert_eq!(file_bytes("a\nb"), b"\xEF\xBB\xBFa\r\nb");
    }

    #[test]
    fn missing_root_or_cancel_is_none() {
        assert!(build(Path::new("Z:\\no\\such\\dir"), &Options::default(), &AtomicBool::new(false)).is_none());
        assert!(build(tree().path(), &Options::default(), &AtomicBool::new(true)).is_none());
    }
}
