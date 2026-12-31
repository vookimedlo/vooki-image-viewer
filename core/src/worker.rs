//! Vlákno, které dekóduje obrázky mimo UI.

use std::{
    path::PathBuf,
    sync::mpsc::{self, Sender},
};

use crate::loader::{self, LoadError, Loaded};

pub struct Worker(Sender<PathBuf>);

impl Worker {
    /// `done` se volá z pracovního vlákna.
    pub fn new(done: impl Fn(PathBuf, Result<Loaded, LoadError>) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<PathBuf>();
        std::thread::spawn(move || {
            while let Ok(mut path) = rx.recv() {
                // Při rychlém listování má smysl jen poslední požadavek.
                while let Ok(newer) = rx.try_recv() {
                    path = newer;
                }
                let result = loader::load(&path);
                done(path, result);
            }
        });
        Self(tx)
    }

    pub fn load(&self, path: PathBuf) {
        // Vlákno žije stejně dlouho jako aplikace, odeslání selže jen při konci.
        let _ = self.0.send(path);
    }
}
