use color_eyre::{eyre, Result};
use glob::glob;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Compile the given program in the `directory` with the required flags and return the resulting binary path.
pub fn compile(directory: impl AsRef<Path>) -> Result<PathBuf> {
    let mut files: Vec<PathBuf> = vec![];
    for entry in glob(directory.as_ref().join("*.c").to_str().unwrap())?.flatten() {
        files.push(entry);
    }
    let status = Command::new("gcc")
        .current_dir(directory.as_ref())
        .args([
            "-fprofile-arcs",
            "-ftest-coverage",
            "-fsanitize=address",
            "-g",
            "-O0",
            "-lm",
            "-o",
            "a.out",
        ])
        .args(&files)
        .status()?;
    if !status.success() {
        return Err(eyre::eyre!(
            "Failed to compile the program in {}",
            directory.as_ref().display()
        ));
    }
    Ok(directory.as_ref().join("a.out"))
}

#[cfg(test)]
pub fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
    use std::fs;
    fs::create_dir_all(&dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(entry.path(), dst.as_ref().join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use color_eyre::Result;

    #[test]
    fn test_compile() -> Result<()> {
        let tempdir = tempfile::tempdir()?;
        copy_dir_all("tests/resources/from-file", tempdir.path())?;
        let result = compile(tempdir.path())?;
        assert_eq!(result, tempdir.path().join("a.out"));
        Ok(())
    }
    #[test]
    fn test_compile_fail() -> Result<()> {
        let tempdir = tempfile::tempdir()?;
        copy_dir_all("tests/resources/bad", tempdir.path())?;
        let result = compile(tempdir.path());
        assert!(result.is_err());
        Ok(())
    }
    #[test]
    fn test_compile_multifile() -> Result<()> {
        let tempdir = tempfile::tempdir()?;
        copy_dir_all("tests/resources/multifile", tempdir.path())?;
        let result = compile(tempdir.path())?;
        assert_eq!(result, tempdir.path().join("a.out"));
        Ok(())
    }
}
