use chrono::{DateTime, Datelike, NaiveDate, TimeZone};

use crate::errors::{AppError, ValidationError};

pub const GRID_COLUMNS: usize = 53;
pub const GRID_ROWS: usize = 7;
pub const GRID_CELL_COUNT: usize = GRID_COLUMNS * GRID_ROWS; // 371

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayState {
    Elapsed,
    Today,
    Remaining,
    Blank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayCell {
    pub date: Option<NaiveDate>,
    pub state: DayState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YearPhase {
    Completed,
    Current,
    Upcoming,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearSnapshot {
    pub year: i32,
    /// 371 cells ordered as `col * 7 + row` (53 week columns, 7 weekday rows Mon..Sun).
    pub cells: Vec<DayCell>,
    pub days_elapsed: u32,
    pub days_remaining_after_today: u32,
    pub total_hours_remaining: i64,
    pub hours_remaining_after_days: u8,
    pub percent_elapsed: f64,
    pub phase: YearPhase,
}

impl YearSnapshot {
    pub fn cell_at(&self, col: usize, row: usize) -> DayCell {
        self.cells
            .get(col * GRID_ROWS + row)
            .copied()
            .unwrap_or(DayCell {
                date: None,
                state: DayState::Blank,
            })
    }
}

pub fn build_year_grid(year: i32, today: NaiveDate) -> Result<Vec<DayCell>, AppError> {
    let jan_1 = NaiveDate::from_ymd_opt(year, 1, 1).ok_or(ValidationError::OutOfRange {
        field: "year",
        min: -262_143,
        max: 262_142,
        actual: i64::from(year),
    })?;
    let next_jan_1 =
        NaiveDate::from_ymd_opt(year + 1, 1, 1).ok_or(ValidationError::OutOfRange {
            field: "year",
            min: -262_143,
            max: 262_141,
            actual: i64::from(year),
        })?;

    let leading_blanks = usize::try_from(jan_1.weekday().num_days_from_monday()).unwrap_or(0);
    let total_days = usize::try_from((next_jan_1 - jan_1).num_days()).unwrap_or(365);

    let mut cells = Vec::with_capacity(GRID_CELL_COUNT);
    for _ in 0..leading_blanks {
        cells.push(DayCell {
            date: None,
            state: DayState::Blank,
        });
    }

    for offset in 0..total_days {
        let date = jan_1 + chrono::Duration::days(i64::try_from(offset).unwrap_or(0));
        let state = if date < today {
            DayState::Elapsed
        } else if date == today {
            DayState::Today
        } else {
            DayState::Remaining
        };
        cells.push(DayCell {
            date: Some(date),
            state,
        });
    }

    while cells.len() < GRID_CELL_COUNT {
        cells.push(DayCell {
            date: None,
            state: DayState::Blank,
        });
    }

    Ok(cells)
}

pub fn year_start_in_tz<Tz: TimeZone>(year: i32, tz: &Tz) -> Result<DateTime<Tz>, AppError> {
    let jan_1 = NaiveDate::from_ymd_opt(year, 1, 1).ok_or(ValidationError::OutOfRange {
        field: "year",
        min: -262_143,
        max: 262_142,
        actual: i64::from(year),
    })?;
    let midnight = jan_1
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::Internal("midnight construction failed".to_owned()))?;
    tz.from_local_datetime(&midnight)
        .earliest()
        .ok_or_else(|| AppError::Internal("could not resolve local year boundary".to_owned()))
}

pub fn build_year_snapshot<Tz: TimeZone>(
    selected_year: i32,
    now_in_tz: DateTime<Tz>,
) -> Result<YearSnapshot, AppError> {
    let today = now_in_tz.date_naive();
    let cells = build_year_grid(selected_year, today)?;

    let start = year_start_in_tz(selected_year, &now_in_tz.timezone())?;
    let next_start = year_start_in_tz(selected_year + 1, &now_in_tz.timezone())?;

    let days_in_year =
        u32::try_from(cells.iter().filter(|c| c.date.is_some()).count()).unwrap_or(365);

    if selected_year < today.year() {
        return Ok(YearSnapshot {
            year: selected_year,
            cells,
            days_elapsed: days_in_year,
            days_remaining_after_today: 0,
            total_hours_remaining: 0,
            hours_remaining_after_days: 0,
            percent_elapsed: 100.0,
            phase: YearPhase::Completed,
        });
    }

    if selected_year > today.year() {
        let hours_until_start = (start.timestamp() - now_in_tz.timestamp()).max(0) / 3600;
        let days_until_start = u32::try_from(hours_until_start / 24).unwrap_or(u32::MAX);
        let rem_hours = u8::try_from(hours_until_start % 24).unwrap_or(0);
        return Ok(YearSnapshot {
            year: selected_year,
            cells,
            days_elapsed: 0,
            days_remaining_after_today: days_in_year,
            total_hours_remaining: hours_until_start,
            hours_remaining_after_days: rem_hours
                .max(u8::from(days_until_start == 0 && hours_until_start > 0)),
            percent_elapsed: 0.0,
            phase: YearPhase::Upcoming,
        });
    }

    let days_elapsed = u32::try_from(
        cells
            .iter()
            .filter(|c| c.state == DayState::Elapsed)
            .count(),
    )
    .unwrap_or(0);
    let days_remaining_after_today = u32::try_from(
        cells
            .iter()
            .filter(|c| c.state == DayState::Remaining)
            .count(),
    )
    .unwrap_or(0);

    let total_year_secs = (next_start.timestamp() - start.timestamp()).max(1) as f64;
    let elapsed_secs = (now_in_tz.timestamp() - start.timestamp()).max(0) as f64;
    let percent_elapsed = ((elapsed_secs / total_year_secs) * 100.0).clamp(0.0, 100.0);

    let remaining_secs = (next_start.timestamp() - now_in_tz.timestamp()).max(0);
    let total_hours_remaining = remaining_secs / 3600;
    let hours_remaining_after_days = u8::try_from((total_hours_remaining % 24).max(0)).unwrap_or(0);

    Ok(YearSnapshot {
        year: selected_year,
        cells,
        days_elapsed,
        days_remaining_after_today,
        total_hours_remaining,
        hours_remaining_after_days,
        percent_elapsed,
        phase: YearPhase::Current,
    })
}

pub fn format_remaining_time(snapshot: &YearSnapshot) -> String {
    match snapshot.phase {
        YearPhase::Completed => "Year completed".to_owned(),
        YearPhase::Upcoming => {
            let days = snapshot.total_hours_remaining / 24;
            let hours = snapshot.total_hours_remaining % 24;
            format!("Begins in {days} days · {hours} hours")
        }
        YearPhase::Current => {
            let days = snapshot.total_hours_remaining / 24;
            let hours = snapshot.hours_remaining_after_days;
            format!(
                "{days} days · {hours} hours ({} total hours)",
                snapshot.total_hours_remaining
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn common_and_leap_year_grids_have_exact_cell_counts() {
        let common_today = NaiveDate::from_ymd_opt(2025, 6, 15).expect("date");
        let common = build_year_grid(2025, common_today).expect("2025");
        assert_eq!(common.len(), GRID_CELL_COUNT);
        assert_eq!(common.iter().filter(|c| c.date.is_some()).count(), 365);

        let leap_today = NaiveDate::from_ymd_opt(2024, 2, 29).expect("date");
        let leap = build_year_grid(2024, leap_today).expect("2024");
        assert_eq!(leap.len(), GRID_CELL_COUNT);
        assert_eq!(leap.iter().filter(|c| c.date.is_some()).count(), 366);
        assert_eq!(
            leap.iter().filter(|c| c.state == DayState::Today).count(),
            1
        );
    }

    #[test]
    fn jan_1_and_dec_31_and_past_future_years_behave_correctly() {
        let jan_1 = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let snap_jan1 = build_year_snapshot(2026, jan_1).expect("jan1");
        assert_eq!(snap_jan1.phase, YearPhase::Current);
        assert_eq!(snap_jan1.days_elapsed, 0);
        assert_eq!(snap_jan1.days_remaining_after_today, 364);
        assert_eq!(snap_jan1.total_hours_remaining, 365 * 24);

        let dec_31 = Utc.with_ymd_and_hms(2026, 12, 31, 18, 0, 0).unwrap();
        let snap_dec31 = build_year_snapshot(2026, dec_31).expect("dec31");
        assert_eq!(snap_dec31.days_elapsed, 364);
        assert_eq!(snap_dec31.days_remaining_after_today, 0);
        assert_eq!(snap_dec31.total_hours_remaining, 6);

        let past = build_year_snapshot(2025, jan_1).expect("past");
        assert_eq!(past.phase, YearPhase::Completed);
        assert_eq!(past.percent_elapsed, 100.0);
        assert_eq!(format_remaining_time(&past), "Year completed");

        let future = build_year_snapshot(2027, jan_1).expect("future");
        assert_eq!(future.phase, YearPhase::Upcoming);
        assert_eq!(future.percent_elapsed, 0.0);
        assert!(format_remaining_time(&future).starts_with("Begins in "));
    }
}
