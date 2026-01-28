use color_eyre::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::BufWriter;
use std::path::PathBuf;

const FUZZER_NAME: &str = "ape_shift";

pub struct Statistics {
    pub execution_times: Vec<f64>,
    fuzzed_program: String,
    pub nb_runs: u32,
    pub nb_failed_runs: u32,
    pub nb_hanged_runs: u32,
    pub nb_queued_seeds: u32,
    pub coverage: f64,
    pub nb_unique_failures: u32,
    pub minimization_before: u32,
    pub minimization_steps: Vec<usize>,
    pub minimization_execution_times: Vec<f64>,
    output_folder: PathBuf,
}

impl Statistics {
    pub fn new(output_folder: PathBuf, fuzzed_program: String) -> Self {
        Self {
            execution_times: vec![],
            fuzzed_program,
            nb_runs: 0,
            nb_failed_runs: 0,
            nb_hanged_runs: 0,
            nb_queued_seeds: 0,
            coverage: 0.,
            nb_unique_failures: 0,
            minimization_before: 0,
            minimization_steps: vec![],
            minimization_execution_times: vec![],
            output_folder,
        }
    }
    pub fn compute_statistics(&self) -> FuzzerData {
        FuzzerData {
            fuzzer_name: FUZZER_NAME.to_string(),
            fuzzed_program: self.fuzzed_program.clone(),
            nb_runs: self.nb_runs,
            nb_failed_runs: self.nb_failed_runs,
            nb_hanged_runs: self.nb_hanged_runs,
            nb_unique_failures: self.nb_unique_failures,
            execution_time: Self::compute_execution_time(&self.execution_times),
            minimization: Minimization {
                avg_steps: (self.minimization_steps.iter().sum::<usize>() as u32)
                    .checked_div(self.minimization_steps.len() as u32)
                    .unwrap_or(0),
                before: self.minimization_before,
                execution_time: Self::compute_execution_time(&self.minimization_execution_times),
            },
            nb_queued_seeds: self.nb_queued_seeds,
            coverage: Some(self.coverage),
        }
    }

    pub fn save_statistics(&self) -> Result<()> {
        let data = self.compute_statistics();
        let file = self.output_folder.join("stat.json");
        fs::create_dir_all(&self.output_folder)?;
        let f = std::fs::File::create(file)?;
        let writer = BufWriter::new(f);
        serde_json::to_writer_pretty(writer, &data)?;
        Ok(())
    }

    fn compute_execution_time(times: &[f64]) -> ExecutionTime {
        ExecutionTime {
            average: {
                if times.is_empty() {
                    0.
                } else {
                    times.iter().sum::<f64>() / times.len() as f64
                }
            },
            max: *times
                .iter()
                .max_by(|a, b| a.partial_cmp(b).unwrap())
                .unwrap_or(&0.),
            min: *times
                .iter()
                .min_by(|a, b| a.partial_cmp(b).unwrap())
                .unwrap_or(&0.),
            median: {
                if times.is_empty() {
                    0.
                } else {
                    let mut sorted = times.to_vec();
                    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let mid = sorted.len() / 2;
                    if sorted.len() % 2 == 0 {
                        (sorted[mid] + sorted[mid - 1]) / 2.0
                    } else {
                        sorted[mid]
                    }
                }
            },
        }
    }
}

impl Drop for Statistics {
    fn drop(&mut self) {
        self.save_statistics().unwrap();
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ExecutionTime {
    pub average: f64,
    pub median: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Minimization {
    pub before: u32,
    pub avg_steps: u32,
    pub execution_time: ExecutionTime,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct FuzzerData {
    pub fuzzer_name: String,
    pub fuzzed_program: String,
    pub nb_runs: u32,
    pub nb_failed_runs: u32,
    pub nb_hanged_runs: u32,
    #[serde(default)] // 0 if not present
    pub nb_queued_seeds: u32,
    pub coverage: Option<f64>,
    pub execution_time: ExecutionTime,
    pub nb_unique_failures: u32,
    pub minimization: Minimization,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_statistic_computation() -> Result<()> {
        let temp = tempdir()?;
        let mut stat = Statistics::new(temp.path().to_owned(), "test".to_string());
        stat.minimization_steps.push(1);
        stat.minimization_steps.push(10);
        stat.minimization_execution_times
            .extend_from_slice(&[1.0, 3.0]);
        stat.execution_times.extend_from_slice(&[1.0, 10.0]);
        let data = stat.compute_statistics();
        assert_eq!(data.fuzzer_name, FUZZER_NAME);
        assert_eq!(data.fuzzed_program, "test");
        assert_eq!(data.minimization.avg_steps, 5);
        assert_eq!(data.minimization.execution_time.average, 2.0);
        assert_eq!(data.minimization.execution_time.median, 2.0);
        assert_eq!(data.minimization.execution_time.min, 1.0);
        assert_eq!(data.minimization.execution_time.max, 3.0);
        assert_eq!(data.execution_time.average, 5.5);
        assert_eq!(data.execution_time.median, 5.5);
        assert_eq!(data.execution_time.min, 1.0);
        assert_eq!(data.execution_time.max, 10.0);
        Ok(())
    }
}
