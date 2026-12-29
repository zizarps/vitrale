use std::time::Duration;

use optimizer_shared::{Reading, UnavailableReason};

/// Converts a byte delta into bytes per second.
///
/// `elapsed` is `None` on the first sample, when there is nothing to compare with.
pub(crate) fn per_second(bytes: u64, elapsed: Option<Duration>) -> Reading<u64> {
    match elapsed {
        Some(elapsed) if !elapsed.is_zero() => {
            Reading::available((bytes as f64 / elapsed.as_secs_f64()).round() as u64)
        }
        _ => Reading::unavailable(UnavailableReason::NotYetSampled),
    }
}

/// Limits a percentage to 0..=100, because counters can overshoot slightly.
pub(crate) const fn percent(value: f32) -> f32 {
    value.clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_real_elapsed_time() {
        assert_eq!(
            per_second(3_000, Some(Duration::from_millis(1_500))),
            Reading::available(2_000)
        );
    }

    #[test]
    fn first_sample_is_not_a_zero_rate() {
        assert_eq!(
            per_second(0, None).reason(),
            Some(UnavailableReason::NotYetSampled)
        );
        assert_eq!(
            per_second(10, Some(Duration::ZERO)).reason(),
            Some(UnavailableReason::NotYetSampled)
        );
    }
}
