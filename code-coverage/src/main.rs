use crate::instrumentation::{does_code_contain_main, Instrumentor};
use clap::Parser as ClapParser;
use color_eyre::eyre::{eyre, Context, ContextCompat, OptionExt, Result};
use instrumentation::ProcessedFile;
use log::{debug, info};
use std::fs::{metadata, File};
use std::path::Path;
use std::process::Command;
use std::{
    fs::{self},
    path::PathBuf,
};
use temp_dir::TempDir;
use tree_sitter::{Parser, Tree};

mod instrumentation;

#[derive(clap::Parser)]
#[command(version, about)]
struct Cli {
    /// The path to the file or directory to instrument.
    /// If it's a single file, only the instrumented version is printed to stdout.
    /// If it's a directory, the program is compiled and the resulting coverage file will be written to ./coverage.lcov
    path: PathBuf,
    #[clap(short = 'k', long = "keep")]
    /// Keep temporary files.
    keep_temp: bool,
    #[clap(short = 'p', long = "print-path")]
    /// Print the path of the temporary directory on the first line of stdout.
    print_path: bool,
    /// Additional arguments to pass to the compiled program.
    args: Vec<String>,
}

fn single_file(path: impl AsRef<Path>) -> Result<()> {
    let code = fs::read_to_string(&path)?;

    let mut parser = Parser::new();
    let language = tree_sitter_c::LANGUAGE;
    parser
        .set_language(&language.into())
        .context("Error while loading the C parser.")?;

    let tree = parser
        .parse(code.clone(), None)
        .ok_or_eyre("Failed to parse")?;
    info!("last row: {}", tree.root_node().end_position().row);
    let root = tree.root_node();
    debug!("Parsed:\n{}\n=============\n{}", code, root.to_sexp());
    let mut instrumentation = Instrumentor::new(
        tree.walk(),
        &code,
        path.as_ref()
            .to_str()
            .context("Invalid filename, it's a non-UTF-8 string")?
            .into(),
        None,
        false,
        None,
    );
    info!("BEGIN INSTRUMENTATION");
    instrumentation.run()?;
    println!("{}", instrumentation.result());
    Ok(())
}

fn many_files(
    path: impl AsRef<Path>,
    keep: bool,
    print_path: bool,
    additional_args: Vec<String>,
) -> Result<()> {
    let tempdir = TempDir::new()?;
    copy_dir_all(&path, tempdir.path())?;
    if print_path {
        println!("{}", tempdir.path().display());
    }
    info!("copied to {}", tempdir.path().display());
    let mut parser = Parser::new();
    let language = tree_sitter_c::LANGUAGE;
    parser
        .set_language(&language.into())
        .context("Error while loading the C parser.")?;
    let glob = globmatch::Builder::new("**/*.{c,h}")
        .build(&path)
        .map_err(|e| eyre!("Error while globbing: {}", e))?;
    let mut main_tree: Option<Tree> = None;
    let mut main_filename: Option<PathBuf> = None;
    let mut results = vec![];
    let mut any = false;
    let mut files = vec![];
    for file in glob {
        any = true;
        let file = file.map_err(|e| eyre!("Error while globbing: {}", e))?;
        let file = file.strip_prefix(&path)?;
        files.push(file.to_path_buf());
        info!("Processing file: {}", file.display());
        let code = fs::read_to_string(tempdir.path().join(file))?;
        let tree = &parser.parse(&code, None).ok_or_eyre("Failed to parse")?;
        let main = does_code_contain_main(&language.into(), tree, &code)?;
        if main {
            // defer main
            if main_tree.is_some() || main_filename.is_some() {
                return Err(eyre!(
                    "Multiple main functions found {} {}",
                    main_filename.unwrap().display(),
                    file.display()
                ));
            }
            main_tree = Some(tree.clone());
            main_filename = Some(file.to_path_buf());
            continue;
        }
        let output_path = tempdir.path().join(file);
        let mut instrumentation = Instrumentor::new(
            tree.walk(),
            &code,
            file.to_str().context("")?.to_string(),
            None,
            true,
            Some(tempdir.path().to_path_buf()),
        );
        instrumentation.run()?;
        let result = instrumentation.result().to_string();
        results.push(ProcessedFile {
            lines_total: tree.root_node().end_position().row,
            lines_instrumented: instrumentation.get_lines_instrumented(),
            relative_path: file.to_path_buf(),
        });
        fs::write(output_path, result)?;
    }
    if !any {
        info!("No C files found.");
        // create/truncate coverage.lcov
        File::create(path.as_ref().join("coverage.lcov"))?;
        return Ok(());
    }
    // main must be last
    let tree = main_tree.context("Main function not found!")?;
    let file = main_filename.context("Main function not found!")?;
    let code = fs::read_to_string(tempdir.path().join(&file))?;
    let mut instrumentation = Instrumentor::new(
        tree.walk(),
        &code,
        file.to_str().context("Bad filename")?.to_string(),
        Some(results),
        true,
        Some(tempdir.path().to_path_buf()),
    );
    info!("Instrumenting file");
    instrumentation.run()?;
    fs::write(tempdir.path().join(&file), instrumentation.result())?;
    let res = compile_and_execute(
        &files,
        tempdir.path().join("a.out"),
        tempdir.path(),
        &additional_args,
    );
    if res.is_err() {
        if keep {
            tempdir.leak();
        }
        return res;
    }
    fs::copy(
        tempdir.path().join("coverage.lcov"),
        path.as_ref().join("coverage.lcov"),
    )?;
    if keep {
        info!("Keeping temporary files at {}", tempdir.path().display());
        tempdir.leak();
    }
    Ok(())
}

fn compile_and_execute(
    paths: &[impl AsRef<Path>],
    output: impl AsRef<Path>,
    cwd: impl AsRef<Path>,
    additional_args: &Vec<String>,
) -> Result<()> {
    let status = Command::new("cc")
        .current_dir(&cwd)
        .arg("-O0")
        .arg("-o")
        .arg(output.as_ref())
        .args(paths.iter().map(|p| p.as_ref()))
        .status()?;
    info!("cd {}", cwd.as_ref().display());
    info!(
        "cc -O0 -o {} {}",
        output.as_ref().display(),
        paths
            .iter()
            .map(|p| p.as_ref().display().to_string())
            .collect::<Vec<_>>()
            .join(" ")
    );
    if !status.success() {
        return Err(eyre!("Failed to compile"));
    }
    Command::new(output.as_ref())
        .current_dir(cwd)
        .args(additional_args)
        .status()?;
    Ok(())
}
fn main() -> Result<()> {
    env_logger::init();
    color_eyre::install()?;

    let cli = Cli::parse();
    let meta = metadata(&cli.path)?;
    if meta.is_file() {
        single_file(&cli.path)?;
    } else if meta.is_dir() {
        many_files(&cli.path, cli.keep_temp, cli.print_path, cli.args)?;
    } else {
        return Err(eyre!("Invalid path"));
    }
    Ok(())
}
fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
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
    #[test]
    fn test1() {
        // no tests yet, see readme
    }
}
