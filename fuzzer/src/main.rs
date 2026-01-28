use clap::Parser;
use color_eyre::eyre::eyre;
use color_eyre::Result;
use fuzzer::signals::register_signal_hooks;
use fuzzer::{run_fuzzer, Fuzzer, InputWay, PowerSchedule};
use log::debug;
use std::path::PathBuf;

fn bool_from_zero_one(s: &str) -> Result<bool> {
    match s.to_lowercase().as_str() {
        "0" | "false" => Ok(false),
        "1" | "true" => Ok(true),
        _ => Err(eyre!("Expected 0 or 1")),
    }
}

#[derive(Parser, Debug)]
struct Options {
    /// Either `stdin` to send the input through stdin OR a filename to save the input into a filename and then pass it as the first argument to the binary.
    #[clap(short = 'w', long = "way", default_value = "stdin")]
    input_way: String,
    /// The output directory
    #[clap(short = 'o', long = "output", default_value = "results")]
    output_dir: PathBuf,
    /// Whether to activate or deactivate minimization
    #[clap(short = 'm', long = "minimize", default_value = "true")]
    minimize: String,
    /// Timeout in seconds
    #[clap(short = 't', long = "timeout")]
    timeout: Option<u64>,
    /// Which version of the fuzzer to use
    #[clap(short = 'f', long = "fuzzer", default_value = "greybox")]
    fuzzer: Fuzzer,
    /// Which power schedule to use
    #[clap(short = 'p', long = "power-schedule", default_value = "simple")]
    power_schedule: PowerSchedule,
    /// Directory where the initial seeds are located. If not provided or empty, a new folder is created and populated with seeds.
    #[clap(short = 's', long = "input-seeds")]
    input_seeds: Option<PathBuf>,
    /// Indicates the path where to find the grammar describing the inputs.
    #[clap(short = 'g', long = "grammar")]
    grammar: Option<PathBuf>,
    /// The binary to fuzz.
    binary: PathBuf,
}

fn path_to_none_if_empty(p: PathBuf) -> Option<PathBuf> {
    if p.to_string_lossy().is_empty() {
        None
    } else {
        Some(p)
    }
}

fn main() -> Result<()> {
    env_logger::init();
    color_eyre::install()?;

    register_signal_hooks()?;

    let options = Options::parse();
    debug!("Options: {:?}", options);
    let input_way = match options.input_way.as_str() {
        "stdin" => InputWay::Stdin,
        s => InputWay::File(s.into()),
    };
    let minimize = bool_from_zero_one(&options.minimize)?;
    run_fuzzer(
        &options.binary,
        input_way,
        &options.output_dir,
        minimize,
        options.timeout.unwrap_or(0),
        options.fuzzer,
        options.power_schedule,
        options.input_seeds.and_then(path_to_none_if_empty),
        options.grammar.and_then(path_to_none_if_empty),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use color_eyre::Result;

    #[test]
    fn test_bool_parsing() -> Result<()> {
        assert!(!bool_from_zero_one("0")?);
        assert!(bool_from_zero_one("1")?);
        assert!(bool_from_zero_one("test").is_err());
        Ok(())
    }
}
