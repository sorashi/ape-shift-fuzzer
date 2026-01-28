pub mod common;

use crate::common::{compile_in, copy_dir_all, init_log};
use color_eyre::Result;
use fuzzer::crash::BugInfo;
use fuzzer::gcov::get_coverage_report;
use fuzzer::input_generation::Input;
use fuzzer::minimization::minimize;
use fuzzer::runner::Runner;
use fuzzer::signals::TERM;
use fuzzer::statistics::Statistics;
use fuzzer::{run_fuzzer, Fuzzer, InputWay, PowerSchedule};
use log::warn;
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use std::{fs, thread};

#[test]
fn run_blackbox_fuzzer_test() -> Result<()> {
    init_log();
    const TIME: u64 = 2;
    let _ = TERM.set(Arc::new(AtomicBool::new(false)));
    let tempdir = tempfile::tempdir()?;
    let binary = compile_in("./tests/resources/from-file", tempdir.path())?;
    let thread = thread::spawn(move || {
        run_fuzzer(
            binary,
            InputWay::File(tempdir.path().join("test.bin")),
            tempdir.path().join("results"),
            true,
            TIME,
            Fuzzer::Blackbox,
            PowerSchedule::Simple,
            None::<PathBuf>,
            None::<PathBuf>,
        )
        .unwrap();
        tempdir
    });
    let start = std::time::Instant::now();

    while !thread.is_finished() {
        if start.elapsed() > Duration::from_secs(TIME * 5) {
            panic!("Timeout");
        }
        thread::yield_now();
    }

    let tempdir = thread.join().unwrap();
    assert!(tempdir.path().join("results").exists());
    if !tempdir
        .path()
        .join("results")
        .join("crashes")
        .join("0000.json")
        .exists()
    {
        warn!("Crash not found");
    }
    assert!(tempdir.path().join("results").join("stat.json").exists());
    Ok(())
}

#[test]
fn run_greybox_fuzzer_test() -> Result<()> {
    init_log();
    const TIME: u64 = 2;
    let _ = TERM.set(Arc::new(AtomicBool::new(false)));
    let tempdir = tempfile::tempdir()?;
    copy_dir_all("tests/resources/from-file", tempdir.path())?;
    let input_seeds_dir = tempdir.path().join("input-seeds");
    fs::create_dir(&input_seeds_dir)?;
    fs::write(input_seeds_dir.join("seed1"), "20 ==")?;
    fs::write(input_seeds_dir.join("seed2"), "1 ====")?;
    let thread = std::thread::spawn(move || {
        run_fuzzer(
            tempdir.path(),
            InputWay::File(tempdir.path().join("test.bin")),
            tempdir.path().join("results"),
            true,
            TIME,
            Fuzzer::Greybox,
            PowerSchedule::Simple,
            Some(input_seeds_dir),
            None::<PathBuf>,
        )
        .unwrap();
        tempdir
    });
    let start = std::time::Instant::now();

    while !thread.is_finished() {
        if start.elapsed() > Duration::from_secs(TIME * 5) {
            panic!("Timeout");
        }
        thread::yield_now();
    }

    let tempdir = thread.join().unwrap();
    assert!(tempdir.path().join("results").exists());
    if !tempdir
        .path()
        .join("results")
        .join("crashes")
        .join("0000.json")
        .exists()
    {
        warn!("Crash not found");
    }
    assert!(tempdir.path().join("results").join("stat.json").exists());
    Ok(())
}

#[test]
fn minimization_test() -> Result<()> {
    init_log();
    let tempdir = tempfile::tempdir()?;

    let binary = compile_in("./tests/resources/minimization", tempdir.path())?;

    let initial_input = Input::String(CString::new("aaaabb(=abcd=)xxxx")?);
    let mut statistics = Statistics::new(
        tempdir.path().to_owned(),
        binary.to_string_lossy().to_string(),
    );
    let mut runner = Runner::new(binary, InputWay::Stdin);
    let minimization = minimize(
        &mut runner,
        &initial_input,
        &BugInfo::ReturnCode(1),
        &mut statistics,
    )?;
    match minimization.minimized_input {
        Input::String(s) => assert_eq!(s.to_str()?, "()"),
        _ => panic!("Invalid input type"),
    }
    Ok(())
}

#[test]
fn gcov_test() -> Result<()> {
    let tempdir = tempfile::tempdir()?;
    let binary = compile_in("./tests/resources/uniq", tempdir.path())?;
    let runner = Runner::new(binary, InputWay::Stdin);
    runner.run_once_with_input(&Input::String(CString::new("a")?))?;
    let coverage = get_coverage_report(tempdir.path())?;
    assert!(coverage.coverage_percent() - 24.85 < 0.01);
    assert_eq!(coverage.total_lines(), 165);
    assert_eq!(coverage.total_covered_lines(), 41);
    runner.run_once_with_input(&Input::String(CString::new("a")?))?;

    let coverage = get_coverage_report(tempdir.path())?;
    assert_eq!(coverage.total_lines(), 165);
    assert_eq!(coverage.total_covered_lines(), 41);
    assert!(coverage.coverage_percent() - 24.85 < 0.01);
    Ok(())
}
