use crate::crash::BugInfo;
use crate::fuzzer::FuzzerTrait;
use crate::input_generation::{build_default_generators, generate_input, InputGenerator};
use crate::oracle::Judgement;
use crate::results::Results;
use crate::runner::Runner;
use crate::statistics::Statistics;

pub struct BlackboxFuzzer {
    runner: Runner,
    statistics: Statistics,
    results: Results,
    minimize: bool,
    timeout: u64,
    generators: Vec<(Box<dyn InputGenerator>, f64)>,
}

impl FuzzerTrait for BlackboxFuzzer {
    fn run_once(&mut self) -> color_eyre::Result<()> {
        let input = generate_input(&mut self.generators)?;

        let start = std::time::Instant::now();
        let judgement = self.runner.run_once_with_input(&input)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        self.statistics.execution_times.push(elapsed);
        self.statistics.nb_runs += 1;

        let bug = match judgement {
            Judgement::Ok => {
                return Ok(());
            }
            Judgement::Bug(bug) => bug,
        };

        match bug {
            BugInfo::Timeout(_) => {
                self.statistics.nb_hanged_runs += 1;
            }
            BugInfo::Asan(_) | BugInfo::ReturnCode(_) => {
                self.statistics.nb_failed_runs += 1;
            }
        }

        if self.results.contains(&bug) {
            return Ok(());
        }
        self.process_bug(bug, input, elapsed)?;
        self.statistics.save_statistics()?;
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

impl BlackboxFuzzer {
    pub fn new(
        runner: Runner,
        results: Results,
        statistics: Statistics,
        minimize: bool,
        timeout: u64,
    ) -> Self {
        BlackboxFuzzer {
            runner,
            results,
            statistics,
            minimize,
            timeout,
            generators: build_default_generators(false),
        }
    }
}
