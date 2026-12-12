//! The interval and the counter of a task in its unit, and what one run of a job adds to them
//! (`specs/zxzg-machine-maintenance` MM8, MM13, MM14).

use super::unit::{CutMm, DayCount, MetreCount, Now, ServiceUnit, days_since};
use super::{RunSeconds, ServiceError, ServiceInterval};

/// The cut length a run brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutRun {
    /// Nothing is known of it (no job meter): Cut metres tasks stay as they are.
    Unread,
    /// The job's dialect could not be read: every Cut metres task says so.
    NotMeasured,
    /// The length cut with the blade or pen down.
    Measured(CutMm),
}

/// What one stretch of a job adds to the counters: each unit takes its own part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunMeasure {
    /// Seconds the job ran (Job hours).
    pub job_s: u64,
    /// Seconds the spindle turned while it ran (Spindle hours).
    pub spindle_s: u64,
    /// The length it cut (Cut metres).
    pub cut: CutRun,
}

impl RunMeasure {
    /// `seconds` of job time and nothing else.
    #[must_use]
    pub fn job(seconds: u64) -> Self {
        Self {
            job_s: seconds,
            spindle_s: 0,
            cut: CutRun::Unread,
        }
    }

    /// Whether it changes no counter and no flag.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.job_s == 0 && self.spindle_s == 0 && self.cut == CutRun::Unread
    }
}

/// The interval and the counter of a task, in its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// Job hours: counted seconds of job time.
    JobHours {
        /// After how much job time the task is due.
        interval: ServiceInterval,
        /// The job time since the last reset.
        counted: RunSeconds,
    },
    /// Spindle hours: counted seconds the spindle turned in a running job.
    SpindleHours {
        /// After how much spindle time the task is due.
        interval: ServiceInterval,
        /// The spindle time since the last reset.
        counted: RunSeconds,
    },
    /// Days: nothing is counted; the count is derived from `since_s` and the time now.
    Days {
        /// After how many days the task is due.
        interval: DayCount,
        /// When the count began, seconds since 1970-01-01 UTC.
        since_s: i64,
    },
    /// Cut metres: counted millimetres with the blade or pen down.
    CutMetres {
        /// After how many metres the task is due.
        interval: MetreCount,
        /// The length since the last reset.
        counted: CutMm,
        /// The last job on this connector could not be measured.
        unmeasured: bool,
    },
}

impl Measure {
    /// A fresh measure of `unit` with `interval` in the unit's step, counting from `now`.
    ///
    /// # Errors
    /// The unit's range error ([`ServiceError::Interval`], [`ServiceError::Days`],
    /// [`ServiceError::Metres`]); [`ServiceError::Unit`] for a unit this connector does not count.
    pub fn new(unit: ServiceUnit, interval: u32, now: &Now) -> Result<Self, ServiceError> {
        match unit {
            ServiceUnit::JobHours => Ok(Self::JobHours {
                interval: ServiceInterval::from_tenths(interval)?,
                counted: RunSeconds(0),
            }),
            ServiceUnit::SpindleHours => Ok(Self::SpindleHours {
                interval: ServiceInterval::from_tenths(interval)?,
                counted: RunSeconds(0),
            }),
            ServiceUnit::Days => Ok(Self::Days {
                interval: DayCount::new(interval)?,
                since_s: now.unix_s,
            }),
            ServiceUnit::CutMetres => Ok(Self::CutMetres {
                interval: MetreCount::new(interval)?,
                counted: CutMm(0),
                unmeasured: false,
            }),
            ServiceUnit::Unknown => Err(ServiceError::Unit),
        }
    }

    /// Its unit.
    #[must_use]
    pub fn unit(&self) -> ServiceUnit {
        match self {
            Self::JobHours { .. } => ServiceUnit::JobHours,
            Self::SpindleHours { .. } => ServiceUnit::SpindleHours,
            Self::Days { .. } => ServiceUnit::Days,
            Self::CutMetres { .. } => ServiceUnit::CutMetres,
        }
    }

    /// The interval in the unit's step: tenths of an hour, days, metres.
    #[must_use]
    pub fn interval(&self) -> u32 {
        match self {
            Self::JobHours { interval, .. } | Self::SpindleHours { interval, .. } => {
                interval.tenths()
            }
            Self::Days { interval, .. } => u32::from(interval.days()),
            Self::CutMetres { interval, .. } => interval.metres(),
        }
    }

    /// The counter in the unit's step: seconds, whole days, millimetres.
    #[must_use]
    pub fn counted(&self, now: &Now) -> u64 {
        match self {
            Self::JobHours { counted, .. } | Self::SpindleHours { counted, .. } => counted.0,
            Self::Days { since_s, .. } => days_since(*since_s, now),
            Self::CutMetres { counted, .. } => counted.0,
        }
    }

    /// The counter has reached the interval (integers only, so no tolerance).
    #[must_use]
    pub fn due(&self, now: &Now) -> bool {
        match self {
            Self::JobHours { interval, counted } | Self::SpindleHours { interval, counted } => {
                counted.0 >= interval.seconds()
            }
            Self::Days { interval, .. } => self.counted(now) >= u64::from(interval.days()),
            Self::CutMetres {
                interval, counted, ..
            } => counted.0 >= interval.millimetres(),
        }
    }

    /// The last job could not be measured in this unit (only a Cut metres task can say so).
    #[must_use]
    pub fn unmeasured(&self) -> bool {
        match self {
            Self::CutMetres { unmeasured, .. } => *unmeasured,
            Self::JobHours { .. } | Self::SpindleHours { .. } | Self::Days { .. } => false,
        }
    }

