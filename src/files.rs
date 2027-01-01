use std::fs;
use std::path::Path;
use walkdir::WalkDir;

const DEFAULT_FILES: [&str; 3] = ["ExternalHelp", "Reports-fr", "Noxturnal.fr.ndb"];

/// Copie les éléments de configuration par défaut sans écraser les fichiers existants.
pub(crate) fn copy_default_files(source: &Path, destination: &Path) -> Result<usize, String> {
    if !source.is_dir() {
        return Err(format!(
            "le dossier source « {} » est introuvable ou invalide",
            source.display()
        ));
    }
    fs::create_dir_all(destination).map_err(|error| {
        format!(
            "impossible de créer le dossier destination « {} » : {error}",
            destination.display()
        )
    })?;

    let canonical_source = source
        .canonicalize()
        .map_err(|error| format!("impossible de résoudre le dossier source : {error}"))?;
    let canonical_destination = destination
        .canonicalize()
        .map_err(|error| format!("impossible de résoudre le dossier destination : {error}"))?;
    if canonical_source == canonical_destination
        || canonical_destination.starts_with(&canonical_source)
        || canonical_source.starts_with(&canonical_destination)
    {
        return Err(
            "les dossiers source et destination ne doivent pas se contenir l’un l’autre".into(),
        );
    }

    let mut copied = 0;
    for entry in fs::read_dir(source)
        .map_err(|error| format!("impossible de lire le dossier source : {error}"))?
    {
        let entry = entry.map_err(|error| format!("impossible de lire une entrée : {error}"))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !DEFAULT_FILES
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(name))
        {
            continue;
        }
        copy_tree(&entry.path(), &destination.join(name), &mut copied)?;
    }
    Ok(copied)
}

fn copy_tree(source: &Path, destination: &Path, copied: &mut usize) -> Result<(), String> {
    for entry in WalkDir::new(source).follow_links(false) {
        let entry = entry.map_err(|error| {
            format!("impossible de parcourir « {} » : {error}", source.display())
        })?;
        let relative = entry
            .path()
            .strip_prefix(source)
            .map_err(|error| format!("chemin relatif invalide : {error}"))?;
        let target = if relative.as_os_str().is_empty() {
            destination.to_path_buf()
        } else {
            destination.join(relative)
        };
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|error| {
                format!("impossible de créer « {} » : {error}", target.display())
            })?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    format!("impossible de créer « {} » : {error}", parent.display())
                })?;
            }
            if !target.exists() {
                fs::copy(entry.path(), &target).map_err(|error| {
                    format!(
                        "impossible de copier « {} » vers « {} » : {error}",
                        entry.path().display(),
                        target.display()
                    )
                })?;
                *copied += 1;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_only_default_files_and_preserves_existing_files() -> Result<(), String> {
        let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
        let source = temp.path().join("source");
        let destination = temp.path().join("destination");
        fs::create_dir_all(source.join("ExternalHelp")).map_err(|error| error.to_string())?;
        fs::create_dir_all(source.join("Reports-fr")).map_err(|error| error.to_string())?;
        fs::write(source.join("ExternalHelp/a.txt"), b"new").map_err(|e| e.to_string())?;
        fs::write(source.join("Reports-fr/report.txt"), b"report").map_err(|e| e.to_string())?;
        fs::write(source.join("Noxturnal.fr.ndb"), b"database").map_err(|e| e.to_string())?;
        fs::write(source.join("ignored.txt"), b"ignored").map_err(|e| e.to_string())?;
        fs::create_dir_all(destination.join("ExternalHelp")).map_err(|error| error.to_string())?;
        fs::write(destination.join("ExternalHelp/a.txt"), b"old").map_err(|e| e.to_string())?;

        let copied = copy_default_files(&source, &destination)?;
        assert_eq!(copied, 2);
        assert_eq!(
            fs::read(destination.join("ExternalHelp/a.txt")).map_err(|e| e.to_string())?,
            b"old"
        );
        assert_eq!(
            fs::read(destination.join("Reports-fr/report.txt")).map_err(|e| e.to_string())?,
            b"report"
        );
        assert!(!destination.join("ignored.txt").exists());
        Ok(())
    }

    #[test]
    fn rejects_a_missing_source() {
        let temp = tempfile::tempdir().unwrap();
        assert!(copy_default_files(&temp.path().join("missing"), temp.path()).is_err());
    }

    #[test]
    fn rejects_overlapping_directories() -> Result<(), String> {
        let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
        let source = temp.path().join("source");
        fs::create_dir_all(&source).map_err(|error| error.to_string())?;
        assert!(copy_default_files(&source, &source.join("nested")).is_err());
        Ok(())
    }

    #[test]
    fn copy_tree_handles_a_single_file() -> Result<(), String> {
        let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
        let source = temp.path().join("Noxturnal.fr.ndb");
        let destination = temp.path().join("destination").join("Noxturnal.fr.ndb");
        fs::write(&source, b"database").map_err(|error| error.to_string())?;
        let mut copied = 0;
        copy_tree(&source, &destination, &mut copied)?;
        assert_eq!(copied, 1);
        assert_eq!(
            fs::read(destination).map_err(|e| e.to_string())?,
            b"database"
        );
        Ok(())
    }
}
