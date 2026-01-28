use color_eyre::Result;
use fuzzer::compiler::compile;
use std::fs;
use std::path::{Path, PathBuf};

pub fn init_log() {
    let _ = env_logger::builder().is_test(true).try_init();
}

/// Compiles the C program which has the source code in the `source` directory by first copying it into the `target` directory.
/// Returns the resulting binary path.
pub fn compile_in(source: impl AsRef<Path>, target: impl AsRef<Path>) -> Result<PathBuf> {
    copy_dir_all(source.as_ref(), target.as_ref())?;
    compile(target.as_ref())
}

pub fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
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
