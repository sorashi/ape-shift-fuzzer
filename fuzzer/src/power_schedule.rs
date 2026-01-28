use crate::gcov::model::GcovReport;
use crate::greybox_fuzzer::Candidate;
use gxhash::HashMap;
use rand::seq::SliceRandom;

fn get_simple_energy(candidate: &Candidate) -> f64 {
    candidate.execution_time * candidate.size() as f64 * candidate.times_selected as f64
        / candidate.times_increased_coverage as f64
}

pub fn choose_candidate_simple(candidates: &mut [Candidate]) -> Option<&mut Candidate> {
    candidates.sort_by(|c1, c2| {
        let energy1 = get_simple_energy(c1);
        let energy2 = get_simple_energy(c2);
        energy1.total_cmp(&energy2)
    });
    let size = candidates.len();
    let favorite_size = size / 10;
    let mut rng = rand::thread_rng();
    let enumeration = candidates.iter().enumerate().collect::<Vec<_>>();
    let index = enumeration
        .choose_weighted(&mut rng, |(i, _)| {
            if *i < favorite_size {
                0.5 / favorite_size as f64
            } else {
                0.5 / (size - favorite_size) as f64
            }
        })
        .ok()
        .map(|(i, _)| *i);
    index.map(|i| &mut candidates[i])
}

pub fn choose_candidate_boosted<'a>(
    candidates: &'a mut [Candidate],
    hit_map: &HashMap<GcovReport, usize>,
) -> Option<&'a mut Candidate> {
    candidates
        .choose_weighted_mut(&mut rand::thread_rng(), |c| {
            let hit = hit_map.get(&c.coverage).unwrap_or(&0);
            1. / hit.pow(5) as f64
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gcov::model::GcovReport;
    use crate::greybox_fuzzer::Candidate;
    use crate::input_generation::Input;

    fn get_coverage() -> GcovReport {
        GcovReport {
            format_version: "1".to_string(),
            files: vec![],
            current_working_directory: "".to_string(),
            data_file: "".to_string(),
            gcc_version: "".to_string(),
        }
    }
    #[test]
    fn test_get_simple_energy() {
        let coverage = get_coverage();
        let candidate = Candidate {
            execution_time: 10.0,
            times_selected: 2,
            times_increased_coverage: 1,
            coverage,
            input: Input::Bytes(vec![1, 2, 3]),
        };
        assert_eq!(get_simple_energy(&candidate), 60.0);
    }

    #[test]
    fn test_get_simple_energy_zero() {
        let coverage = get_coverage();
        let candidate = Candidate {
            execution_time: 10.0,
            times_selected: 2,
            times_increased_coverage: 0,
            coverage,
            input: Input::Bytes(vec![1, 2, 3]),
        };
        assert_eq!(get_simple_energy(&candidate), f64::INFINITY);
    }

    #[test]
    fn test_choose_candidate_simple() {
        let mut candidates = make_candidates();
        let candidate = choose_candidate_simple(&mut candidates);
        assert!(candidate.is_some());
    }

    #[test]
    fn test_choose_candidate_boosted() {
        let mut candidates = make_candidates();
        let mut hit_map = HashMap::default();
        hit_map.insert(get_coverage(), 1);
        let candidate = choose_candidate_boosted(&mut candidates, &hit_map);
        assert!(candidate.is_some());
    }

    fn make_candidates() -> Vec<Candidate> {
        let candidates = vec![
            Candidate {
                execution_time: 10.0,
                times_selected: 2,
                times_increased_coverage: 1,
                coverage: get_coverage(),
                input: Input::Bytes(vec![1, 2, 3]),
            },
            Candidate {
                execution_time: 5.0,
                times_selected: 1,
                times_increased_coverage: 1,
                coverage: get_coverage(),
                input: Input::Bytes(vec![1, 2, 3]),
            },
            Candidate {
                execution_time: 5.0,
                times_selected: 1,
                times_increased_coverage: 1,
                coverage: get_coverage(),
                input: Input::Bytes(vec![1, 2, 3]),
            },
        ];
        candidates
    }
}
