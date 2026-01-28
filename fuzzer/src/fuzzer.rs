use crate::crash::BugInfo;
use crate::input_generation::Input;
use crate::minimization::minimize;
use crate::oracle::InterruptedError;
use crate::results::Results;
use crate::runner::Runner;
use crate::signals::TERM;
use crate::statistics::Statistics;
use log::{debug, warn};
use std::sync::atomic::Ordering;

pub trait FuzzerTrait {
    /// Runs the fuzzer once from input generation to minimization.
    fn run_once(&mut self) -> color_eyre::Result<()>;
    fn get_timeout(&self) -> u64;
    fn get_statistics(&self) -> &Statistics;
    fn get_statistics_mut(&mut self) -> &mut Statistics;
    fn get_results(&self) -> &Results;
    fn get_results_mut(&mut self) -> &mut Results;
    fn get_minimize(&self) -> bool;
    fn get_statistics_and_runner_mut(&mut self) -> (&mut Statistics, &mut Runner);
    /// Runs the fuzzer until a termination signal is received or the timeout is reached.
    fn run_loop(&mut self) -> color_eyre::Result<()> {
        let start = std::time::Instant::now();
        debug!("Starting loop.");
        while !TERM.get().unwrap().load(Ordering::Relaxed) {
            match self.run_once() {
                Ok(_) => {}
                Err(err) => {
                    if let Some(interrupted_error) = err.downcast_ref::<InterruptedError>() {
                        warn!("Child process interrupted by signal. {}", interrupted_error);
                        break;
                    }
                    return Err(err);
                }
            }
            if self.get_timeout() > 0 && start.elapsed().as_secs() >= self.get_timeout() {
                warn!("Timeout reached.");
                break;
            }
        }
        warn!("Received a termination signal.");
        let data = self.get_statistics().compute_statistics();
        println!("End of fuzzing. Statistics: {:#?}", data);
        self.get_statistics_mut().save_statistics()?;
        self.get_results_mut().flush()?;
        Ok(())
    }
    // Process a bug by potentially minimizing it and registering it in the results.
    fn process_bug(
        &mut self,
        bug: BugInfo,
        input: Input,
        execution_time: f64,
    ) -> color_eyre::Result<()> {
        if !self.get_minimize() {
            self.get_results_mut()
                .register_bug(bug, input, execution_time, None)?;
            self.get_statistics_mut().nb_unique_failures += 1;
            return Ok(());
        }
        let (statistics, runner) = self.get_statistics_and_runner_mut();
        let minimization = minimize(runner, &input, &bug, statistics)?;
        self.get_statistics_mut()
            .minimization_execution_times
            .push(minimization.minimization_progress.execution_time);
        self.get_statistics_mut()
            .minimization_steps
            .push(minimization.minimization_progress.nb_steps as usize);
        self.get_results_mut().register_bug(
            bug,
            minimization.minimized_input,
            minimization.execution_time_with_minimized,
            Some(minimization.minimization_progress),
        )?;
        self.get_statistics_mut().nb_unique_failures += 1;
        for other in minimization.others_found {
            if self.get_results().contains(&other.bug) {
                continue;
            }
            self.process_bug(other.bug, other.input, 0.)?
        }
        Ok(())
    }
}
