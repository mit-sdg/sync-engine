use std::{
    fs::{self, OpenOptions},
    net::SocketAddr,
    os::unix::{fs::DirBuilderExt, process::ExitStatusExt},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use http_body_util::{BodyExt, Full};
use hyper::{
    Request,
    body::Bytes,
    client::conn::http1,
    header::{self, HeaderMap},
};
use hyper_util::rt::TokioIo;
use persistence::OpenMode;
use serde_json::{Value, json};
use tokio::{net::TcpStream, runtime::Runtime};

#[path = "file_server/crash.rs"]
mod crash;
#[path = "file_server/drivers.rs"]
mod drivers;
#[path = "file_server/migrations.rs"]
mod migrations;
#[path = "file_server/parallel.rs"]
mod parallel;
#[path = "file_server/paused_sync.rs"]
mod paused_sync;
#[path = "file_server/request_keys.rs"]
mod request_keys;
#[path = "file_server/scale.rs"]
mod scale;
#[path = "file_server/sessions.rs"]
mod sessions;

const SETUP_SECRET: &str = "forum-test-setup";
const PASSWORD: &str = "password123";
const USERNAME: &str = "alice";
const TEST_DEADLINE: Duration = Duration::from_secs(60);

struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "forum-{label}-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }

    fn data(&self) -> PathBuf {
        self.0.join("store")
    }

    fn log(&self) -> String {
        fs::read_to_string(self.0.join("server.log")).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
}

impl Server {
    fn command(scratch: &Scratch) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_serve"));
        command
            .env_clear()
            .env("FORUM_DATA_DIR", scratch.data())
            .stdout(Stdio::null());
        command
    }

    fn spawn(scratch: &Scratch, limit: u64, verifier: Option<&str>, mode: OpenMode) -> Self {
        Self::launch(Self::command(scratch), scratch, limit, verifier, mode)
    }

    fn launch(
        mut command: Command,
        scratch: &Scratch,
        limit: u64,
        verifier: Option<&str>,
        mode: OpenMode,
    ) -> Self {
        command
            .env("FORUM_BIND", "127.0.0.1:0")
            .stdout(fs::File::create(scratch.0.join("listening")).unwrap())
            .env("FORUM_SNAPSHOT_LOG_BYTES", limit.to_string())
            .stderr(
                OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(scratch.0.join("server.log"))
                    .unwrap(),
            );
        if mode == OpenMode::CreateIfMissing {
            command.env("FORUM_CREATE_STORE", "1");
        }
        if let Some(verifier) = verifier {
            command.env("FORUM_SETUP_VERIFIER", verifier);
        }
        let child = command.spawn().unwrap();
        Self { child }
    }

    fn ready(&mut self, scratch: &Scratch) -> Client {
        let deadline = Instant::now() + TEST_DEADLINE;
        let mut client = None;
        loop {
            if client.is_none() {
                let output = fs::read_to_string(scratch.0.join("listening")).unwrap();
                client = output
                    .lines()
                    .find_map(|line| line.strip_prefix("Forum listening on "))
                    .and_then(|address| address.parse().ok())
                    .map(Client::new);
            }
            if let Some(ready) = client.as_ref()
                && let Ok(response) = ready.send("/health/ready", None, None)
                && response.status == 200
            {
                return client.unwrap();
            }
            assert!(
                self.child.try_wait().unwrap().is_none() && Instant::now() < deadline,
                "server failed to become ready\n{}",
                scratch.log()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn kill(&mut self) {
        self.child.kill().unwrap();
        assert_eq!(self.child.wait().unwrap().signal(), Some(9));
    }

    fn wait(&mut self) -> ExitStatus {
        let deadline = Instant::now() + TEST_DEADLINE;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "server failed to exit");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type HttpError = Box<dyn std::error::Error>;

struct Client {
    addr: SocketAddr,
    runtime: Runtime,
}

struct Response {
    sent: Instant,
    received: Instant,
    status: u16,
    headers: HeaderMap,
    json: Value,
}

impl Response {
    fn ok(self) -> Self {
        assert_eq!(self.status, 200, "{}", self.json);
        self
    }

    fn cookie(&self) -> String {
        let header = self.headers[header::SET_COOKIE].to_str().unwrap();
        let cookie = header.split(';').next().unwrap();
        assert!(cookie.starts_with("__Host-forum="));
        assert_eq!(cookie.len(), "__Host-forum=".len() + 64);
        cookie.into()
    }
}

impl Client {
    fn new(addr: SocketAddr) -> Self {
        Self {
            addr,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap(),
        }
    }

    fn send(
        &self,
        path: &str,
        cookie: Option<&str>,
        body: Option<&Value>,
    ) -> Result<Response, HttpError> {
        self.send_with_key(path, cookie, body, None)
    }

    fn send_with_key(
        &self,
        path: &str,
        cookie: Option<&str>,
        body: Option<&Value>,
        key: Option<&str>,
    ) -> Result<Response, HttpError> {
        self.runtime.block_on(async {
            tokio::time::timeout(TEST_DEADLINE, async {
                let socket = TcpStream::connect(self.addr).await?;
                let (mut client, connection) = http1::handshake(TokioIo::new(socket)).await?;
                tokio::spawn(connection);
                let mut request = Request::builder()
                    .method(if body.is_some() { "POST" } else { "GET" })
                    .uri(path)
                    .header(header::HOST, self.addr.to_string())
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::CONNECTION, "close");
                if let Some(cookie) = cookie {
                    request = request.header(header::COOKIE, cookie);
                }
                if let Some(key) = key {
                    request = request.header("Idempotency-Key", key);
                }
                let body = body.map_or_else(String::new, Value::to_string);
                let request = request.body(Full::new(Bytes::from(body)))?;
                let sent = Instant::now();
                let (parts, body) = client.send_request(request).await?.into_parts();
                let bytes = body.collect().await?.to_bytes();
                Ok(Response {
                    sent,
                    received: Instant::now(),
                    status: parts.status.as_u16(),
                    headers: parts.headers,
                    json: serde_json::from_slice(&bytes).expect("complete HTTP body must be JSON"),
                })
            })
            .await?
        })
    }

    fn post(&self, path: &str, cookie: Option<&str>, body: Value) -> Response {
        self.send(path, cookie, Some(&body)).unwrap().ok()
    }
}

fn setup_verifier() -> String {
    use scrypt::{Params, Scrypt, password_hash::PasswordHasher};
    Scrypt::new_with_params(Params::new(14, 8, 1).unwrap())
        .hash_password_with_salt(SETUP_SECRET.as_bytes(), b"forum-test-salt!")
        .unwrap()
        .to_string()
}

fn register(client: &Client) -> Value {
    client
        .post(
            "/api/setup/register-admin",
            None,
            json!({
                "setupSecret": SETUP_SECRET,
                "username": USERNAME,
                "password": PASSWORD,
                "displayName": "Alice",
                "email": "alice@example.test"
            }),
        )
        .json["user"]
        .clone()
}

fn credentials() -> Value {
    json!({ "username": USERNAME, "password": PASSWORD })
}

#[test]
fn requires_explicit_storage_mode() {
    let scratch = Scratch::new("settings");
    for memory in [None, Some(""), Some("0")] {
        let mut command = Server::command(&scratch);
        command.env_remove("FORUM_DATA_DIR");
        if let Some(value) = memory {
            command.env("FORUM_IN_MEMORY", value);
        }
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(if memory.is_none() {
                "FORUM_DATA_DIR"
            } else {
                "FORUM_IN_MEMORY"
            })
        );
    }
    let output = Server::command(&scratch)
        .env("FORUM_IN_MEMORY", "1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unset FORUM_DATA_DIR"));

    let output = Server::command(&scratch)
        .env_remove("FORUM_DATA_DIR")
        .env("FORUM_IN_MEMORY", "1")
        .env("FORUM_QUEUE_SIZE", "0")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Warning: FORUM_IN_MEMORY=1"));
    assert!(!scratch.data().exists());
}

#[test]
fn creating_a_store_requires_an_explicit_setting() {
    let scratch = Scratch::new("creation");
    for existing in [false, true] {
        if existing {
            fs::create_dir(scratch.data()).unwrap();
        }
        let output = Server::command(&scratch).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("explicit creation required"), "{stderr}");
        assert_eq!(scratch.data().exists(), existing);
        assert!(!scratch.data().join("log-1").exists());
    }
    let mut server = Server::spawn(&scratch, u64::MAX, None, OpenMode::CreateIfMissing);
    let client = server.ready(&scratch);
    let forum = client.post("/api/forum", None, json!({})).json;
    assert!(scratch.log().contains("created a new store at"));
    server.kill();

    let mut server = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
    let client = server.ready(&scratch);
    assert_eq!(client.post("/api/forum", None, json!({})).json, forum);
    let log = scratch.log();
    assert!(log.contains("loaded the store at"));
    assert!(log.contains("through sequence 1"));
    assert_eq!(log.matches("created a new store at").count(), 1);
}