    /// A new interval of the same unit; the counter stays.
    pub(super) fn set_interval(&mut self, value: u32) -> Result<(), ServiceError> {
        match self {
            Self::JobHours { interval, .. } | Self::SpindleHours { interval, .. } => {
                *interval = ServiceInterval::from_tenths(value)?;
            }
            Self::Days { interval, .. } => *interval = DayCount::new(value)?,
            Self::CutMetres { interval, .. } => *interval = MetreCount::new(value)?,
        }
        Ok(())
    }

    /// The counter back to 0 from `now`.
    pub(super) fn reset(&mut self, now: &Now) {
        match self {
            Self::JobHours { counted, .. } | Self::SpindleHours { counted, .. } => {
                *counted = RunSeconds(0);
            }
            Self::Days { since_s, .. } => *since_s = now.unix_s,
            Self::CutMetres {
                counted,
                unmeasured,
                ..
            } => {
                *counted = CutMm(0);
                *unmeasured = false;
            }
        }
    }

    /// The part of `run` this unit counts; a Days task takes none.
    pub(super) fn add_run(&mut self, run: &RunMeasure) {
        match self {
            Self::JobHours { counted, .. } => {
                *counted = RunSeconds(counted.0.saturating_add(run.job_s));
            }
            Self::SpindleHours { counted, .. } => {
                *counted = RunSeconds(counted.0.saturating_add(run.spindle_s));
            }
            Self::Days { .. } => {}
            Self::CutMetres {
                counted,
                unmeasured,
                ..
            } => match run.cut {
                CutRun::Unread => {}
                CutRun::NotMeasured => *unmeasured = true,
                CutRun::Measured(mm) => {
                    *counted = CutMm(counted.0.saturating_add(mm.0));
                    *unmeasured = false;
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::unit::DAY_SECONDS;
    use super::*;

    fn at(unix_s: i64) -> Now {
        Now {
            unix_s,
            text: String::new(),
        }
    }

    fn run(job_s: u64, spindle_s: u64, cut: CutRun) -> RunMeasure {
        RunMeasure {
            job_s,
            spindle_s,
            cut,
        }
    }

    #[test]
    fn a_days_task_is_due_at_its_interval_and_counts_no_job_time() {
        let mut days = Measure::new(ServiceUnit::Days, 30, &at(0)).unwrap();
        days.add_run(&RunMeasure::job(1_000_000));
        assert_eq!(days.counted(&at(29 * DAY_SECONDS)), 29);
        assert!(!days.due(&at(30 * DAY_SECONDS - 1)));
        assert!(days.due(&at(30 * DAY_SECONDS)));
        assert_eq!(days.counted(&at(31 * DAY_SECONDS)), 31);
        days.reset(&at(31 * DAY_SECONDS));
        assert_eq!(days.counted(&at(31 * DAY_SECONDS)), 0);
        assert_eq!(
            Measure::new(ServiceUnit::Unknown, 1, &at(0)),
            Err(ServiceError::Unit)
        );
    }

    #[test]
    fn ac31_each_hour_unit_takes_only_its_own_seconds() {
        let now = at(0);
        let mut job = Measure::new(ServiceUnit::JobHours, 1, &now).unwrap();
        let mut spindle = Measure::new(ServiceUnit::SpindleHours, 1, &now).unwrap();
        let stretch = run(600, 360, CutRun::Measured(CutMm(5_000)));
        job.add_run(&stretch);
        spindle.add_run(&stretch);
        assert_eq!((job.counted(&now), spindle.counted(&now)), (600, 360));
        // 0.1 h is 360 s: the spindle task is due at exactly its interval.
        assert!(spindle.due(&now));
        assert_eq!(spindle.interval(), 1);
        assert_eq!(spindle.unit(), ServiceUnit::SpindleHours);
    }

    #[test]
    fn ac35_a_cut_metres_task_counts_millimetres_and_is_due_at_its_metres() {
        let now = at(0);
        let mut cut = Measure::new(ServiceUnit::CutMetres, 100, &now).unwrap();
        assert_eq!(
            Measure::new(ServiceUnit::CutMetres, 0, &now),
            Err(ServiceError::Metres)
        );
        cut.add_run(&run(9_999, 9_999, CutRun::Measured(CutMm(99_999))));
        assert!(!cut.due(&now));
        cut.add_run(&run(0, 0, CutRun::Measured(CutMm(1_200))));
        assert!(cut.due(&now), "101.2 of 100 m");
        assert_eq!((cut.counted(&now), cut.interval()), (101_199, 100));
        cut.set_interval(200).unwrap();
        assert!(!cut.due(&now));
        assert_eq!(cut.set_interval(0), Err(ServiceError::Metres));
    }

    #[test]
    fn ac34_a_job_that_cannot_be_read_marks_the_task_until_a_measured_one_or_mark_done() {
        let now = at(0);
        let mut cut = Measure::new(ServiceUnit::CutMetres, 1, &now).unwrap();
        cut.add_run(&run(60, 0, CutRun::NotMeasured));
        assert!(cut.unmeasured());
        assert_eq!(cut.counted(&now), 0, "the counter is unchanged");
        cut.add_run(&RunMeasure::job(60));
        assert!(cut.unmeasured(), "job time alone says nothing of the cut");
        cut.add_run(&run(60, 0, CutRun::Measured(CutMm(400))));
        assert!(!cut.unmeasured());
        cut.add_run(&run(60, 0, CutRun::NotMeasured));
        cut.reset(&now);
        assert!(!cut.unmeasured());
        assert_eq!(cut.counted(&now), 0);
        assert!(RunMeasure::job(0).is_empty());
        assert!(!run(0, 0, CutRun::NotMeasured).is_empty());
    }
}
