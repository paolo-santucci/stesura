//! Percentile summary of input-to-render latency samples.

/// Summary in milliseconds; `samples` counts the samples that were used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
    pub samples: usize,
}

/// Nearest-rank p50, p95 and max of microsecond samples.
///
/// Negative samples (a clock that went backwards) are ignored. Returns `None`
/// when no valid sample remains, so an empty run can never read as a pass.
/// Input order does not matter. The rank is computed with integers to avoid
/// floating-point rounding at exact boundaries.
pub fn summarise(samples_us: &[i64]) -> Option<Summary> {
    let mut sorted: Vec<i64> = samples_us.iter().copied().filter(|&us| us >= 0).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_unstable();
    let count = sorted.len();
    let at_percent =
        |percent: usize| sorted[(count * percent).div_ceil(100).max(1) - 1] as f64 / 1000.0;
    Some(Summary {
        p50_ms: at_percent(50),
        p95_ms: at_percent(95),
        max_ms: sorted[count - 1] as f64 / 1000.0,
        samples: count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_to_hundred_ms_gives_p50_50_p95_95_max_100() {
        let samples: Vec<i64> = (1..=100).map(|ms| ms * 1000).collect();
        let s = summarise(&samples).unwrap();
        assert_eq!(
            (s.p50_ms, s.p95_ms, s.max_ms, s.samples),
            (50.0, 95.0, 100.0, 100)
        );
    }

    #[test]
    fn single_sample_gives_equal_percentiles() {
        let s = summarise(&[12_500]).unwrap();
        assert_eq!(
            (s.p50_ms, s.p95_ms, s.max_ms, s.samples),
            (12.5, 12.5, 12.5, 1)
        );
    }

    #[test]
    fn empty_input_is_none() {
        assert!(summarise(&[]).is_none());
    }

    #[test]
    fn unsorted_input_matches_sorted_input() {
        let sorted: Vec<i64> = (1..=100).map(|ms| ms * 1000).collect();
        let mut shuffled = sorted.clone();
        shuffled.reverse();
        shuffled.swap(3, 77);
        assert_eq!(summarise(&sorted), summarise(&shuffled));
    }

    #[test]
    fn negative_samples_are_ignored_and_all_negative_is_none() {
        let s = summarise(&[-5, 2_000, 4_000]).unwrap();
        assert_eq!(s.samples, 2);
        assert_eq!(s.max_ms, 4.0);
        assert!(summarise(&[-1, -2]).is_none());
    }
}
