use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Utc};

use crate::errors::DataFormatError;

/// Injectable time source so services and tests share deterministic behaviour.
pub trait Clock: Send + Sync {
    fn now_utc(&self) -> DateTime<Utc>;

    fn now_ms(&self) -> i64 {
        datetime_to_millis(self.now_utc())
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// A clock whose value only changes when a test explicitly advances it.
#[derive(Debug)]
pub struct FixedClock {
    millis: AtomicI64,
}

impl FixedClock {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self {
            millis: AtomicI64::new(datetime_to_millis(now)),
        }
    }

    pub fn from_millis(millis: i64) -> Self {
        Self {
            millis: AtomicI64::new(millis),
        }
    }

    pub fn set_utc(&self, now: DateTime<Utc>) {
        self.millis.store(datetime_to_millis(now), Ordering::SeqCst);
    }

    pub fn set_millis(&self, millis: i64) {
        self.millis.store(millis, Ordering::SeqCst);
    }

    pub fn advance_millis(&self, delta: i64) {
        self.millis.fetch_add(delta, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        let millis = self.millis.load(Ordering::SeqCst);
        millis_to_utc(millis).unwrap_or_else(|_| {
            tracing::error!("fixed clock holds an out-of-range timestamp");
            DateTime::UNIX_EPOCH
        })
    }
}

pub fn datetime_to_millis(value: DateTime<Utc>) -> i64 {
    value.timestamp_millis()
}

pub fn millis_to_utc(millis: i64) -> Result<DateTime<Utc>, DataFormatError> {
    DateTime::from_timestamp_millis(millis).ok_or_else(|| DataFormatError::MalformedRecord {
        message: "timestamp is outside the supported range".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn fixed_clock_is_deterministic_and_advances() {
        let clock = FixedClock::from_millis(1_000);
        assert_eq!(clock.now_ms(), 1_000);
        clock.advance_millis(500);
        assert_eq!(clock.now_ms(), 1_500);
        clock.set_millis(42);
        assert_eq!(clock.now_ms(), 42);
    }

    #[test]
    fn millisecond_round_trip_preserves_instant() {
        let instant = Utc.timestamp_millis_opt(1_767_225_600_123).unwrap();
        let millis = datetime_to_millis(instant);
        assert_eq!(millis_to_utc(millis).expect("valid timestamp"), instant);
    }

    #[test]
    fn out_of_range_timestamp_is_a_data_error() {
        assert!(millis_to_utc(i64::MAX).is_err());
    }
}
