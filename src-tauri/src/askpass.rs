//! The app's own executable doubles as `GIT_ASKPASS` / `SSH_ASKPASS`. git starts it with the
//! prompt as its only argument; the helper forwards the prompt to the running app over a
//! local socket and prints the answer the user typed.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

const PORT_ENV: &str = ide_core::process::ASKPASS_PORT_ENV;
const SILENT_ENV: &str = ide_core::process::ASKPASS_SILENT_ENV;
const TOKEN_ENV: &str = "GITFUSSEL_ASKPASS_TOKEN";
const HELPER_ENV: &str = "GITFUSSEL_ASKPASS_HELPER";

type Pending = Arc<Mutex<HashMap<u32, mpsc::Sender<Option<String>>>>>;

pub struct AskpassServer {
    port: u16,
    token: String,
    exe: String,
    pending: Pending,
}

impl AskpassServer {
    /// Listens on a loopback port and calls `on_prompt(id, prompt)` for every prompt.
    pub fn start(on_prompt: impl Fn(u32, String) + Send + Sync + 'static) -> std::io::Result<Self> {
        let exe = std::env::current_exe()?.to_string_lossy().into_owned();
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let token = random_token();
        let pending: Pending = Arc::default();
        let on_prompt = Arc::new(on_prompt);
        let next = Arc::new(AtomicU32::new(1));
        {
            let token = token.clone();
            let pending = pending.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let token = token.clone();
                    let pending = pending.clone();
                    let on_prompt = on_prompt.clone();
                    let id = next.fetch_add(1, Ordering::Relaxed);
                    std::thread::spawn(move || {
                        let _ = serve(stream, id, &token, &pending, on_prompt.as_ref());
                    });
                }
            });
        }
        Ok(Self { port, token, exe, pending })
    }

    /// Environment that routes git's and ssh's credential prompts to this server.
    pub fn env(&self) -> Vec<(String, String)> {
        vec![
            (PORT_ENV.into(), self.port.to_string()),
            (TOKEN_ENV.into(), self.token.clone()),
            (HELPER_ENV.into(), "1".into()),
            ("GIT_ASKPASS".into(), self.exe.clone()),
            ("SSH_ASKPASS".into(), self.exe.clone()),
            ("SSH_ASKPASS_REQUIRE".into(), "force".into()),
            ("DISPLAY".into(), std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into())),
        ]
    }

    /// Answers prompt `id`; `None` cancels it.
    pub fn answer(&self, id: u32, answer: Option<String>) {
        if let Some(tx) = self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&id) {
            let _ = tx.send(answer);
        }
    }
}

fn serve(
    stream: TcpStream,
    id: u32,
    token: &str,
    pending: &Pending,
    on_prompt: &(dyn Fn(u32, String) + Send + Sync),
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.trim_end() != token {
        return Ok(());
    }
    line.clear();
    reader.read_line(&mut line)?;
    let prompt = line.trim_end().replace("\\n", "\n");
    let (tx, rx) = mpsc::channel();
    pending.lock().unwrap_or_else(|e| e.into_inner()).insert(id, tx);
    on_prompt(id, prompt);
    let answer = rx.recv().ok().flatten();
    pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    let mut stream = stream;
    match answer {
        Some(answer) => writeln!(stream, "OK {answer}"),
        None => writeln!(stream, "CANCEL"),
    }
}

fn random_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for _ in 0..2 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// Whether a prompt asks for something that must not be shown while typing.
pub fn is_secret(prompt: &str) -> bool {
    let p = prompt.to_ascii_lowercase();
    !(p.contains("username") || p.contains("user name") || p.contains("(yes/no"))
}

/// Runs the helper when this process was started as an askpass program. Returns the exit code.
pub fn run_helper() -> Option<i32> {
    std::env::var_os(HELPER_ENV)?;
    let port = std::env::var(PORT_ENV).ok()?;
    let prompt = std::env::args().nth(1)?;
    if std::env::var_os(SILENT_ENV).is_some() {
        return Some(1);
    }
    let token = std::env::var(TOKEN_ENV).unwrap_or_default();
    let ask = || -> std::io::Result<Option<String>> {
        let mut stream = TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap_or(0)))?;
        writeln!(stream, "{token}")?;
        writeln!(stream, "{}", prompt.replace('\n', "\\n"))?;
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line)?;
        Ok(line.trim_end_matches(['\r', '\n']).strip_prefix("OK ").map(str::to_owned))
    };
    match ask() {
        Ok(Some(answer)) => {
            println!("{answer}");
            Some(0)
        }
        _ => Some(1),
    }
}
