use std::cmp::Ordering;

pub fn max_f64_total_cmp(first: f64, second: f64) -> f64 {
    match first.total_cmp(&second) {
        Ordering::Less => second,
        Ordering::Equal | Ordering::Greater => first,
    }
}

#[cfg(test)]
mod tests {
    use quickcheck::quickcheck;
    use std::cmp::Ordering;

    #[test]
    fn test_max_f64_total_cmp() {
        assert_eq!(super::max_f64_total_cmp(1.0, 2.0), 2.0);
        assert_eq!(super::max_f64_total_cmp(2.0, 1.0), 2.0);
        assert_eq!(super::max_f64_total_cmp(1.0, 1.0), 1.0);
        assert_eq!(super::max_f64_total_cmp(-1.0, 1.0), 1.0);
        assert_eq!(super::max_f64_total_cmp(f64::NEG_INFINITY, -5.), -5.);
        assert!(super::max_f64_total_cmp(f64::NEG_INFINITY, f64::NAN).is_nan());
    }

    quickcheck! {
        fn test_max_f64_total_cmp_reflexivity(first: f64) -> bool {
            let max = super::max_f64_total_cmp(first, first);
            max.total_cmp(&first) == Ordering::Equal
        }
    }
}
