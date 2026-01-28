use crate::crash::{BugInfo, CrashReport, Minimization, OracleType};
use crate::input_generation::Input;
use base64::prelude::BASE64_STANDARD;
use base64::Engine;
use color_eyre::Result;
use log::debug;
use std::io::BufReader;
use std::path::{Path, PathBuf};

pub struct Results {
    output_directory: PathBuf,
    crashes: Vec<CrashReport>,
    saved: usize,
}

impl Results {
    pub fn new_from_directory(output_directory: PathBuf) -> Result<Self> {
        let mut results = Self {
            output_directory,
            crashes: Vec::new(),
            saved: 0,
        };
        results.load_from_output_directory()?;
        results.make_dirs()?;
        Ok(results)
    }

    fn make_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(self.crashes_directory())?;
        std::fs::create_dir_all(self.hangs_directory())?;
        Ok(())
    }

    fn crash_report_from_file(file: PathBuf) -> Result<CrashReport> {
        let reader = BufReader::new(std::fs::File::open(file)?);
        Ok(serde_json::from_reader(reader)?)
    }
    fn load_from_directory(&mut self, directory: &Path) -> Result<()> {
        if directory.exists() {
            for entry in std::fs::read_dir(directory)? {
                let entry = entry?;
                let crash = Self::crash_report_from_file(entry.path())?;
                self.crashes.push(crash);
                self.saved += 1;
            }
        }
        Ok(())
    }
    fn load_from_output_directory(&mut self) -> Result<()> {
        assert_eq!(self.crashes.len(), 0, "Crashes already loaded");
        if !self.output_directory.exists() {
            return Ok(());
        }
        self.load_from_directory(&self.crashes_directory())?;
        self.load_from_directory(&self.hangs_directory())?;
        Ok(())
    }

    fn crashes_directory(&self) -> PathBuf {
        self.output_directory.join("crashes")
    }

    fn hangs_directory(&self) -> PathBuf {
        self.output_directory.join("hangs")
    }

    pub fn contains(&self, bug: &BugInfo) -> bool {
        // this could be done using a HashMap, but the number of crashes is expected to be low
        self.crashes
            .iter()
            .any(|previous| previous.bug_info.equivalent(bug))
    }

    pub fn add_crash(&mut self, crash: CrashReport) {
        if self.contains(&crash.bug_info) {
            debug!("Crash already exists in results");
            return;
        }
        println!("Found a new unique bug.");
        println!(
            "{}",
            serde_json::to_string_pretty(&crash).unwrap_or("Failed to serialize.".to_string())
        );
        self.crashes.push(crash);
    }

    /// Flushes the results to disk
    pub fn flush(&mut self) -> Result<()> {
        let crashes_directory = self.crashes_directory();
        let hangs_directory = self.hangs_directory();
        for crash in &self.crashes[self.saved..] {
            let directory = match crash.oracle {
                OracleType::Timeout => &hangs_directory,
                _ => &crashes_directory,
            };
            std::fs::create_dir_all(directory)?;
            let file = directory.join(format!("{:04}.json", self.saved));
            let f = std::fs::File::create(file)?;
            let writer = std::io::BufWriter::new(f);
            serde_json::to_writer_pretty(writer, crash)?;
            self.saved += 1;
        }
        Ok(())
    }
    pub fn register_bug(
        &mut self,
        bug: BugInfo,
        input: Input,
        execution_time: f64,
        minimization: Option<Minimization>,
    ) -> Result<()> {
        let mut base64 = false;
        let unminimized_size = input.as_ref().len() as u64;
        let input_string = match input {
            Input::String(s) => s.to_str()?.to_string(),
            Input::Bytes(b) => {
                if !b.contains(&0) {
                    match std::str::from_utf8(&b) {
                        Ok(s) => s.to_string(),
                        Err(_) => {
                            base64 = true;
                            BASE64_STANDARD.encode(&b)
                        }
                    }
                } else {
                    base64 = true;
                    BASE64_STANDARD.encode(&b)
                }
            }
        };
        let oracle_type = (&bug).into();
        let crash = CrashReport {
            bug_info: bug,
            base64,
            input: input_string,
            execution_time,
            oracle: oracle_type,
            minimization: minimization.unwrap_or(Minimization {
                execution_time: 0.,
                nb_steps: 0,
                unminimized_size,
            }),
        };
        self.add_crash(crash);
        self.flush()?;
        Ok(())
    }
}

impl Drop for Results {
    fn drop(&mut self) {
        self.flush().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use crate::crash::{BugInfo, CrashReport, Minimization, OracleType};
    use crate::results::Results;
    use color_eyre::Result;
    use std::fs;
    use tempfile::{tempdir, TempDir};

    fn create_new() -> Result<(Results, TempDir)> {
        let temp = tempdir()?;
        let results = Results::new_from_directory(temp.path().join("results"))?;
        Ok((results, temp))
    }

    fn mock_crash() -> CrashReport {
        CrashReport {
            bug_info: BugInfo::ReturnCode(1),
            base64: false,
            input: "test".to_string(),
            execution_time: 0.0,
            oracle: OracleType::ReturnCode,
            minimization: Minimization {
                execution_time: 0.0,
                nb_steps: 0,
                unminimized_size: 0,
            },
        }
    }

    fn mock_hang() -> CrashReport {
        CrashReport {
            bug_info: BugInfo::Timeout(1000.0),
            base64: false,
            input: "test".to_string(),
            execution_time: 0.0,
            oracle: OracleType::Timeout,
            minimization: Minimization {
                execution_time: 0.0,
                nb_steps: 0,
                unminimized_size: 0,
            },
        }
    }

    #[test]
    fn test_new() -> Result<()> {
        let (results, temp) = create_new()?;

        assert_eq!(results.crashes.len(), 0);
        assert_eq!(results.saved, 0);
        assert_eq!(results.output_directory, temp.path().join("results"));
        Ok(())
    }

    #[test]
    fn test_add_crash() -> Result<()> {
        let (mut results, _) = create_new()?;

        results.add_crash(mock_crash());

        results.flush()?;

        assert_eq!(results.crashes.len(), 1);
        assert_eq!(results.saved, 1);
        assert!(results.contains(&BugInfo::ReturnCode(1)));
        assert!(fs::exists(
            results.output_directory.join("crashes/0000.json")
        )?);

        Ok(())
    }

    #[test]
    fn test_add_hang() -> Result<()> {
        let (mut results, _) = create_new()?;

        results.add_crash(mock_hang());

        results.flush()?;

        assert_eq!(results.crashes.len(), 1);
        assert_eq!(results.saved, 1);
        assert!(results.contains(&BugInfo::Timeout(1000.0)));
        assert!(fs::exists(
            results.output_directory.join("hangs/0000.json")
        )?);

        Ok(())
    }

    #[test]
    fn test_load_from_existing() -> Result<()> {
        let (mut results, temp) = create_new()?;

        results.add_crash(mock_crash());
        results.add_crash(mock_hang());
        results.flush()?;
        drop(results);
        let results = Results::new_from_directory(temp.path().join("results"))?;

        assert_eq!(results.crashes.len(), 2);
        assert_eq!(results.saved, 2);
        assert_eq!(results.output_directory, temp.path().join("results"));
        assert!(results.contains(&BugInfo::ReturnCode(1)));
        assert!(results.contains(&BugInfo::Timeout(1000.0)));

        Ok(())
    }
}
