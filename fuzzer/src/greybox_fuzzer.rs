use crate::crash::BugInfo;
use crate::fuzzer::FuzzerTrait;
use crate::gcov::get_coverage_report;
use crate::gcov::model::GcovReport;
use crate::grammar::GrammarWithMinimalTrees;
use crate::input_generation::{build_default_generators, generate_input, GrammarGenerator, Input};
use crate::math::max_f64_total_cmp;
use crate::mutation::mutate;
use crate::oracle::Judgement;
use crate::power_schedule::{choose_candidate_boosted, choose_candidate_simple};
use crate::results::Results;
use crate::runner::Runner;
use crate::statistics::Statistics;
use crate::PowerSchedule;
use color_eyre::eyre::ContextCompat;
use color_eyre::Result;
use gxhash::HashMap;
use log::debug;

#[derive(Debug)]
pub struct Candidate {
    pub execution_time: f64,
    pub times_selected: usize,
    pub times_increased_coverage: usize,
    pub coverage: GcovReport,
    pub input: Input,
}

impl Candidate {
    pub fn size(&self) -> usize {
        self.input.as_ref().len()
    }
}
pub struct GreyboxFuzzer {
    runner: Runner,
    power_schedule: PowerSchedule,
    candidates: Vec<Candidate>,
    hit_map: HashMap<GcovReport, usize>,
    results: Results,
    statistics: Statistics,
    timeout: u64,
    minimize: bool,
}

impl FuzzerTrait for GreyboxFuzzer {
    fn run_once(&mut self) -> Result<()> {
        self.statistics.save_statistics()?;
        let candidate = match self.power_schedule {
            PowerSchedule::Simple => choose_candidate_simple(&mut self.candidates),
            PowerSchedule::Boosted => choose_candidate_boosted(&mut self.candidates, &self.hit_map),
        }
        .context("Could not choose candidate")?;
        candidate.times_selected += 1;
        let mutated_input = mutate(&candidate.input)?;
        let start = std::time::Instant::now();
        let judgement = self.runner.run_once_with_input(&mutated_input)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        self.statistics.execution_times.push(elapsed);
        self.statistics.nb_runs += 1;
        let coverage =
            get_coverage_report(self.runner.binary.parent().context("Invalid binary path")?)?;
        self.statistics.coverage =
            max_f64_total_cmp(self.statistics.coverage, coverage.coverage_percent());
        let hit = self.hit_map.entry(coverage.clone()).or_insert(0);
        *hit += 1;
        let new_candidate = Candidate {
            execution_time: elapsed,
            times_selected: 0,
            times_increased_coverage: 0,
            coverage,
            input: mutated_input,
        };
        let mut increased_coverage = false;
        if new_candidate.coverage.total_covered_lines() > candidate.coverage.total_covered_lines() {
            candidate.times_increased_coverage += 1;
            increased_coverage = true;
        }
        if new_candidate.coverage.total_covered_lines() == candidate.coverage.total_covered_lines()
            && new_candidate.coverage != candidate.coverage
        {
            candidate.times_increased_coverage += 1;
            increased_coverage = true;
        }
        if self
            .candidates
            .iter()
            .any(|c| c.input == new_candidate.input)
        {
            // we already have this input
            return Ok(());
        }
        let is_bug = judgement.is_bug();
        if let Judgement::Bug(bug) = judgement {
            match bug {
                BugInfo::ReturnCode(_) | BugInfo::Asan(_) => {
                    self.statistics.nb_failed_runs += 1;
                }
                BugInfo::Timeout(_) => {
                    self.statistics.nb_hanged_runs += 1;
                }
            }
            if !self.results.contains(&bug) {
                self.process_bug(bug, new_candidate.input.clone(), elapsed)?;
            }
        }
        if is_bug || increased_coverage {
            self.candidates.push(new_candidate);
            self.statistics.nb_queued_seeds = self.candidates.len() as u32;
            return Ok(());
        }
        Ok(())
    }

    fn get_timeout(&self) -> u64 {
        self.timeout
    }

    fn get_statistics(&self) -> &Statistics {
        &self.statistics
    }

    fn get_statistics_mut(&mut self) -> &mut Statistics {
        &mut self.statistics
    }

    fn get_results(&self) -> &Results {
        &self.results
    }

    fn get_results_mut(&mut self) -> &mut Results {
        &mut self.results
    }

    fn get_minimize(&self) -> bool {
        self.minimize
    }

    fn get_statistics_and_runner_mut(&mut self) -> (&mut Statistics, &mut Runner) {
        (&mut self.statistics, &mut self.runner)
    }
}

impl GreyboxFuzzer {
    fn input_to_candidate(&mut self, input: Input) -> Result<Candidate> {
        let start = std::time::Instant::now();
        let judgement = self.runner.run_once_with_input(&input)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        self.statistics.execution_times.push(elapsed);
        self.statistics.nb_runs += 1;
        let coverage =
            get_coverage_report(self.runner.binary.parent().context("Invalid binary path")?)?;
        self.statistics.coverage =
            max_f64_total_cmp(self.statistics.coverage, coverage.coverage_percent());
        if let Judgement::Bug(b) = judgement {
            if !self.results.contains(&b) {
                self.process_bug(b, input.clone(), elapsed)?;
            }
        }
        Ok(Candidate {
            execution_time: elapsed,
            times_selected: 1,
            times_increased_coverage: 1,
            coverage,
            input,
        })
    }
    pub fn new_with_random_inputs(
        runner: Runner,
        power_schedule: PowerSchedule,
        results: Results,
        statistics: Statistics,
        minimize: bool,
        timeout: u64,
        include_grammars: bool,
        additional_grammar: Option<GrammarWithMinimalTrees>,
    ) -> Result<Self> {
        const INITIAL_INPUT_COUNT: usize = 100;
        let mut inputs = Vec::with_capacity(INITIAL_INPUT_COUNT);
        let mut generators = build_default_generators(include_grammars);
        if include_grammars {
            if let Some(grammar) = additional_grammar {
                generators.push((Box::new(GrammarGenerator { grammar }), 0.1));
            }
        }
        for _ in 0..INITIAL_INPUT_COUNT {
            inputs.push(generate_input(&mut generators)?);
        }
        Self::new(
            runner,
            power_schedule,
            inputs,
            results,
            statistics,
            minimize,
            timeout,
        )
    }
    pub fn new(
        runner: Runner,
        power_schedule: PowerSchedule,
        initial_inputs: Vec<Input>,
        results: Results,
        statistics: Statistics,
        minimize: bool,
        timeout: u64,
    ) -> Result<Self> {
        let mut fuzzer = GreyboxFuzzer {
            runner,
            power_schedule,
            candidates: vec![],
            hit_map: HashMap::default(),
            results,
            statistics,
            timeout,
            minimize,
        };
        debug!("Converting inputs to candidates.");
        let mut candidates = Vec::with_capacity(initial_inputs.len());
        for input in initial_inputs {
            let candidate = fuzzer.input_to_candidate(input)?;
            fuzzer.hit_map.insert(candidate.coverage.clone(), 1);
            candidates.push(candidate)
        }
        fuzzer.statistics.nb_queued_seeds = candidates.len() as u32;
        fuzzer.candidates = candidates;
        Ok(fuzzer)
    }
}
