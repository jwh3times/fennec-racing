//! Whether the sim is connected, for the updates, which leave a live session
//! alone.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use fennec_model::{Poll, SessionInfo, SimId, Telemetry, TelemetrySource};

/// What the telemetry service last heard from the sim.
#[derive(Debug, Default)]
pub struct Sim {
    /// Whether the last poll found no sim. `false` before the first one, when
    /// nobody knows.
    away: AtomicBool,
    /// How many times it has connected.
    connections: AtomicU32,
}

impl Sim {
    /// Whether no sim is connected, and that is known.
    pub fn is_away(&self) -> bool {
        self.away.load(Ordering::SeqCst)
    }

    /// How many times a sim has connected, so that a connection shorter than
    /// the time between two looks still shows.
    pub fn connections(&self) -> u32 {
        self.connections.load(Ordering::SeqCst)
    }

    /// Takes in what one poll of the sim found.
    pub fn heard(&self, poll: Poll) {
        let away = poll == Poll::Disconnected;
        // This runs on every tick, so it writes only what changed.
        if away != self.is_away() || (!away && self.connections() == 0) {
            if !away {
                self.connections.fetch_add(1, Ordering::SeqCst);
            }
            self.away.store(away, Ordering::SeqCst);
        }
    }
}

/// A source that tells `sim` what each of its polls found.
pub struct Watched<S> {
    pub source: S,
    pub sim: Arc<Sim>,
}

impl<S: TelemetrySource> TelemetrySource for Watched<S> {
    fn sim(&self) -> SimId {
        self.source.sim()
    }

    fn poll(&mut self, timeout: Duration, out: &mut Telemetry) -> Poll {
        let poll = self.source.poll(timeout, out);
        self.sim.heard(poll);
        poll
    }

    fn session(&self) -> Option<Arc<SessionInfo>> {
        self.source.session()
    }
}

#[cfg(test)]
mod tests {
    use fennec_service::testing::{Event, Script, session, tick};
    use fennec_service::{Service, Step};

    use super::*;

    #[test]
    fn the_sim_is_away_only_once_a_poll_found_none() {
        let sim = Arc::new(Sim::default());
        assert!(!sim.is_away(), "nobody has looked yet");
        sim.heard(Poll::Unreadable);
        assert!(!sim.is_away(), "it may be in a session");
        let sim = Sim::default();

        sim.heard(Poll::Disconnected);
        assert!(sim.is_away());
        assert_eq!(sim.connections(), 0);

        // Connected, but with no tick yet.
        sim.heard(Poll::Unchanged);
        assert!(!sim.is_away());
        sim.heard(Poll::Updated {
            session_changed: true,
        });
        assert_eq!(sim.connections(), 1, "it is the same connection");

        sim.heard(Poll::Disconnected);
        sim.heard(Poll::Unchanged);
        sim.heard(Poll::Disconnected);
        assert!(sim.is_away());
        assert_eq!(sim.connections(), 2, "a short one counts too");
    }

    #[test]
    fn a_watched_source_gives_the_service_what_it_did_before() {
        let sim = Arc::new(Sim::default());
        let (mut service, mut reader) = Service::new(Watched {
            source: Script::new([
                Event::Disconnected,
                Event::Revision(tick(1, 0, 0.0, None, &[]), session(1, "Spa", &[])),
            ]),
            sim: sim.clone(),
        });

        assert_eq!(service.step(Duration::ZERO), Step::Nothing);
        assert!(sim.is_away());
        assert_eq!(service.step(Duration::ZERO), Step::Tick);
        assert!(!sim.is_away());
        let snapshot = reader.read().snapshot;
        assert_eq!(snapshot.telemetry.tick, 1);
        assert_eq!(snapshot.session.as_ref().unwrap().track.name, "Spa");
    }
}
