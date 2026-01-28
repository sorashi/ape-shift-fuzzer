use crate::crash::BugInfo;
use crate::input_generation::Input;
use crate::minimization::BugInfoWithInput;
use crate::oracle::{judge, Judgement};
use crate::InputWay;
use std::io::Write;
use std::path::{Path, PathBuf};
use subprocess::Redirection;

pub struct Runner {
    pub(crate) binary: PathBuf,
    input_way: InputWay,
}

impl Runner {
    pub fn new(binary: impl AsRef<Path>, input_way: InputWay) -> Self {
        Runner {
            binary: binary.as_ref().to_owned(),
            input_way,
        }
    }

    /// Runs the program once with a specific input and returns a judgement by the oracle.
    pub fn run_once_with_input(&self, input: &Input) -> color_eyre::Result<Judgement> {
        let mut command = subprocess::Exec::cmd(&self.binary)
            .stdout(Redirection::Pipe)
            .stderr(Redirection::Pipe);
        match &self.input_way {
            InputWay::Stdin => {
                command = command.stdin(Redirection::Pipe);
                judge(command.popen()?, Some(input.as_ref().to_vec()))
            }
            InputWay::File(p) => {
                let mut f = std::fs::File::create(p)?;
                f.write_all(input.as_ref())?;
                command = command.arg(p);
                judge(command.popen()?, None)
            }
        }
    }

    /// Tries an input and returns whether the same bug was detected together with the elapsed time.
    /// If it's a new bug, it's added to the others_found vector.
    pub fn try_input(
        &mut self,
        input: &Input,
        bug: &BugInfo,
        others_found: &mut Vec<BugInfoWithInput>,
    ) -> color_eyre::Result<(bool, f64)> {
        let start = std::time::Instant::now();
        let judgement = self.run_once_with_input(input)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.;
        match judgement {
            Judgement::Ok => {}
            Judgement::Bug(b) => {
                if bug.equivalent(&b) {
                    return Ok((true, elapsed));
                }
                others_found.push(BugInfoWithInput {
                    bug: b,
                    input: input.clone(),
                });
            }
        }
        Ok((false, elapsed))
    }
}
