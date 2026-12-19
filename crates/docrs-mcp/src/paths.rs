use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::failure::{Failure, Outcome};

pub struct Workspace {
    root: PathBuf,
    written: Mutex<HashSet<PathBuf>>,
}

impl Workspace {
    pub fn new(root: &Path) -> std::io::Result<Workspace> {
        let root = root.canonicalize()?;
        if !root.is_dir() {
            return Err(std::io::Error::other("not a directory"));
        }
        Ok(Workspace {
            root,
            written: Mutex::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn show(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    pub fn input(&self, path: &str) -> Outcome<PathBuf> {
        let found = self
            .root
            .join(path)
            .canonicalize()
            .map_err(|error| Failure::new("file_not_found", format!("{path}: {error}")))?;
        self.inside(&found, path)?;
        if !found.is_file() {
            return Err(Failure::new("not_a_file", format!("{path} is not a file")));
        }
        Ok(found)
    }

    pub fn output(
        &self,
        path: &str,
        extension: &str,
        overwrite: bool,
        inputs: &[PathBuf],
    ) -> Outcome<PathBuf> {
        let wanted = self.root.join(path);
        let named = wanted
            .extension()
            .is_some_and(|found| found.eq_ignore_ascii_case(extension));
        let (Some(name), Some(parent), true) = (wanted.file_name(), wanted.parent(), named) else {
            return Err(Failure::new(
                "output_extension",
                format!("{path} must be a file name ending in .{extension}"),
            ));
        };
        let target = self.directory(parent, path)?.join(name);
        let Ok(meta) = std::fs::symlink_metadata(&target) else {
            return Ok(target);
        };
        if !meta.is_file() {
            return Err(Failure::new(
                "output_not_a_file",
                format!("{path} is a link or a directory; choose another name"),
            ));
        }
        let target = target
            .canonicalize()
            .map_err(|error| Failure::new("file_unreadable", format!("{path}: {error}")))?;
        if inputs.contains(&target) {
            return Err(Failure::new(
                "output_is_input",
                format!("{path} is the source or the template; choose another name"),
            ));
        }
        if !overwrite && !self.wrote(&target) {
            return Err(Failure::new(
                "output_exists",
                format!(
                    "{path} exists and was not made in this session; choose another name, or pass overwrite: true if the user wants it replaced"
                ),
            ));
        }
        Ok(target)
    }

    pub fn editable(&self, path: &Path, overwrite: bool) -> Outcome<()> {
        if overwrite || self.wrote(path) {
            return Ok(());
        }
        let path = self.show(path);
        Err(Failure::new(
            "not_made_here",
            format!(
                "{path} was not made in this session; work on a copy made with save_as, or pass overwrite: true if the user wants this file changed"
            ),
        ))
    }

    pub fn write(&self, target: &Path, bytes: &[u8]) -> Outcome<()> {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                Failure::new(
                    "directory_not_created",
                    format!("{}: {error}", self.show(parent)),
                )
            })?;
        }
        docrs::package::save::write_atomic(target, bytes, None)?;
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(target.to_path_buf());
        Ok(())
    }

    fn wrote(&self, target: &Path) -> bool {
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(target)
    }

    fn directory(&self, wanted: &Path, path: &str) -> Outcome<PathBuf> {
        let existing = wanted
            .ancestors()
            .find(|ancestor| ancestor.exists())
            .unwrap_or(&self.root);
        let rest = wanted.strip_prefix(existing).unwrap_or(Path::new(""));
        let plain = rest
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
        let found = existing
            .canonicalize()
            .map_err(|error| Failure::new("file_unreadable", format!("{path}: {error}")))?;
        if !plain {
            return Err(self.outside(path));
        }
        self.inside(&found, path)?;
        Ok(found.join(rest))
    }

    fn inside(&self, found: &Path, path: &str) -> Outcome<()> {
        if found.starts_with(&self.root) {
            Ok(())
        } else {
            Err(self.outside(path))
        }
    }

    fn outside(&self, path: &str) -> Failure {
        Failure::new(
            "path_outside_root",
            format!("{path} is outside the directory this server may use"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason<T>(outcome: Outcome<T>) -> String {
        outcome
            .err()
            .map(|failure| failure.reason().to_string())
            .unwrap_or_default()
    }

    #[test]
    fn files_stay_inside_the_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(dir.path().join("secret.docx"), "x").unwrap();
        let workspace = Workspace::new(&root).unwrap();
        assert_eq!(
            reason(workspace.input("../secret.docx")),
            "path_outside_root"
        );
        let absolute = dir.path().join("new.docx");
        for path in [
            "../new.docx",
            "missing/../../new.docx",
            absolute.to_str().unwrap(),
        ] {
            assert_eq!(
                reason(workspace.output(path, "docx", true, &[])),
                "path_outside_root",
                "{path}"
            );
        }
        assert!(
            workspace
                .output("deep/er/new.docx", "docx", false, &[])
                .is_ok()
        );
        assert_eq!(
            reason(workspace.output("new.txt", "docx", false, &[])),
            "output_extension"
        );
    }

    #[cfg(unix)]
    #[test]
    fn links_do_not_lead_out_of_the_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(dir.path().join("secret.docx"), "x").unwrap();
        std::os::unix::fs::symlink(dir.path(), root.join("out")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("secret.docx"), root.join("link.docx")).unwrap();
        let workspace = Workspace::new(&root).unwrap();
        assert_eq!(reason(workspace.input("link.docx")), "path_outside_root");
        assert_eq!(
            reason(workspace.output("out/new.docx", "docx", true, &[])),
            "path_outside_root"
        );
        assert_eq!(
            reason(workspace.output("link.docx", "docx", true, &[])),
            "output_not_a_file"
        );
    }

    #[test]
    fn only_files_made_here_are_replaced_without_asking() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = Workspace::new(dir.path()).unwrap();
        std::fs::write(workspace.root().join("mine.docx"), "x").unwrap();
        let mine = workspace.input("mine.docx").unwrap();
        assert_eq!(
            reason(workspace.output("mine.docx", "docx", false, &[])),
            "output_exists"
        );
        assert!(workspace.output("mine.docx", "docx", true, &[]).is_ok());
        assert_eq!(
            reason(workspace.output("mine.docx", "docx", true, &[mine])),
            "output_is_input"
        );
        let made = workspace.output("made.docx", "docx", false, &[]).unwrap();
        workspace.write(&made, b"x").unwrap();
        assert!(workspace.output("made.docx", "docx", false, &[]).is_ok());
    }
}
