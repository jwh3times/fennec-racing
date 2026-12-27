//! A web server for a feed's folder, on this PC only.

use std::fs;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use url::Url;

/// How the server treats each request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    /// Answers it.
    Serves,
    /// Hangs up without an answer, as when the feed can't be reached.
    HangsUp,
    /// Answers for metadata, but hangs up half-way through a package.
    CutsPackagesShort,
    /// Answers for metadata, but goes quiet half-way through a package.
    Stalls,
}

/// It serves until the process ends.
pub struct Server {
    url: Url,
    shared: Arc<Shared>,
}

struct Shared {
    folder: PathBuf,
    manner: Mutex<Manner>,
    /// The path of each request so far.
    requests: Mutex<Vec<String>>,
}

impl Server {
    /// Serves `folder`, a [`super::Feed`]'s, from `port`, or from any that is
    /// free if it is 0.
    pub fn start(folder: &Path, port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let url = format!("http://{}/", listener.local_addr()?);
        let shared = Arc::new(Shared {
            folder: folder.to_owned(),
            manner: Mutex::new(Manner::Serves),
            requests: Mutex::default(),
        });
        let serving = shared.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let serving = serving.clone();
                // A client that leaves early is no failure.
                thread::spawn(move || serving.answer(stream));
            }
        });
        Ok(Self {
            url: url.parse().unwrap(),
            shared,
        })
    }

    /// Where the feed is: its `metadata/` and `targets/` are below this.
    pub fn url(&self) -> &Url {
        &self.url
    }

    /// Treats requests this way from now on.
    pub fn now(&self, manner: Manner) {
        *self.shared.manner.lock().unwrap() = manner;
    }

    /// The path of each request so far.
    pub fn requests(&self) -> Vec<String> {
        self.shared.requests.lock().unwrap().clone()
    }
}

/// How long [`Manner::Stalls`] stalls for.
const STALL: Duration = Duration::from_secs(20);

impl Shared {
    fn answer(&self, stream: TcpStream) -> io::Result<()> {
        let mut lines = BufReader::new(&stream).lines();
        let request = lines.next().transpose()?.unwrap_or_default();
        while lines.next().transpose()?.is_some_and(|l| !l.is_empty()) {}
        let path = request.split(' ').nth(1).unwrap_or_default();
        let path = path.trim_start_matches('/').to_owned();
        let manner = *self.manner.lock().unwrap();
        self.requests.lock().unwrap().push(path.clone());
        if manner == Manner::HangsUp {
            return Ok(());
        }
        let mut to = &stream;
        let Ok(body) = fs::read(self.folder.join(&path)) else {
            return to.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        };
        let length = body.len();
        write!(
            to,
            "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
        )?;
        if manner == Manner::Serves || !path.starts_with("targets/") {
            return to.write_all(&body);
        }
        to.write_all(&body[..length / 2])?;
        if manner == Manner::Stalls {
            // It arrives in the end, so that a test shows whether anyone waited.
            thread::sleep(STALL);
            to.write_all(&body[length / 2..])?;
        }
        Ok(())
    }
}
