use crate::crash::{BugInfo, Minimization};
use crate::input_generation::Input;
use crate::runner::Runner;
use crate::statistics::Statistics;
use color_eyre::Result;
use log::debug;
use std::cmp::min;

pub struct BugInfoWithInput {
    pub bug: BugInfo,
    pub input: Input,
}

pub struct MinimizationReport {
    pub minimized_input: Input,
    pub minimization_progress: Minimization,
    pub others_found: Vec<BugInfoWithInput>,
    pub execution_time_with_minimized: f64,
}

pub fn minimize(
    runner: &mut Runner,
    initial: &Input,
    bug: &BugInfo,
    statistics: &mut Statistics,
) -> Result<MinimizationReport> {
    debug!("Started minimization from {}", initial.as_ref().len());
    let mut others_found = vec![];
    const PARTITIONS_INITIAL: usize = 2;
    let mut nb_steps = 0;
    let mut cfg = initial.clone();
    let mut partition_size = cfg.as_ref().len() / PARTITIONS_INITIAL;
    let start = std::time::Instant::now();
    let mut last_elapsed = 0.;
    'outer: while let Some(partitions) = partition(&cfg, partition_size) {
        if partition_size >= cfg.as_ref().len() {
            partition_size = cfg.as_ref().len() / PARTITIONS_INITIAL;
            continue;
        }
        nb_steps += 1;
        for partition in &partitions {
            let (failure, elapsed) = runner.try_input(&partition.into(), bug, &mut others_found)?;
            if failure {
                statistics.minimization_before += 1;
                last_elapsed = elapsed;
                cfg = partition.into();
                continue 'outer;
            }
        }
        for partition in partitions {
            let complement = partition.complement();
            let (failure, elapsed) = runner.try_input(&complement, bug, &mut others_found)?;
            if failure {
                statistics.minimization_before += 1;
                last_elapsed = elapsed;
                cfg = complement;
                continue 'outer;
            }
        }
        partition_size /= 2;
    }
    debug!("Returning {}", cfg.to_string().0);
    Ok(MinimizationReport {
        others_found,
        minimization_progress: Minimization {
            unminimized_size: initial.as_ref().len() as u64,
            nb_steps,
            execution_time: start.elapsed().as_secs_f64() * 1000.,
        },
        minimized_input: cfg,
        execution_time_with_minimized: last_elapsed,
    })
}

struct Partition<'a> {
    original: &'a Input,
    from: usize,
    to: usize,
}

impl<'a> Partition<'a> {
    fn new(original: &'a Input, from: usize, to: usize) -> Self {
        Self { original, from, to }
    }
    fn complement(&self) -> Input {
        let bytes = self.original.as_ref();
        let mut complement = Vec::with_capacity(bytes.len() - (self.to - self.from));
        complement.extend_from_slice(&bytes[..self.from]);
        complement.extend_from_slice(&bytes[self.to..]);
        self.original.new_same_type_from_bytes(complement)
    }
}

impl<'a> From<&Partition<'a>> for Input {
    fn from(p: &Partition<'a>) -> Self {
        p.original
            .new_same_type_from_bytes(&p.original.as_ref()[p.from..p.to])
    }
}

/// Partitions the input into partitions of size `partition_size`.
/// There may be one additional partition that is smaller than `partition_size`.
/// Returns None if we can't partition anymore (partition_size == 0).
fn partition(input: &Input, partition_size: usize) -> Option<Vec<Partition>> {
    let size = input.as_ref().len();
    if partition_size == 0 {
        return None;
    }
    let mut result = vec![];
    let mut i = 0;
    while i < size {
        let from = i;
        let to = min(i + partition_size, size);
        result.push(Partition::new(input, from, to));
        i = to;
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::ffi::CString;

    #[test]
    fn test_partition() {
        let input = Input::Bytes(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        let partitions = partition(&input, 2).unwrap();
        assert_eq!(partitions.len(), 5);
        assert_eq!(partitions[0].from, 0);
        assert_eq!(partitions[0].to, 2);
        assert_eq!(partitions[1].from, 2);
        assert_eq!(partitions[1].to, 4);
        assert_eq!(partitions[2].from, 4);
        assert_eq!(partitions[2].to, 6);
        assert_eq!(partitions[3].from, 6);
        assert_eq!(partitions[3].to, 8);
        assert_eq!(partitions[4].from, 8);
        assert_eq!(partitions[4].to, 10);
    }

    #[test]
    fn test_partition_into_input() {
        let input = Input::String(CString::new("hello").unwrap());
        let partition = Partition::new(&input, 2, 4);

        let new: Input = (&partition).into();

        assert_eq!(new.as_ref(), b"ll");
    }

    #[test]
    fn test_partition_complement() {
        let input = Input::String(CString::new("hello").unwrap());
        let partition = Partition::new(&input, 2, 4);

        let complement = partition.complement();
        assert_eq!(complement.as_ref(), b"heo");
    }
    #[test]
    fn test_partition_whole() {
        let input = Input::String(CString::new("hello").unwrap());
        let result = partition(&input, 5).unwrap();
        assert_eq!(result.len(), 1);
        assert!(result[0].from == 0 && result[0].to == 5);
    }

    #[test]
    fn test_partition_too_long() {
        let input = Input::String(CString::new("hello").unwrap());
        let result = partition(&input, 6).unwrap();
        assert_eq!(result.len(), 1);
        assert!(result[0].from == 0 && result[0].to == 5);
    }

    #[test]
    fn test_partition_empty_complement() {
        let input = Input::String(CString::new("hello").unwrap());
        let result = partition(&input, 6).unwrap();
        assert_eq!(result.len(), 1);
        assert!(result[0].from == 0 && result[0].to == 5);
        let complement = result[0].complement();
        assert_eq!(complement.as_ref(), b"");
    }
}
