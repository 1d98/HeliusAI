use std::path::PathBuf;

const APP_DIR: &str = "HeliusAI";

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub models_dir: PathBuf,
    pub sessions_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    pub fn new() -> Self {
        let data_dir = data_dir_root();
        Self {
            db_path: data_dir.join("db.sqlite"),
            models_dir: data_dir.join("models"),
            sessions_dir: data_dir.join("sessions"),
            cache_dir: data_dir.join("cache"),
            logs_dir: data_dir.join("logs"),
            data_dir,
        }
    }

    /// Build a self-contained `AppPaths` rooted at `root`. Used by tests so the
    /// suite never touches the user's real `~/HeliusAI/...` directory tree.
    pub fn with_root(root: PathBuf) -> Self {
        Self {
            data_dir: root.clone(),
            db_path: root.join("db.sqlite"),
            models_dir: root.join("models"),
            sessions_dir: root.join("sessions"),
            cache_dir: root.join("cache"),
            logs_dir: root.join("logs"),
        }
    }

    pub fn ensure_all(&self) -> std::io::Result<()> {
        for dir in [
            &self.data_dir,
            &self.models_dir,
            &self.sessions_dir,
            &self.cache_dir,
            &self.logs_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

impl Default for AppPaths {
    fn default() -> Self {
        Self::new()
    }
}

fn data_dir_root() -> PathBuf {
    dirs::data_dir()
        .expect("no platform data_dir available")
        .join(APP_DIR)
}

pub fn data_dir() -> PathBuf {
    AppPaths::new().data_dir
}

pub fn db_path() -> PathBuf {
    AppPaths::new().db_path
}

pub fn models_dir() -> PathBuf {
    AppPaths::new().models_dir
}

pub fn sessions_dir() -> PathBuf {
    AppPaths::new().sessions_dir
}

pub fn cache_dir() -> PathBuf {
    AppPaths::new().cache_dir
}

pub fn logs_dir() -> PathBuf {
    AppPaths::new().logs_dir
}

pub fn ensure_data_dir() -> std::io::Result<()> {
    AppPaths::new().ensure_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_contains_heliusai() {
        let p = data_dir();
        assert!(
            p.ends_with("HeliusAI") || p.to_string_lossy().contains("HeliusAI"),
            "expected path to end with HeliusAI, got {:?}",
            p
        );
    }

    #[test]
    fn db_path_is_under_data_dir() {
        let p = db_path();
        assert!(p.starts_with(data_dir()));
        assert_eq!(p.file_name().and_then(|s| s.to_str()), Some("db.sqlite"));
    }

    #[test]
    fn paths_creates_all_subdirs() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path().to_path_buf();
        let paths = AppPaths {
            data_dir: base.join("data"),
            db_path: base.join("data").join("db.sqlite"),
            models_dir: base.join("data").join("models"),
            sessions_dir: base.join("data").join("sessions"),
            cache_dir: base.join("data").join("cache"),
            logs_dir: base.join("data").join("logs"),
        };

        paths.ensure_all().expect("ensure_all");

        for dir in [
            &paths.data_dir,
            &paths.models_dir,
            &paths.sessions_dir,
            &paths.cache_dir,
            &paths.logs_dir,
        ] {
            assert!(dir.is_dir(), "expected dir {:?} to exist", dir);
        }
    }
}