#[test]
fn checkpoints_at_size_limit_and_exits_on_journal_failure() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = Scratch::new("checkpoints");
    let mut server = Server::spawn(&scratch, 1, None, OpenMode::CreateIfMissing);
    let client = server.ready(&scratch);
    let forum = client.post("/api/forum", None, json!({})).json;
    assert_eq!(
        fs::metadata(scratch.data()).unwrap().permissions().mode() & 0o077,
        0
    );
    let second = Server::command(&scratch)
        .env("FORUM_BIND", client.addr.to_string())
        .output()
        .unwrap();
    assert_eq!(second.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&second.stderr).contains("locked"));
    wait_for_snapshot(&scratch);
    server.kill();

    let saved = scratch.data().join("snap-1");
    fs::remove_file(&saved).unwrap();
    fs::remove_file(scratch.data().join("log-2")).unwrap();
    let blocked = scratch.data().join(".pending");
    fs::create_dir(&blocked).unwrap();
    let mut server = Server::spawn(&scratch, 1, None, OpenMode::Existing);
    assert_eq!(server.wait().code(), Some(1));
    let log = scratch.log();
    assert!(log.contains("Application journal failed"), "{log}");
    assert!(log.contains("Application writer stopped"), "{log}");
    fs::remove_dir(blocked).unwrap();
    let mut server = Server::spawn(&scratch, 1, None, OpenMode::Existing);
    let client = server.ready(&scratch);
    assert_eq!(client.post("/api/forum", None, json!({})).json, forum);

    wait_for_snapshot(&scratch);
}

