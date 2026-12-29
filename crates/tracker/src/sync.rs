//! Keeping two trackers' cues the same, from the browser's side. The droid
//! is the truth and the browser mirrors it: this says what to fetch or post,
//! and the host runs it (in a browser, ehttp; in a test, a fake droid).
//!
//! The rules it enforces:
//!
//! - an edit stays pending until the droid acknowledges it, and is retried;
//! - a sheet is never posted for a track whose sheet has not been received
//!   first (so an edit made before the droid's sheet arrived cannot post a
//!   one-cue sheet that overwrites the track's cues);
//! - a sheet for another track than the one in the lane is refused.

use crate::{Sheet, Tracker};

/// How long after our last post the droid's own change counts as newer than
/// ours, and we fetch its sheet instead of trusting our pending edit.
pub const SETTLE: f64 = 1.5;
/// How long to wait before retrying a post the droid has not acknowledged.
pub const RETRY: f64 = 1.0;

/// What the host should do, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// GET the droid's sheet. The host dedupes in-flight requests.
    Fetch,
    /// POST our sheet. The droid answers with the stamp it produced, which
    /// the host hands back next step as `ack`.
    Post(Sheet),
}

/// The browser side of cue sync.
#[derive(Default)]
pub struct CueSync {
    track: String,
    /// The stamp both sides last agreed on.
    synced: u64,
    /// The droid's sheet for [`Self::track`] has been received and imported.
    have_sheet: bool,
    /// When our sheet was last posted, for the retry back-off.
    sent: f64,
}

impl CueSync {
    pub fn new() -> Self {
        Self {
            sent: f64::MIN,
            ..Self::default()
        }
    }

    /// Advance one frame.
    ///
    /// `live_stamp` and `live_track` are the droid's latest live half;
    /// `theirs` is the droid's sheet if one arrived this frame; `ack` is the
    /// stamp the droid answered our last post with, if it has.
    pub fn step(
        &mut self,
        tracker: &mut Tracker,
        now: f64,
        live_stamp: u64,
        live_track: &str,
        theirs: Option<Sheet>,
        ack: Option<u64>,
    ) -> Vec<Action> {
        let sheet = tracker.export();
        if sheet.track != self.track {
            // A new track starts empty here: the droid's cues are the truth.
            self.track.clone_from(&sheet.track);
            self.synced = tracker.stamp();
            self.have_sheet = false;
            self.sent = f64::MIN;
        }

        // The droid acknowledged our post: the two now agree.
        if let Some(ack) = ack.filter(|ack| *ack == tracker.stamp()) {
            self.synced = ack;
        }

        let mut actions = Vec::new();
        let mine = tracker.stamp();
        // An edit of ours the droid has not acknowledged yet.
        let pending = mine != self.synced;

        // The droid's sheet is the truth: pull it on a new track, and when
        // the droid has moved on and we have no edit of our own in flight.
        let behind = !pending
            && live_stamp != mine
            && live_track == self.track
            && !self.track.is_empty()
            && now - self.sent >= SETTLE;
        if (!self.have_sheet || behind) && !self.track.is_empty() {
            actions.push(Action::Fetch);
        }

        // Take the droid's sheet for our track; anything else is not ours.
        if let Some(theirs) = theirs {
            if tracker.import(theirs) {
                self.synced = tracker.stamp();
                self.have_sheet = true;
            }
        }

        // An edit stays pending until acked: post and retry, never before the
        // droid's sheet for this track is here.
        let mine = tracker.stamp();
        if self.have_sheet && mine != self.synced && now - self.sent >= RETRY {
            self.sent = now;
            actions.push(Action::Post(tracker.export()));
        }

        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CueAction, Model};

    fn model() -> Model {
        Model {
            focus: 1,
            track: "t1".into(),
            duration_ms: 360_000,
            ..Model::default()
        }
    }

    /// A tracker on `t1` with one cue (beat 5).
    fn tracker() -> Tracker {
        let mut t = Tracker::new(None);
        t.due(&model());
        t.add_cue(5, CueAction::PresetNext).unwrap();
        t
    }

    /// The droid's sheet for `t1`, richer than [`tracker`]'s: two cues.
    fn droid_sheet() -> Sheet {
        let mut t = Tracker::new(None);
        t.due(&model());
        t.add_cue(5, CueAction::PresetNext).unwrap();
        t.add_cue(9, CueAction::Blackout).unwrap();
        t.export()
    }

