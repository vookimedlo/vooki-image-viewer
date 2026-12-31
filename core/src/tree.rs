//! Strom složek zploštělý do řádků, aby ho uneslo i UI s obyčejným seznamem.
//!
//! Rozbalení a sbalení vrací [`Splice`], takže UI mění jen dotčené řádky.

use std::path::{Path, PathBuf};

use crate::{catalog::file_name, formats, natural};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub kind: RowKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Folder { expanded: bool },
    Image,
}

impl Row {
    pub fn is_folder(&self) -> bool {
        matches!(self.kind, RowKind::Folder { .. })
    }

    pub fn is_expanded(&self) -> bool {
        matches!(self.kind, RowKind::Folder { expanded: true })
    }
}

/// Změna řádků: `rows[at]` se překreslí, za ním zmizí `removed` řádků a přibude
/// `inserted` nových.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Splice {
    pub at: usize,
    pub removed: usize,
    pub inserted: usize,
}

#[derive(Debug, Default)]
pub struct FolderTree {
    rows: Vec<Row>,
}

impl FolderTree {
    /// Kořenem je zadaná složka, rovnou rozbalená.
    pub fn new(root: &Path) -> Self {
        let mut tree = Self {
            rows: vec![Row {
                path: root.to_path_buf(),
                name: file_name(root),
                depth: 0,
                kind: RowKind::Folder { expanded: false },
            }],
        };
        tree.expand(0);
        tree
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn root(&self) -> Option<&Path> {
        self.rows.first().map(|r| r.path.as_path())
    }

    pub fn toggle(&mut self, at: usize) -> Option<Splice> {
        if self.rows.get(at)?.is_expanded() {
            self.collapse(at)
        } else {
            self.expand(at)
        }
    }

    pub fn expand(&mut self, at: usize) -> Option<Splice> {
        let row = self.rows.get_mut(at)?;
        if !row.is_folder() || row.is_expanded() {
            return None;
        }
        row.kind = RowKind::Folder { expanded: true };
        let children = read_children(&row.path, row.depth + 1);
        let inserted = children.len();
        self.rows.splice(at + 1..at + 1, children);
        Some(Splice {
            at,
            removed: 0,
            inserted,
        })
    }

    pub fn collapse(&mut self, at: usize) -> Option<Splice> {
        let row = self.rows.get_mut(at)?;
        if !row.is_expanded() {
            return None;
        }
        row.kind = RowKind::Folder { expanded: false };
        let depth = row.depth;
        let removed = self.rows[at + 1..]
            .iter()
            .take_while(|r| r.depth > depth)
            .count();
        self.rows.drain(at + 1..at + 1 + removed);
        Some(Splice {
            at,
            removed,
            inserted: 0,
        })
    }

    pub fn parent(&self, at: usize) -> Option<usize> {
        let depth = self.rows.get(at)?.depth;
        self.rows[..at].iter().rposition(|r| r.depth < depth)
    }

    pub fn position(&self, path: &Path) -> Option<usize> {
        self.rows.iter().position(|r| r.path == path)
    }

    /// Rozbalí složky na cestě k souboru. Vrací provedené změny v pořadí a
    /// řádek souboru, pokud leží pod kořenem.
    pub fn reveal(&mut self, path: &Path) -> (Vec<Splice>, Option<usize>) {
        let mut changes = Vec::new();
        let Some(root) = self.root().map(Path::to_path_buf) else {
            return (changes, None);
        };
        let Ok(relative) = path.strip_prefix(&root) else {
            return (changes, None);
        };
        let mut current = root;
        for part in relative.components() {
            if let Some(at) = self.position(&current) {
                changes.extend(self.expand(at));
            }
            current.push(part);
        }
        (changes, self.position(path))
    }
}

fn read_children(dir: &Path, depth: usize) -> Vec<Row> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut rows: Vec<Row> = entries
        .filter_map(Result::ok)
        .filter(|e| !is_hidden(e))
        .filter_map(|e| {
            let path = e.path();
            let kind = if path.is_dir() {
                RowKind::Folder { expanded: false }
            } else if formats::is_supported(&path) {
                RowKind::Image
            } else {
                return None;
            };
            Some(Row {
                name: file_name(&path),
                path,
                depth,
                kind,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        b.is_folder()
            .cmp(&a.is_folder())
            .then_with(|| natural::compare(&a.name, &b.name))
    });
    rows
}

#[cfg(windows)]
fn is_hidden(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    e.metadata()
        .is_ok_and(|m| m.file_attributes() & (HIDDEN | SYSTEM) != 0)
}

#[cfg(not(windows))]
fn is_hidden(e: &std::fs::DirEntry) -> bool {
    e.file_name().to_string_lossy().starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("leto/more")).unwrap();
        for n in ["z.png", "leto/1.jpg", "leto/more/2.jpg", "leto/text.txt"] {
            std::fs::write(d.path().join(n), b"").unwrap();
        }
        d
    }

    fn names(t: &FolderTree) -> Vec<&str> {
        t.rows()[1..].iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn folders_first_and_unsupported_files_hidden() {
        let d = sample();
        let mut t = FolderTree::new(d.path());
        assert_eq!(names(&t), ["leto", "z.png"]);
        let change = t.toggle(1).unwrap();
        assert_eq!((change.removed, change.inserted), (0, 2));
        assert_eq!(names(&t), ["leto", "more", "1.jpg", "z.png"]);
    }

    #[test]
    fn collapse_removes_nested_rows() {
        let d = sample();
        let mut t = FolderTree::new(d.path());
        t.toggle(1);
        t.toggle(2);
        assert_eq!(names(&t), ["leto", "more", "2.jpg", "1.jpg", "z.png"]);
        let change = t.toggle(1).unwrap();
        assert_eq!(change.removed, 3);
        assert_eq!(names(&t), ["leto", "z.png"]);
    }

    #[test]
    fn reveal_expands_ancestors() {
        let d = sample();
        let mut t = FolderTree::new(d.path());
        let file = d.path().join("leto").join("more").join("2.jpg");
        let (changes, row) = t.reveal(&file);
        assert_eq!(changes.len(), 2);
        assert_eq!(t.rows()[row.unwrap()].path, file);
        assert_eq!(t.parent(row.unwrap()), Some(2));
        assert_eq!(t.reveal(Path::new("/nikde/x.png")).1, None);
    }
}
