//! Spec store — loading, saving, and managing IRR specification files.

use crate::error::{ForgeError, ForgeResult};
use crate::irr::ForgeSpec;
use std::path::{Path, PathBuf};

/// The spec store manages `.irr.yaml` files on the filesystem.
pub struct SpecStore {
    /// Root directory for the Forge project (where `.forge/` lives).
    project_root: PathBuf,
}

impl SpecStore {
    /// Create a new spec store rooted at the given directory.
    pub fn new(project_root: &Path) -> Self {
        Self {
            project_root: project_root.to_path_buf(),
        }
    }

    /// Directory where specs are stored.
    pub fn specs_dir(&self) -> PathBuf {
        self.project_root.join(".forge").join("specs")
    }

    /// Save a spec to the store.
    pub fn save(&self, name: &str, spec: &ForgeSpec) -> ForgeResult<PathBuf> {
        let dir = self.specs_dir();
        std::fs::create_dir_all(&dir)?;

        let path = dir.join(format!("{}.irr.yaml", name));
        let yaml = serde_yaml::to_string(spec)?;
        std::fs::write(&path, yaml)?;
        Ok(path)
    }

    /// Load a spec from the store by name.
    pub fn load(&self, name: &str) -> ForgeResult<ForgeSpec> {
        let path = self.specs_dir().join(format!("{}.irr.yaml", name));
        if !path.exists() {
            return Err(ForgeError::SpecNotFound(name.to_string()));
        }
        let contents = std::fs::read_to_string(&path)?;
        let spec: ForgeSpec = serde_yaml::from_str(&contents)?;
        Ok(spec)
    }

    /// Load a spec from an arbitrary file path.
    pub fn load_from_path(path: &Path) -> ForgeResult<ForgeSpec> {
        if !path.exists() {
            return Err(ForgeError::SpecNotFound(path.display().to_string()));
        }
        let contents = std::fs::read_to_string(path)?;
        let spec: ForgeSpec = serde_yaml::from_str(&contents)?;
        Ok(spec)
    }

    /// List all specs in the store.
    pub fn list(&self) -> ForgeResult<Vec<String>> {
        let dir = self.specs_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }

        let mut specs = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(".irr.yaml") {
                    specs.push(name.trim_end_matches(".irr.yaml").to_string());
                }
            }
        }
        specs.sort();
        Ok(specs)
    }

    /// Check if a spec exists in the store.
    pub fn exists(&self, name: &str) -> bool {
        self.specs_dir().join(format!("{}.irr.yaml", name)).exists()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::irr::ForgeSpec;
    use std::fs;

    #[test]
    fn test_spec_store_save_and_load() {
        let temp_dir = std::env::temp_dir().join("forge-test-spec-store");
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let store = SpecStore::new(&temp_dir);
        let spec = ForgeSpec::new("test-doc.md", "test-model");

        // Save
        let path = store.save("test-spec", &spec).unwrap();
        assert!(path.exists());

        // Load
        let loaded = store.load("test-spec").unwrap();
        assert_eq!(spec.version, loaded.version);
        assert_eq!(
            spec.metadata.source_document,
            loaded.metadata.source_document
        );

        // List
        let names = store.list().unwrap();
        assert_eq!(names, vec!["test-spec"]);

        // Exists
        assert!(store.exists("test-spec"));
        assert!(!store.exists("nonexistent"));

        // Cleanup
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