#[test]
fn checkpoints_old_commits_after_a_restart() {
    let scratch = Scratch::new("daily");
    let journal =
        persistence::open(scratch.data(), persistence::OpenMode::CreateIfMissing).unwrap();
    // Write the first commit with an old clock, then start the binary with normal time.
    let app = forum::start_with_journal(
        forum::Computing::new("http://localhost:8080".into(), None),
        0,
        1,
        |_| Err(engine::EntropyUnavailable),
        Some(journal),
    )
    .unwrap();
    drop(app);
    assert!(!scratch.data().join("snap-1").exists());

    let mut server = Server::spawn(&scratch, u64::MAX, None, OpenMode::Existing);
    server.ready(&scratch);
    wait_for_snapshot(&scratch);
}

fn wait_for_snapshot(scratch: &Scratch) {
    let deadline = Instant::now() + TEST_DEADLINE;
    while !scratch.data().join("snap-1").exists()
        || !scratch.log().contains("snapshot saved at sequence 1,")
    {
        assert!(Instant::now() < deadline, "{}", scratch.log());
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn rejects_a_spool_that_resolves_to_the_journal_directory() {
    let scratch = Scratch::new("spool-is-journal");
    fs::create_dir(scratch.data()).unwrap();
    let alias = scratch.0.join("mail");
    std::os::unix::fs::symlink(scratch.data(), &alias).unwrap();
    let output = Server::command(&scratch)
        .env("FORUM_MAIL_DIR", alias)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("FORUM_MAIL_DIR: must differ from FORUM_DATA_DIR"));
}