    /// A browser in step with the droid: it has imported the droid's sheet.
    fn in_step() -> (Tracker, CueSync, crate::wire::Live) {
        let mut t = tracker();
        let mut sync = CueSync::new();
        let live = crate::wire::Live::of(&model(), t.stamp());
        let sheet = t.export();
        let actions = sync.step(
            &mut t,
            0.0,
            live.stamp,
            &live.model.track,
            Some(sheet),
            None,
        );
        assert!(!actions.iter().any(|a| matches!(a, Action::Post(_))));
        (t, sync, live)
    }

    #[test]
    fn a_new_track_fetches_before_it_posts() {
        let mut t = Tracker::new(None);
        t.due(&model());
        let mut sync = CueSync::new();
        let live = crate::wire::Live::of(&model(), t.stamp());

        let actions = sync.step(&mut t, 1.0, live.stamp, &live.model.track, None, None);
        assert_eq!(actions, vec![Action::Fetch], "no sheet yet: fetch");

        // an edit made before the droid's sheet arrives is never posted as a
        // one-cue sheet
        t.add_cue(7, CueAction::PresetRandom).unwrap();
        let actions = sync.step(&mut t, 1.1, live.stamp, &live.model.track, None, None);
        assert_eq!(
            actions,
            vec![Action::Fetch],
            "never post before the droid's sheet"
        );

        // the droid's sheet arrives and is the truth: the early edit is gone,
        // and the droid's cues are ours
        let actions = sync.step(
            &mut t,
            1.2,
            live.stamp,
            &live.model.track,
            Some(droid_sheet()),
            None,
        );
        assert!(
            !actions.iter().any(|a| matches!(a, Action::Post(_))),
            "{actions:?}"
        );
        assert_eq!(t.cues().len(), 2, "the droid's cues are the truth");
    }

    #[test]
    fn an_edit_is_pending_until_acknowledged_and_retried() {
        let (mut t, mut sync, live) = in_step();

        t.add_cue(7, CueAction::PresetRandom).unwrap();
        let sheet = t.export();
        let actions = sync.step(&mut t, 1.0, live.stamp, &live.model.track, None, None);
        assert_eq!(actions, vec![Action::Post(sheet.clone())]);

        // the first post is dropped: no ack, so it is retried after RETRY
        let actions = sync.step(&mut t, 1.5, live.stamp, &live.model.track, None, None);
        assert!(actions.is_empty(), "within RETRY: {actions:?}");
        let actions = sync.step(&mut t, 2.1, live.stamp, &live.model.track, None, None);
        assert_eq!(
            actions,
            vec![Action::Post(sheet.clone())],
            "retried after RETRY"
        );

        // the droid acknowledges with the stamp it produced: pending is over
        let ack = crate::stamp_of(&sheet.track, &sheet.cues, sheet.delay_ms);
        let actions = sync.step(&mut t, 2.2, ack, &live.model.track, None, Some(ack));
        assert!(actions.is_empty(), "acked: nothing left to do, {actions:?}");
    }

    #[test]
    fn the_droid_moving_on_is_fetched_not_overwritten() {
        let (mut t, mut sync, live) = in_step();

        // the droid gained a cue elsewhere; after SETTLE the browser fetches
        let droid = droid_sheet();
        let droid_stamp = crate::stamp_of(&droid.track, &droid.cues, droid.delay_ms);
        let actions = sync.step(&mut t, 3.0, droid_stamp, &live.model.track, None, None);
        assert_eq!(actions, vec![Action::Fetch], "the droid is ahead of us");

        let actions = sync.step(
            &mut t,
            3.1,
            droid_stamp,
            &live.model.track,
            Some(droid),
            None,
        );
        assert!(
            !actions.iter().any(|a| matches!(a, Action::Post(_))),
            "{actions:?}"
        );
        assert_eq!(t.cues().len(), 2, "the droid's two cues are ours now");
    }

    #[test]
    fn a_sheet_for_another_track_is_refused() {
        let (mut t, mut sync, live) = in_step();

        let other = Sheet {
            track: "t2".into(),
            cues: vec![crate::Cue {
                id: 1,
                beat: 1,
                action: CueAction::Blackout,
                cut: None,
                transition: None,
                copilot: false,
            }],
            delay_ms: 0,
        };
        let actions = sync.step(
            &mut t,
            1.0,
            live.stamp,
            &live.model.track,
            Some(other),
            None,
        );
        assert_eq!(t.cues().len(), 1, "our cues are untouched");
        assert!(
            !actions.iter().any(|a| matches!(a, Action::Post(_))),
            "{actions:?}"
        );
    }
}
