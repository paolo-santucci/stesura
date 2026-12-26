//! Test-only fault points for the versioned journal.
//!
//! Every durable step of a multi-file write is followed by a fault point so
//! tests can interrupt the operation after that step's effect and then check
//! recovery. Call sites must read `fault::reach(FaultPoint::...)?;` directly:
//! the early return is the failure routing and must stay visible (AGENTS.md
//! section 2.3). Do not wrap it in a helper.
//!
//! Outside `cfg(test)` `reach` is an empty `Ok(())`; the plan, `fail_at` and
//! `points` do not exist, and nothing here is `pub`.

use std::io;

/// A point reached right after the named durable effect has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FaultPoint {
    IntentStaged,
    WriteStaged(usize),
    WritePublished(usize),
    ManifestStaged,
    ManifestPublished,
    RetainedWritten(usize),
    RetainedRecorded,
    IntentCleared,
    SnapshotTextWritten,
    SnapshotRecorded,
    SnapshotTextCopied,
    SnapshotRecordRemoved,
    SnapshotRemoved,
    BackupWritten,
    BackupPublished,
}

#[cfg(test)]
use std::cell::Cell;

/// Per-thread plan: which reach to fail (1-based) and how many were counted.
#[cfg(test)]
#[derive(Clone, Copy)]
struct Plan {
    fail_at: Option<usize>,
    reached: usize,
}

#[cfg(test)]
thread_local! {
    static PLAN: Cell<Plan> = const { Cell::new(Plan { fail_at: None, reached: 0 }) };
}

/// Starts a new run on this thread: the `k`-th `reach` (1-based) fails.
///
/// The plan disarms itself after failing, so a following run starts clean.
/// Pass `usize::MAX` for a counting run that never fails.
#[cfg(test)]
pub(crate) fn fail_at(k: usize) {
    PLAN.set(Plan {
        fail_at: Some(k),
        reached: 0,
    });
}

/// Number of reaches counted since the last `fail_at`, including the failing one.
#[cfg(test)]
pub(crate) fn points() -> usize {
    PLAN.get().reached
}

/// The number of fault points an uninterrupted run of an operation with
/// `writes` file writes reaches: one for the staged intent, two per write (its
/// staging and its publication; a create, a rewrite and a remove each count
/// once) and one for the cleared intent. The manifest counts as a write.
#[cfg(test)]
pub(crate) const fn declared_reach(writes: usize) -> usize {
    1 + 2 * writes + 1
}

/// Reports that `_point`'s effect has happened.
///
/// # Errors
/// In tests, the armed k-th reach returns an injected `io::Error` and disarms
/// the plan. Outside tests this never fails.
pub(crate) fn reach(_point: FaultPoint) -> io::Result<()> {
    #[cfg(test)]
    {
        let mut plan = PLAN.get();
        if plan.fail_at.is_none() {
            return Ok(());
        }
        plan.reached += 1;
        let fails = plan.fail_at == Some(plan.reached);
        if fails {
            plan.fail_at = None;
        }
        PLAN.set(plan);
        if fails {
            return Err(io::Error::other("injected"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fail_at_k_fails_exactly_the_kth_reach() {
        fail_at(3);
        assert!(reach(FaultPoint::IntentStaged).is_ok());
        assert!(reach(FaultPoint::WriteStaged(0)).is_ok());
        let injected = reach(FaultPoint::WritePublished(0)).unwrap_err();
        assert_eq!(injected.to_string(), "injected");
        assert!(reach(FaultPoint::ManifestStaged).is_ok());
        assert!(reach(FaultPoint::IntentCleared).is_ok());
    }

    #[test]
    fn points_counts_reaches_of_last_run() {
        fail_at(usize::MAX);
        reach(FaultPoint::IntentStaged).unwrap();
        reach(FaultPoint::ManifestPublished).unwrap();
        assert_eq!(points(), 2);
        fail_at(2);
        reach(FaultPoint::IntentStaged).unwrap();
        assert!(reach(FaultPoint::RetainedRecorded).is_err());
        assert_eq!(points(), 2);
    }

    #[test]
    fn declared_reach_is_one_stage_two_per_write_and_one_clear() {
        assert_eq!(declared_reach(0), 2);
        assert_eq!(declared_reach(1), 4);
        assert_eq!(declared_reach(3), 8);
    }

    #[test]
    fn unarmed_reach_always_ok() {
        for _ in 0..4 {
            assert!(reach(FaultPoint::IntentCleared).is_ok());
        }
    }

    #[test]
    fn plan_is_thread_local() {
        fail_at(1);
        let other = std::thread::spawn(|| reach(FaultPoint::IntentStaged).is_ok())
            .join()
            .unwrap();
        assert!(other);
        assert!(reach(FaultPoint::IntentStaged).is_err());
    }
}
