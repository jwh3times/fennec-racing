//! A feed over HTTP, and downloads that don't finish.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::{Pc, package, version};
use fennec_update::Error;
use fennec_update::testing::{Manner, Server};

/// Larger than one read, so that half of it arrives first.
static PACKAGE: [u8; 200_000] = [7; 200_000];

/// A PC whose feed is on a web server and approves 0.2.0.
fn pc(name: &str) -> Pc {
    let mut pc = Pc::new(name);
    pc.promote("0.2.0", &PACKAGE);
    pc.feed.publish();
    pc.server = Some(Server::start(&pc.folder.join("feed"), 0).unwrap());
    pc
}

fn now(pc: &Pc, manner: Manner) {
    pc.server.as_ref().unwrap().now(manner);
}

#[track_caller]
fn assert_stages(pc: &Pc) {
    assert_eq!(pc.updater().stage().unwrap(), Some(version("0.2.0")));
    assert_eq!(pc.staged(), [package("0.2.0")]);
    assert!(pc.read_staged("0.2.0") == PACKAGE);
}

#[test]
fn a_package_is_staged_over_http() {
    assert_stages(&pc("http"));
}

#[test]
fn a_download_cut_short_is_made_again_next_time() {
    let pc = pc("cut");
    now(&pc, Manner::CutsPackagesShort);

    let error = pc.updater().stage().unwrap_err();

    assert!(matches!(error, Error::Download(_)), "{error:?}");
    assert!(
        !error.is_refusal(),
        "the connection failed, not the package"
    );
    assert!(pc.staged().is_empty(), "{:?}", pc.staged());
    now(&pc, Manner::Serves);
    assert_stages(&pc);
}

/// As when a live session starts while a package is on its way.
#[test]
fn a_download_stops_as_soon_as_it_is_told_to() {
    let pc = pc("told");
    now(&pc, Manner::Stalls);
    let stop = Arc::new(AtomicBool::new(false));
    let told = stop.clone();
    let updater = pc
        .updater()
        .stopping_when(move || told.load(Ordering::Relaxed));
    let staging = std::thread::spawn(move || (updater.stage(), Instant::now()));
    let server = pc.server.as_ref().unwrap();
    while !server.requests().iter().any(|r| r.starts_with("targets/")) {
        assert!(!staging.is_finished(), "it ended before it was told to");
        std::thread::sleep(Duration::from_millis(10));
    }

    let at = Instant::now();
    stop.store(true, Ordering::Relaxed);
    let (result, stopped) = staging.join().unwrap();

    assert!(matches!(result, Err(Error::Stopped)), "{result:?}");
    assert!(stopped - at < Duration::from_secs(10), "{:?}", stopped - at);
    now(&pc, Manner::Serves);
    assert_stages(&pc);
}

#[test]
fn nothing_is_asked_of_the_feed_once_told_to_stop() {
    let pc = pc("beforehand");

    let result = pc.updater().stopping_when(|| true).stage();

    assert!(matches!(result, Err(Error::Stopped)), "{result:?}");
    assert!(pc.server.as_ref().unwrap().requests().is_empty());
}

/// Only a package or an approval that is wrong is worth telling the driver
/// about. Being offline, or the feed having lapsed, puts the update off.
#[test]
fn being_offline_or_out_of_date_is_not_a_refusal() {
    let pc = pc("offline");
    now(&pc, Manner::HangsUp);
    let offline = pc.updater().stage().unwrap_err();
    assert!(!offline.is_refusal(), "{offline:?}");

    let mut pc = self::pc("lapsed");
    pc.feed.publish_for(Duration::ZERO);
    let lapsed = pc.updater().stage().unwrap_err();
    assert!(!lapsed.is_refusal(), "{lapsed:?}");
}

/// As when one of the host's servers is behind the others.
#[test]
fn an_older_copy_of_the_feed_is_not_a_refusal() {
    let mut pc = pc("behind");
    let before = pc.feed.timestamp();
    pc.feed.publish();
    pc.updater().stage().unwrap();
    pc.feed.replay(&before);

    let error = pc.updater().stage().unwrap_err();

    assert!(matches!(error, Error::Unconfirmed(_)), "{error:?}");
    assert!(!error.is_refusal(), "{error:?}");
}

#[test]
fn wrong_bytes_are_a_refusal() {
    let pc = pc("changed");
    for file in std::fs::read_dir(pc.feed.targets()).unwrap() {
        std::fs::write(file.unwrap().path(), [8; 200_000]).unwrap();
    }

    let error = pc.updater().stage().unwrap_err();

    assert!(error.is_refusal(), "{error:?}");
}

#[test]
fn wrong_keys_are_a_refusal() {
    let mut impostor = pc("impostor");
    impostor.trusted_root = pc("other").feed.first_root();

    let error = impostor.updater().stage().unwrap_err();

    assert!(error.is_refusal(), "{error:?}");
}

/// Puts something wrong with a feed, or with the root the app ships.
type Spoil = fn(&mut Pc);

/// Each is a different thing to get wrong. The name is `tough`'s for it.
#[test]
fn a_feed_that_makes_no_sense_is_a_refusal() {
    let cases: [(&str, Spoil); 5] = [
        ("ParseMetadata", |pc| pc.feed.replay(b"not metadata")),
        ("MaxSizeExceeded", |pc| {
            for file in std::fs::read_dir(pc.feed.targets()).unwrap() {
                std::fs::write(file.unwrap().path(), [7; 300_000]).unwrap();
            }
        }),
        ("VerifyTrustedMetadata", |pc| {
            let root = String::from_utf8(pc.trusted_root.clone()).unwrap();
            let changed = root.replace("\"version\": 1", "\"version\": 2");
            assert_ne!(changed, root);
            pc.trusted_root = changed.into_bytes();
        }),
        ("VersionMismatch", |pc| {
            pc.feed.publish_snapshot(|snapshot| {
                snapshot.version = snapshot.version.checked_add(1).unwrap();
            });
        }),
        ("SnapshotRoleMissing", |pc| {
            pc.feed.publish_snapshot(|snapshot| {
                let more = snapshot.meta["targets.json"].clone();
                snapshot.meta.insert("more.json".to_owned(), more);
            });
            pc.updater().stage().unwrap();
            pc.feed.publish();
        }),
    ];
    for (kind, spoil) in cases {
        let mut pc = pc("spoiled");
        spoil(&mut pc);

        let error = pc.updater().stage().unwrap_err();

        assert!(format!("{error:?}").contains(kind), "{kind}: {error:?}");
        assert!(error.is_refusal(), "{kind}");
    }
}
