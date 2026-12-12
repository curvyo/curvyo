//! The rules of the task list: counting, due, Mark done, history and validation.

use super::*;

const DAY: i64 = unit::DAY_SECONDS;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn at(unix_s: i64) -> Now {
    Now {
        unix_s,
        text: format!("t{unix_s}"),
    }
}

fn hours(interval_tenths: u32) -> ServiceList {
    let mut list = ServiceList::default();
    list.add(
        id(1),
        "Clean lens",
        ServiceUnit::JobHours,
        interval_tenths,
        &at(0),
    )
    .unwrap();
    list
}

fn days(interval: u32) -> ServiceList {
    let mut list = ServiceList::default();
    list.add(id(1), "Check exhaust", ServiceUnit::Days, interval, &at(0))
        .unwrap();
    list
}

fn counted(list: &ServiceList, now: &Now) -> u64 {
    list.tasks()[0].measure.counted(now)
}

#[test]
fn six_minutes_read_as_a_tenth_of_an_hour_and_three_minutes_too() {
    assert_eq!(RunSeconds(360).tenths(), 1);
    assert_eq!(RunSeconds(180).tenths(), 1);
    assert_eq!(RunSeconds(179).tenths(), 0);
    assert_eq!(RunSeconds(0).tenths(), 0);
}

#[test]
fn a_task_is_due_at_the_interval_and_keeps_the_overshoot() {
    let now = at(0);
    let mut list = hours(100); // 10 h
    list.add_run(36_000 - 1);
    assert!(!list.tasks()[0].due(&now));
    assert_eq!(list.due_count(&now), 0);
    list.add_run(1);
    assert!(list.tasks()[0].due(&now));
    list.add_run(8_640); // 2.4 h more
    assert_eq!(RunSeconds(counted(&list, &now)).tenths(), 124);
    assert_eq!(list.due_count(&now), 1);
}

#[test]
fn lowering_the_interval_judges_due_again_and_keeps_the_counter() {
    let now = at(0);
    let mut list = hours(500);
    list.add_run(12 * 3600);
    assert!(!list.tasks()[0].due(&now));
    list.edit(id(1), "Clean lens", 100).unwrap();
    assert!(list.tasks()[0].due(&now));
    assert_eq!(counted(&list, &now), 43_200);
}

#[test]
fn mark_done_resets_keeps_an_entry_and_a_second_mark_done_changes_nothing() {
    let mut list = hours(100);
    list.add_run(40_000);
    let first = list.mark_done(id(1), &at(DAY)).unwrap().unwrap();
    assert_eq!((first.name.as_str(), first.counted), ("Clean lens", 40_000));
    let task = &list.tasks()[0];
    assert_eq!(task.measure.counted(&at(DAY)), 0);
    assert_eq!(task.since, format!("t{DAY}"));
    assert_eq!(
        task.history,
        [DoneEntry {
            at: format!("t{DAY}"),
            counted: 40_000,
            interval: 100
        }]
    );
    assert!(!task.due(&at(DAY)));
    let before = list.clone();
    assert_eq!(list.mark_done(id(1), &at(2 * DAY)).unwrap(), None);
    assert_eq!(list, before);
}

#[test]
fn ac20_a_days_task_counts_whole_days_on_the_passed_in_clock() {
    let list = days(30);
    assert_eq!(counted(&list, &at(3 * DAY + 10)), 3);
    assert!(!list.tasks()[0].due(&at(30 * DAY - 1)));
    assert!(list.tasks()[0].due(&at(31 * DAY)));
    assert_eq!(counted(&list, &at(31 * DAY)), 31);
    // The connector's clock stepped back before the day the task was added.
    assert_eq!(counted(&list, &at(-5 * DAY)), 0);
    assert_eq!(list.due_count(&at(-5 * DAY)), 0);
}

#[test]
fn ac20_job_time_never_reaches_a_days_task() {
    let mut list = days(30);
    list.add_run(1_000_000);
    assert_eq!(counted(&list, &at(0)), 0);
}

#[test]
fn ac21_mark_done_on_a_days_task_counts_again_from_today() {
    let mut list = days(30);
    let reset = list.mark_done(id(1), &at(31 * DAY)).unwrap().unwrap();
    assert_eq!((reset.unit, reset.counted), (ServiceUnit::Days, 31));
    assert_eq!(counted(&list, &at(31 * DAY)), 0);
    assert_eq!(list.tasks()[0].since, format!("t{}", 31 * DAY));
    assert_eq!(list.tasks()[0].history[0].interval, 30);
    // In its first 24 hours the counter is 0: nothing changes and no entry is written.
    let before = list.clone();
    assert_eq!(list.mark_done(id(1), &at(32 * DAY - 1)).unwrap(), None);
    assert_eq!(list, before);
}

