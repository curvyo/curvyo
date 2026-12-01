//! The job a family page's views assembled last from its effect cache (`specs/0159-cutting-plotter`
//! `adrs.md` OV6, criterion 55): reused while its numbers and every item's held effect are the same.

use std::cell::RefCell;
use std::sync::Arc;

/// The last assembled job with what it was assembled from.
#[derive(Debug)]
struct Held<P, E, J> {
    /// The numbers of the job: the page, each operation's numbers and its items' leaves.
    params: P,
    /// The items' effects in job order, held so their addresses are not reused while compared.
    effects: Vec<Arc<E>>,
    /// The job.
    job: Arc<J>,
}

/// One family's held job.
#[derive(Debug)]
pub(in crate::session) struct HeldJob<P, E, J> {
    held: RefCell<Option<Held<P, E, J>>>,
}

impl<P, E, J> Default for HeldJob<P, E, J> {
    fn default() -> Self {
        Self {
            held: RefCell::new(None),
        }
    }
}

impl<P: PartialEq, E, J> HeldJob<P, E, J> {
    /// The job of `params` and `effects`: the held one while its numbers are equal and each
    /// effect is the same cache entry, else assembled by `assemble` and held.
    pub(in crate::session) fn job(
        &self,
        params: P,
        effects: Vec<Arc<E>>,
        assemble: impl FnOnce() -> J,
    ) -> Arc<J> {
        let mut held = self.held.borrow_mut();
        if let Some(h) = held.as_ref()
            && h.params == params
            && h.effects.len() == effects.len()
            && h.effects
                .iter()
                .zip(&effects)
                .all(|(a, b)| Arc::ptr_eq(a, b))
        {
            return Arc::clone(&h.job);
        }
        let job = Arc::new(assemble());
        *held = Some(Held {
            params,
            effects,
            job: Arc::clone(&job),
        });
        job
    }

    /// As [`Self::job`], but while the effects are the same and `same_paths` holds between the
    /// held and the new numbers, the held job is `patch`ed (numbers that move no path, `specs/0159`
    /// criterion 66) and held with the new numbers instead of assembled again.
    pub(in crate::session) fn job_patched(
        &self,
        params: P,
        effects: Vec<Arc<E>>,
        same_paths: impl FnOnce(&P, &P) -> bool,
        patch: impl FnOnce(&J) -> J,
        assemble: impl FnOnce() -> J,
    ) -> Arc<J> {
        {
            let mut held = self.held.borrow_mut();
            if let Some(h) = held.as_mut()
                && h.params != params
                && same_paths(&h.params, &params)
                && h.effects.len() == effects.len()
                && h.effects
                    .iter()
                    .zip(&effects)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
            {
                h.job = Arc::new(patch(&h.job));
                h.params = params;
                return Arc::clone(&h.job);
            }
        }
        self.job(params, effects, assemble)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn the_same_effects_and_numbers_reuse_the_job_and_anything_else_reassembles() {
        let held: HeldJob<u32, u8, usize> = HeldJob::default();
        let built = Cell::new(0);
        let assemble = || {
            built.set(built.get() + 1);
            built.get()
        };
        let (a, b) = (Arc::new(1_u8), Arc::new(1_u8));
        assert_eq!(*held.job(7, vec![Arc::clone(&a)], assemble), 1);
        assert_eq!(*held.job(7, vec![Arc::clone(&a)], assemble), 1, "reused");
        assert_eq!(
            *held.job(7, vec![Arc::clone(&b)], assemble),
            2,
            "an equal new entry"
        );
        assert_eq!(
            *held.job(8, vec![Arc::clone(&b)], assemble),
            3,
            "other numbers"
        );
        assert_eq!(*held.job(8, Vec::new(), assemble), 4, "an item fewer");
    }
}
