//! One process per app. Requests may finish out of order. Media URLs are never logged or saved.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

type Replies = Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>;
struct Worker {
    child: Child,
    input: ChildStdin,
    replies: Replies,
    last_use: Instant,
}

static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

impl Worker {
    fn start() -> Option<Self> {
        let base = std::env::current_exe().ok()?;
        let prefix = base.parent()?.parent()?;
        #[cfg(target_os = "linux")]
        let script = prefix.join("lib/musica/stream_worker.py");
        #[cfg(not(target_os = "linux"))]
        let script = prefix.join("Resources/stream_worker.py");
        if !script.is_file() {
            return None;
        }
        #[cfg(target_os = "linux")]
        let python = ["/usr/bin/python3", "/usr/local/bin/python3"];
        #[cfg(not(target_os = "linux"))]
        let python = [
            "/opt/homebrew/bin/python3.13",
            "/opt/homebrew/bin/python3",
            "/usr/local/bin/python3",
        ];
        let python = python.into_iter().find(|path| Path::new(path).is_file())?;
        let mut child = Command::new(python)
            .args(["-I", "-u", "-B"])
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let input = child.stdin.take()?;
        let output = child.stdout.take()?;
        let replies: Replies = Default::default();
        let pending = replies.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok((id, v)) = serde_json::from_str::<(u64, Value)>(&line) {
                    if let Some(tx) = pending.lock().unwrap().remove(&id) {
                        let _ = tx.send(v);
                    }
                }
            }
            pending.lock().unwrap().clear();
        });
        Some(Self {
            child,
            input,
            replies,
            last_use: Instant::now(),
        })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn warm_up() {
    std::thread::spawn(|| {
        let mut guard = WORKER.lock().unwrap();
        if let Some(w) = guard.as_mut() {
            w.last_use = Instant::now();
        } else {
            *guard = Worker::start();
        }
    });
}
pub fn stop() {
    WORKER.lock().unwrap().take();
}

/// Let the next online action start a new helper after a long pause.
pub fn release_if_idle() {
    let Ok(mut worker) = WORKER.try_lock() else { return };
    if worker.as_ref().is_some_and(|w| w.last_use.elapsed() > Duration::from_secs(120)
        && w.replies.lock().unwrap().is_empty()) {
        let old = worker.take();
        drop(worker);
        std::thread::spawn(move || drop(old));
    }
}

fn request(mut payload: Value) -> Option<Value> {
    let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    payload["id"] = json!(id);
    let (tx, rx) = mpsc::channel();
    let replies = {
        let mut guard = WORKER.lock().unwrap();
        if guard
            .as_mut()
            .is_some_and(|w| w.child.try_wait().ok().flatten().is_some())
        {
            guard.take();
        }
        if guard.is_none() {
            *guard = Worker::start();
        }
        let w = guard.as_mut()?;
        w.last_use = Instant::now();
        w.replies.lock().unwrap().insert(id, tx);
        if writeln!(w.input, "{payload}").is_err() {
            guard.take();
            return None;
        }
        w.replies.clone()
    };
    let msg = rx.recv_timeout(Duration::from_secs(18));
    if msg.is_err() {
        replies.lock().unwrap().remove(&id);
    }
    msg.ok().filter(|v| !v.is_null())
}

pub fn endpoint(page: &str, format: &str, refresh: bool) -> Option<(String, u64)> {
    let response = request(json!({"page":page,"format":format,"refresh":refresh}))?;
    // Also accept older workers which returned just the URL.
    let url = response.as_str().or_else(|| response["url"].as_str())?;
    let seconds = response["duration"].as_f64().unwrap_or_default();
    Some((url.to_owned(), (seconds * 1000.).round() as u64))
}
pub fn search(query: &str) -> Option<Value> {
    request(json!({"query":query,"format":crate::store::Quality::High.ytdlp_format()}))
}
