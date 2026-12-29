use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Serialize)]
pub struct Listing {
    /// Empty when showing the list of drives on Windows.
    pub path: String,
    pub crumbs: Vec<Folder>,
    pub folders: Vec<Folder>,
}

#[derive(Debug, Serialize)]
pub struct Folder {
    pub name: String,
    pub path: String,
}

impl Folder {
    fn new(path: &Path) -> Self {
        let full = path.display().to_string();
        let name = path
            .file_name()
            .map_or_else(|| full.clone(), |name| name.to_string_lossy().into_owned());
        Self { name, path: full }
    }
}

/// Turns user input into a clean absolute path to a real folder.
pub fn resolve(path: &str) -> Result<PathBuf, AppError> {
    // dunce avoids the \\?\ prefix Windows adds to canonical paths.
    dunce::canonicalize(path)
        .ok()
        .filter(|path| path.is_dir())
        .ok_or_else(|| AppError::NotFound(format!("Folder not found: {path}")))
}

/// Lists the folders inside `path`, or inside the home folder when it's missing.
pub fn list(path: Option<&str>) -> Result<Listing, AppError> {
    let path = match path {
        Some("") if cfg!(windows) => return Ok(drives()),
        Some(path) => resolve(path)?,
        None => env::home_dir()
            .and_then(|home| dunce::canonicalize(home).ok())
            .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" })),
    };

    let entries = fs::read_dir(&path)
        .map_err(|_| AppError::BadRequest(format!("Can't open {}", path.display())))?;
    let mut folders: Vec<Folder> = entries
        .flatten()
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .map(|path| Folder::new(&path))
        .collect();
    folders.sort_by_key(|folder| folder.name.to_lowercase());

    let mut crumbs: Vec<Folder> = path.ancestors().map(Folder::new).collect();
    if cfg!(windows) {
        crumbs.push(this_pc());
    }
    crumbs.reverse();

    Ok(Listing {
        path: path.display().to_string(),
        crumbs,
        folders,
    })
}

fn drives() -> Listing {
    let folders = ('A'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .filter(|drive| drive.is_dir())
        .map(|drive| Folder::new(&drive))
        .collect();
    Listing {
        path: String::new(),
        crumbs: vec![this_pc()],
        folders,
    }
}

fn this_pc() -> Folder {
    Folder {
        name: "This PC".into(),
        path: String::new(),
    }
}
