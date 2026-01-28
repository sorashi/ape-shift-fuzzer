use crate::blackbox_fuzzer::BlackboxFuzzer;
use crate::compiler::compile;
use crate::fuzzer::FuzzerTrait;
use crate::grammar::GrammarWithMinimalTrees;
use crate::greybox_fuzzer::GreyboxFuzzer;
use crate::input_generation::Input;
use crate::results::Results;
use crate::runner::Runner;
use crate::statistics::Statistics;
use bnf::Grammar;
use clap::ValueEnum;
use color_eyre::Result;
use serde::Serialize;
use std::fs;
use std::fs::read_dir;
use std::path::{Path, PathBuf};
use std::str::FromStr;

mod blackbox_fuzzer;
pub mod compiler;
pub mod crash;
mod fuzzer;
pub mod gcov;
mod grammar;
mod greybox_fuzzer;
pub mod input_generation;
mod math;
pub mod minimization;
mod mutation;
pub mod oracle;
mod power_schedule;
pub mod results;
pub mod runner;
pub mod signals;
pub mod statistics;

pub enum InputWay {
    Stdin,
    File(PathBuf),
}
#[derive(ValueEnum, Serialize, Clone, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PowerSchedule {
    Simple,
    Boosted,
}
#[derive(ValueEnum, Serialize, Clone, Debug, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Fuzzer {
    Blackbox,
    Greybox,
    Best,
}

/// Run the fuzzer with the given parameters. If timeout = 0, the fuzzer will run indefinitely (or until an interruption signal).
pub fn run_fuzzer(
    binary: impl AsRef<Path>,
    input_way: InputWay,
    output_dir: impl AsRef<Path>,
    minimize: bool,
    timeout: u64,
    fuzzer: Fuzzer,
    power_schedule: PowerSchedule,
    input_seeds: Option<impl AsRef<Path>>,
    grammar_path: Option<impl AsRef<Path>>,
) -> Result<()> {
    let results = Results::new_from_directory(output_dir.as_ref().to_owned())?;
    let statistics = Statistics::new(
        output_dir.as_ref().to_owned(),
        binary.as_ref().to_string_lossy().to_string(),
    );
    let mut binary = binary.as_ref().to_owned();
    let mut fuzzer: Box<dyn FuzzerTrait> = match fuzzer {
        Fuzzer::Blackbox => {
            let runner = Runner::new(binary.clone(), input_way);
            let fuzzer = BlackboxFuzzer::new(runner, results, statistics, minimize, timeout);
            Box::new(fuzzer)
        }
        f @ (Fuzzer::Greybox | Fuzzer::Best) => {
            let compiled = compile(&binary)?;
            binary = compiled;
            let runner = Runner::new(binary, input_way);
            let mut inputs = vec![];
            if let Some(seed_dir) = input_seeds {
                for file in read_dir(seed_dir)?.filter_map(|f| f.ok()) {
                    let input = Input::from_file(file.path())?;
                    inputs.push(input);
                }
            }
            let grammar = grammar_path.map(|p| {
                GrammarWithMinimalTrees::new(
                    Grammar::from_str(&fs::read_to_string(p).unwrap()).unwrap(),
                )
                .unwrap()
            });
            let fuzzer = {
                if inputs.is_empty() {
                    GreyboxFuzzer::new_with_random_inputs(
                        runner,
                        power_schedule,
                        results,
                        statistics,
                        minimize,
                        timeout,
                        f == Fuzzer::Best,
                        grammar,
                    )?
                } else {
                    GreyboxFuzzer::new(
                        runner,
                        power_schedule,
                        inputs,
                        results,
                        statistics,
                        minimize,
                        timeout,
                    )?
                }
            };
            Box::new(fuzzer)
        }
    };
    fuzzer.run_loop()?;
    Ok(())
}
