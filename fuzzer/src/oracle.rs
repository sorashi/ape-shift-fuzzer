use crate::crash::{AsanInfo, AsanKindMoreSpecific, BugInfo};
use color_eyre::Result;
use lazy_regex::{lazy_regex, Lazy};
use log::{debug, warn};
use regex::Regex;
use std::fmt::{Debug, Display, Formatter};
use std::path::Path;
use std::time::Duration;
use subprocess::{ExitStatus, Popen};

#[derive(Debug)]
pub enum Judgement {
    Ok,
    Bug(BugInfo),
}

impl Judgement {
    pub fn is_bug(&self) -> bool {
        matches!(self, Judgement::Bug(_))
    }
}
static ASAN_REGEX: Lazy<Regex> =
    lazy_regex!(r"#\d+.*?in (?P<function>[^ ]+) (?P<file>.*?):(?P<line>\d+)");

#[derive(Debug)]
pub struct InterruptedError {
    signal: i32,
}

impl Display for InterruptedError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "Interrupted by signal ")?;
        match self.signal {
            signal_hook::consts::SIGINT => write!(f, "SIGINT"),
            signal_hook::consts::SIGTERM => write!(f, "SIGTERM"),
            _ => write!(f, "{}", self.signal),
        }?;
        write!(f, ".")
    }
}
impl std::error::Error for InterruptedError {}

const ASAN_MARKER: &str = "=================================================================";

fn judge_from_stderr(stderr: &str, exit_status: subprocess::ExitStatus) -> Result<Judgement> {
    let exit_code = match exit_status {
        ExitStatus::Exited(c) => c as i64,
        ExitStatus::Signaled(s) => {
            warn!("Subprocess signaled with {}", s);
            1
        }
        ExitStatus::Other(c) => {
            warn!("Subprocess exited with unknown status {}", c);
            c as i64
        }
        ExitStatus::Undetermined => {
            warn!("Subprocess exited with undetermined status");
            1
        }
    };
    if stderr.is_empty() || !stderr.contains(ASAN_MARKER) {
        return Ok(Judgement::Bug(BugInfo::ReturnCode(exit_code)));
    }
    let kind = decide_asan_kind(stderr);
    if kind == AsanKindMoreSpecific::Leak {
        // Special case, because the grader considers a leak to be a return code crash instead of an ASAN heap bug.
        return Ok(Judgement::Bug(BugInfo::ReturnCode(exit_code)));
    };
    if kind == AsanKindMoreSpecific::SegmentationFault {
        // Same story
        return Ok(Judgement::Bug(BugInfo::ReturnCode(exit_code)));
    };
    let captures = ASAN_REGEX.captures_iter(stderr).find(|c| {
        // this ignores the sanitizer files
        let m = c.name("file");
        match m {
            None => false,
            Some(file) => !file.as_str().contains("libsanitizer"),
        }
    });
    match captures {
        None => Ok(Judgement::Bug(BugInfo::ReturnCode(exit_code))),
        Some(c) => Ok(Judgement::Bug(BugInfo::Asan(AsanInfo {
            file: Path::new(c.name("file").unwrap().as_str())
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_string(),
            line: c.name("line").unwrap().as_str().parse()?,
            kind: kind.to_less_specific(),
            specific: kind,
        }))),
    }
}

fn decide_asan_kind(stderr: &str) -> AsanKindMoreSpecific {
    if stderr.contains("heap-buffer-overflow") {
        AsanKindMoreSpecific::HeapBufferOverflow
    } else if stderr.contains("allocation-size-too-big") {
        AsanKindMoreSpecific::AllocationSizeTooBig
    } else if stderr.contains("stack-buffer-overflow") {
        AsanKindMoreSpecific::StackBufferOverflow
    } else if stderr.contains("LeakSanitizer") {
        AsanKindMoreSpecific::Leak
    } else if stderr.contains("global-buffer-overflow") {
        AsanKindMoreSpecific::GlobalBufferOverflow
    } else if stderr.contains("AddressSanitizer: SEGV") {
        AsanKindMoreSpecific::SegmentationFault
    } else {
        warn!("Unknown ASAN kind {}", stderr);
        AsanKindMoreSpecific::Other
    }
}

pub fn judge(mut child: Popen, input: Option<Vec<u8>>) -> Result<Judgement> {
    // todo: adjust timeout
    const TIMEOUT: u64 = 100;
    let mut communication = child
        .communicate_start(input)
        .limit_time(Duration::from_millis(TIMEOUT));
    let result = communication.read_string();
    let stderr = match result {
        Ok((_, stderr)) => stderr,
        Err(e) => {
            if e.kind() == std::io::ErrorKind::TimedOut {
                return Ok(Judgement::Bug(BugInfo::Timeout(TIMEOUT as f64)));
            }
            if e.kind() == std::io::ErrorKind::Interrupted {
                // user-interrupted
                return Ok(Judgement::Ok);
            }
            let (_, stderr) = e.capture;
            stderr.map(|s| String::from_utf8_lossy(&s).to_string())
        }
    };
    let result = child.wait_timeout(Duration::from_millis(TIMEOUT))?;
    match result {
        None => {
            debug!("Judgement timeout");
            Ok(Judgement::Bug(BugInfo::Timeout(TIMEOUT as f64)))
        }
        Some(status) => {
            if status.success() {
                Ok(Judgement::Ok)
            } else {
                Ok(judge_from_stderr(&stderr.unwrap_or(String::new()), status)?)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crash::AsanKind;
    use crate::oracle::decide_asan_kind;

    #[test]
    fn test_asan_kind() {
        let stderr = include_str!("../tests/resources/asan-heap.txt");
        let kind = decide_asan_kind(stderr);
        assert_eq!(kind, AsanKindMoreSpecific::HeapBufferOverflow);
        assert_eq!(kind.to_less_specific(), AsanKind::Heap);
    }

    #[test]
    fn test_judgement_from_stderr() {
        let stderr = include_str!("../tests/resources/asan-heap.txt");
        let judgement = judge_from_stderr(stderr, ExitStatus::Exited(1)).unwrap();
        match judgement {
            Judgement::Bug(BugInfo::Asan(asan)) => {
                assert_eq!(asan.file, "main.c");
                assert_eq!(asan.line, 30);
                assert_eq!(asan.kind, AsanKind::Heap);
            }
            _ => panic!("Expected ASAN bug"),
        }
    }
}
