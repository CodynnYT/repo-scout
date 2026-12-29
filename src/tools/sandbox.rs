use std::path::{Component, Path, PathBuf};

use ignore::WalkBuilder;

use super::ToolError;

/// Keeps every tool inside one folder.
#[derive(Debug, Clone)]
pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, ToolError> {
        let root = root.as_ref();
        dunce::canonicalize(root)
            .ok()
            .filter(|path| path.is_dir())
            .map(|root| Self { root })
            .ok_or_else(|| ToolError::NotFound(root.display().to_string()))
    }

    /// Turns a path from the model into a real file inside the folder.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, ToolError> {
        let requested = Path::new(path.trim());
        if escapes(requested) {
            return Err(ToolError::Outside);
        }
        let real = dunce::canonicalize(self.root.join(requested))
            .map_err(|_| ToolError::NotFound(path.to_owned()))?;
        // Checked again on the real path, because a symlink can point anywhere.
        if !real.starts_with(&self.root) {
            return Err(ToolError::Outside);
        }
        if is_secret(requested) || is_secret(&real) {
            return Err(ToolError::Secret);
        }
        Ok(real)
    }

    /// Every visible file, skipping whatever .gitignore skips.
    pub fn files(&self) -> impl Iterator<Item = (String, PathBuf)> {
        WalkBuilder::new(&self.root)
            .require_git(false)
            .sort_by_file_path(|a, b| a.cmp(b))
            .build()
            .flatten()
            .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
            .map(ignore::DirEntry::into_path)
            .filter(|path| !is_secret(path))
            .filter_map(|path| {
                let relative = path.strip_prefix(&self.root).ok()?;
                let name = relative.to_string_lossy().replace('\\', "/");
                Some((name, path))
            })
    }
}

/// True when `..` climbs above the starting folder, or the path is absolute.
fn escapes(path: &Path) -> bool {
    let mut depth = 0i32;
    for part in path.components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::ParentDir => depth -= 1,
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return true,
        }
        if depth < 0 {
            return true;
        }
    }
    false
}

fn is_secret(path: &Path) -> bool {
    let Some(name) = path.file_name().map(|name| name.to_string_lossy()) else {
        return false;
    };
    let name = name.to_lowercase();
    let is_env = name == ".env" || (name.starts_with(".env.") && !name.ends_with(".example"));
    is_env || name.ends_with(".pem") || name.ends_with(".key") || name.starts_with("id_rsa")
}
