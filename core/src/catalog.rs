//! Seznam obrázků ve složce a kruhový posun na další a předchozí.

use std::{
    io,
    path::{Path, PathBuf},
};

use crate::{formats, natural};

#[derive(Debug, Default)]
pub struct Catalog {
    items: Vec<PathBuf>,
    index: usize,
}

impl Catalog {
    /// Načte složku a nastaví se na první obrázek.
    pub fn from_dir(dir: &Path) -> io::Result<Self> {
        let mut items: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| formats::is_supported(p) && p.is_file())
            .collect();
        items.sort_by(|a, b| natural::compare(&file_name(a), &file_name(b)));
        Ok(Self { items, index: 0 })
    }

    /// Načte složku daného souboru a nastaví se na něj.
    pub fn from_file(file: &Path) -> io::Result<Self> {
        let dir = file.parent().filter(|p| !p.as_os_str().is_empty());
        let mut catalog = Self::from_dir(dir.unwrap_or(Path::new(".")))?;
        let name = file.file_name();
        match catalog.items.iter().position(|p| p.file_name() == name) {
            Some(i) => catalog.index = i,
            // Soubor s neznámou příponou jde otevřít ručně, jen není v seznamu.
            None => {
                catalog.items.insert(0, file.to_path_buf());
                catalog.index = 0;
            }
        }
        Ok(catalog)
    }

    pub fn current(&self) -> Option<&Path> {
        self.items.get(self.index).map(PathBuf::as_path)
    }

    pub fn advance(&mut self, step: isize) -> Option<&Path> {
        if self.items.is_empty() {
            return None;
        }
        let len = self.items.len() as isize;
        self.index = (self.index as isize + step).rem_euclid(len) as usize;
        self.current()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Pořadí od jedné, pro stavový řádek.
    pub fn position(&self) -> usize {
        self.index + 1
    }
}

pub(crate) fn file_name(p: &Path) -> String {
    p.file_name()
        .unwrap_or(p.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for n in ["b10.png", "b2.png", "a.jpg", "readme.txt"] {
            std::fs::write(d.path().join(n), b"").unwrap();
        }
        std::fs::create_dir(d.path().join("folder.png")).unwrap();
        d
    }

    #[test]
    fn filters_sorts_and_wraps() {
        let d = dir();
        let mut c = Catalog::from_dir(d.path()).unwrap();
        assert_eq!(c.len(), 3);
        assert!(c.current().unwrap().ends_with("a.jpg"));
        assert!(c.advance(1).unwrap().ends_with("b2.png"));
        assert!(c.advance(1).unwrap().ends_with("b10.png"));
        assert!(c.advance(1).unwrap().ends_with("a.jpg"));
        assert!(c.advance(-1).unwrap().ends_with("b10.png"));
    }

    #[test]
    fn starts_at_given_file() {
        let d = dir();
        let c = Catalog::from_file(&d.path().join("b2.png")).unwrap();
        assert_eq!(c.position(), 2);
    }

    #[test]
    fn empty_directory_has_no_next() {
        let d = tempfile::tempdir().unwrap();
        let mut c = Catalog::from_dir(d.path()).unwrap();
        assert!(c.is_empty());
        assert!(c.advance(1).is_none());
    }
}
