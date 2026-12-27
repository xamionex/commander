//! The connection to the mod in the running game: one JSON object per line over a local socket.
//! The mod writes its port and a token to `link.json` when the game starts.

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const RETRY: Duration = Duration::from_secs(1);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
/// How long the game can take for its first answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
/// Messages that come often and always say everything, so only the newest one counts.
const REPLACED: [&str; 2] = ["bag", "active"];

#[derive(Deserialize)]
struct LinkFile {
    port: u16,
    token: String,
}

pub enum LinkEvent {
    Connected(Arc<TcpStream>),
    Message(Value),
    Disconnected,
}

/// What the app has not read yet. It only reads while its window can be seen, so this must stay small for hours.
#[derive(Default)]
struct Waiting(Mutex<VecDeque<LinkEvent>>);

impl Waiting {
    fn push(&self, event: LinkEvent) {
        let mut events = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kind) = replaced(&event) {
            events.retain(|old| replaced(old) != Some(kind));
        }
        events.push_back(event);
    }

    fn pop(&self) -> Option<LinkEvent> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).pop_front()
    }
}

fn replaced(event: &LinkEvent) -> Option<&'static str> {
    let LinkEvent::Message(message) = event else {
        return None;
    };
    REPLACED.into_iter().find(|kind| message["type"] == *kind)
}

/// Looks for the game in the background and reconnects whenever it starts again.
pub struct Link {
    waiting: Arc<Waiting>,
    stream: Option<Arc<TcpStream>>,
    stop: Arc<AtomicBool>,
}

impl Link {
    /// `wake` is called whenever there is something to read.
    pub fn new(mod_folder: PathBuf, wake: impl Fn() + Send + 'static) -> Self {
        let link = Self { waiting: Arc::default(), stream: None, stop: Arc::default() };
        let (waiting, stop) = (link.waiting.clone(), link.stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if let Some(stream) = connect(&mod_folder) {
                    serve(stream, &waiting, &stop, &wake);
                }
                std::thread::sleep(RETRY);
            }
        });
        link
    }

    pub fn connected(&self) -> bool {
        self.stream.is_some()
    }

    pub fn poll(&mut self) -> Option<LinkEvent> {
        let event = self.waiting.pop()?;
        match &event {
            LinkEvent::Connected(stream) => self.stream = Some(stream.clone()),
            LinkEvent::Disconnected => self.stream = None,
            LinkEvent::Message(_) => {}
        }
        Some(event)
    }

    pub fn send(&mut self, message: &Value) {
        if let Some(mut stream) = self.stream.as_deref()
            && stream.write_all(format!("{message}\n").as_bytes()).is_err()
        {
            // The thread notices this and connects again.
            let _ = stream.shutdown(Shutdown::Both);
            self.stream = None;
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(stream) = &self.stream {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

fn connect(mod_folder: &Path) -> Option<TcpStream> {
    let text = std::fs::read_to_string(mod_folder.join("link.json")).ok()?;
    let file: LinkFile = serde_json::from_str(&text).ok()?;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, file.port));
    let mut stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).ok()?;
    stream.set_nodelay(true).ok()?;
    // A game that stopped reading must not freeze the window.
    stream.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    stream.set_read_timeout(Some(ANSWER_TIMEOUT)).ok()?;
    stream.write_all(format!("{}\n", json!({ "token": file.token })).as_bytes()).ok()?;
    Some(stream)
}

fn serve(stream: TcpStream, waiting: &Waiting, stop: &AtomicBool, wake: &impl Fn()) {
    let stream = Arc::new(stream);
    let mut connected = false;
    for line in BufReader::new(&*stream).lines() {
        let Some(message) = line.ok().and_then(|line| serde_json::from_str(&line).ok()) else {
            break;
        };
        if stop.load(Ordering::Relaxed) {
            return;
        }
        // An old link.json can point to a port of another program, so only a real answer counts.
        if !connected {
            if stream.set_read_timeout(None).is_err() {
                break;
            }
            waiting.push(LinkEvent::Connected(stream.clone()));
            connected = true;
        }
        waiting.push(LinkEvent::Message(message));
        wake();
    }
    if connected {
        waiting.push(LinkEvent::Disconnected);
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    fn message(kind: &str, number: u32) -> LinkEvent {
        LinkEvent::Message(json!({ "type": kind, "number": number }))
    }

    #[test]
    fn only_the_newest_bag_waits() {
        let waiting = Waiting::default();
        for event in [message("state", 1), message("bag", 2), message("active", 3), message("state", 4), message("bag", 5), message("done", 6), message("bag", 7)] {
            waiting.push(event);
        }
        let numbers: Vec<_> = std::iter::from_fn(|| waiting.pop()).map(|event| if let LinkEvent::Message(message) = event { message["number"].as_u64().unwrap() } else { 0 }).collect();
        assert_eq!(numbers, [1, 3, 4, 6, 7]);
    }

    /// Everything that arrives until the last event fits, or for ten seconds.
    fn events_until(link: &mut Link, last: impl Fn(&LinkEvent) -> bool) -> Vec<LinkEvent> {
        let (start, mut events) = (Instant::now(), Vec::new());
        while start.elapsed() < Duration::from_secs(10) && !events.last().is_some_and(&last) {
            match link.poll() {
                Some(event) => events.push(event),
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        events
    }

    #[test]
    fn the_app_says_who_it_is_and_notices_the_end() {
        let folder = std::env::temp_dir().join(format!("commander-link-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let game = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        std::fs::write(folder.join("link.json"), json!({ "port": game.local_addr().unwrap().port(), "token": "secret" }).to_string()).unwrap();
        let mut link = Link::new(folder.clone(), || {});
        let (mut stream, _) = game.accept().unwrap();
        let mut first = String::new();
        BufReader::new(stream.try_clone().unwrap()).read_line(&mut first).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&first).unwrap(), json!({ "token": "secret" }));
        assert!(!link.connected(), "another program can use this port");

        stream.write_all(b"{\"type\":\"state\"}\n").unwrap();
        let events = events_until(&mut link, |event| matches!(event, LinkEvent::Message(_)));
        assert!(matches!(events[..], [LinkEvent::Connected(_), LinkEvent::Message(_)]) && link.connected());
        drop(stream);
        events_until(&mut link, |event| matches!(event, LinkEvent::Disconnected));
        assert!(!link.connected());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