#[test]
fn ac21_a_days_interval_change_keeps_the_count_and_judges_due_at_once() {
    let mut list = days(30);
    let now = at(12 * DAY);
    assert!(!list.tasks()[0].due(&now));
    list.edit(id(1), "Check exhaust", 10).unwrap();
    assert!(list.tasks()[0].due(&now));
    assert_eq!(counted(&list, &now), 12);
    assert_eq!(
        list.edit(id(1), "Check exhaust", 3_651),
        Err(ServiceError::Days)
    );
}

#[test]
fn ac18_the_unit_is_kept_and_an_interval_is_read_in_it() {
    let mut list = days(30);
    // 100 is a valid number of days, never read as tenths of an hour.
    list.edit(id(1), "Check exhaust", 100).unwrap();
    assert_eq!(list.tasks()[0].unit(), ServiceUnit::Days);
    assert_eq!(list.tasks()[0].measure.interval(), 100);
    assert_eq!(
        list.add(id(2), "x", ServiceUnit::Unknown, 1, &at(0)),
        Err(ServiceError::Unit)
    );
}

#[test]
fn ac22_ten_entries_are_kept_newest_first() {
    let mut list = hours(1);
    for n in 1..=11 {
        list.add_run(n);
        list.mark_done(id(1), &at(i64::try_from(n).unwrap()))
            .unwrap();
    }
    let history = &list.tasks()[0].history;
    assert_eq!(history.len(), 10);
    assert_eq!(history[0].counted, 11);
    assert_eq!(history[9].counted, 2);
}

#[test]
fn ac25_a_removed_task_takes_its_history() {
    let mut list = hours(1);
    list.add_run(10);
    list.mark_done(id(1), &at(1)).unwrap();
    list.remove(id(1)).unwrap();
    list.add(id(1), "Clean lens", ServiceUnit::JobHours, 1, &at(2))
        .unwrap();
    assert_eq!(list.tasks()[0].history, []);
}

#[test]
fn names_are_trimmed_and_one_to_sixty_characters() {
    assert_eq!(check_name("  Lens ").unwrap(), "Lens");
    assert_eq!(check_name("   "), Err(ServiceError::Name));
    assert_eq!(check_name(&"x".repeat(60)).unwrap().len(), 60);
    assert_eq!(check_name(&"x".repeat(61)), Err(ServiceError::Name));
    assert_eq!(check_name(&"ä".repeat(60)).unwrap().chars().count(), 60);
}

#[test]
fn intervals_are_a_tenth_to_one_hundred_thousand_hours() {
    assert_eq!(ServiceInterval::from_tenths(0), Err(ServiceError::Interval));
    assert!(ServiceInterval::from_tenths(1).is_ok());
    assert!(ServiceInterval::from_tenths(1_000_000).is_ok());
    assert_eq!(
        ServiceInterval::from_tenths(1_000_001),
        Err(ServiceError::Interval)
    );
    assert_eq!(ServiceInterval::from_tenths(100).unwrap().seconds(), 36_000);
}

#[test]
fn a_thirty_third_task_is_refused_and_an_unknown_id_is_named() {
    let mut list = ServiceList::default();
    for n in 0..32 {
        list.add(id(n), "Task", ServiceUnit::JobHours, 10, &at(0))
            .unwrap();
    }
    assert_eq!(
        list.add(id(99), "Task", ServiceUnit::Days, 10, &at(0)),
        Err(ServiceError::TooMany)
    );
    assert_eq!(list.remove(id(77)), Err(ServiceError::Unknown(id(77))));
    assert_eq!(list.remove(id(3)).unwrap(), "Task");
    assert_eq!(list.tasks().len(), 31);
}

#[test]
fn an_invalid_add_changes_nothing() {
    let mut list = ServiceList::default();
    let now = at(0);
    assert_eq!(
        list.add(id(1), "", ServiceUnit::JobHours, 10, &now),
        Err(ServiceError::Name)
    );
    assert_eq!(
        list.add(id(1), "A", ServiceUnit::JobHours, 0, &now),
        Err(ServiceError::Interval)
    );
    assert_eq!(
        list.add(id(1), "A", ServiceUnit::Days, 0, &now),
        Err(ServiceError::Days)
    );
    assert_eq!(list.tasks().len(), 0);
}
