//! Workload peer for compare.py only. No web framework or third-party crates.
//! The same private Nginx TLS endpoint forwards a single request per connection.
//! All SQL is static, connection lifetime and durability match the Thorn app.
use std::ffi::{c_char, c_int, c_void, CStr};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

type Ptr = *mut c_void;
type Answer<T> = Result<T, u16>;
extern "C" {
    fn sqlite3_open_v2(
        path: *const c_char,
        db: *mut Ptr,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: Ptr) -> c_int;
    fn sqlite3_prepare_v2(
        db: Ptr,
        sql: *const c_char,
        len: c_int,
        stmt: *mut Ptr,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_int64(stmt: Ptr, n: c_int, value: i64) -> c_int;
    fn sqlite3_step(stmt: Ptr) -> c_int;
    fn sqlite3_column_int64(stmt: Ptr, n: c_int) -> i64;
    fn sqlite3_reset(stmt: Ptr) -> c_int;
    fn sqlite3_finalize(stmt: Ptr) -> c_int;
}

struct Database(Ptr);
struct Prepared<'a>(Ptr, &'a Database);
impl Drop for Database {
    fn drop(&mut self) {
        // The last statement has been finalized. A failed upload rolls back here.
        assert_eq!(unsafe { sqlite3_close(self.0) }, 0);
    }
}
impl Drop for Prepared<'_> {
    fn drop(&mut self) {
        // Any step error has already propagated. Keep the database borrowed until finalize.
        let _ = self.1;
        unsafe {
            sqlite3_finalize(self.0);
        }
    }
}
fn success(rc: i32) -> Answer<()> {
    if rc == 0 {
        Ok(())
    } else {
        Err(503)
    }
}
impl Database {
    fn open() -> Answer<Self> {
        let mut p = std::ptr::null_mut();
        let rc = unsafe { sqlite3_open_v2(c"paddock.db".as_ptr(), &mut p, 2, std::ptr::null()) };
        let db = Database(p);
        success(rc)?;
        db.exec(c"PRAGMA busy_timeout=100")?;
        db.exec(c"PRAGMA cache_size=-512")?;
        db.exec(c"PRAGMA synchronous=FULL")?;
        {
            let mut s = db.prepare(c"PRAGMA user_version")?;
            if !s.step()? || s.value(0) != 1 || s.step()? {
                return Err(503);
            }
        }
        Ok(db)
    }
    fn prepare(&self, sql: &CStr) -> Answer<Prepared<'_>> {
        let mut p = std::ptr::null_mut();
        success(unsafe {
            sqlite3_prepare_v2(self.0, sql.as_ptr(), -1, &mut p, std::ptr::null_mut())
        })?;
        Ok(Prepared(p, self))
    }
    fn exec(&self, sql: &CStr) -> Answer<()> {
        let mut s = self.prepare(sql)?;
        while s.step()? {}
        Ok(())
    }
}
impl Prepared<'_> {
    fn bind(&mut self, n: i32, val: i64) -> Answer<()> {
        success(unsafe { sqlite3_bind_int64(self.0, n, val) })
    }
    fn step(&mut self) -> Answer<bool> {
        match unsafe { sqlite3_step(self.0) } {
            100 => Ok(true),
            101 => Ok(false),
            _ => Err(503),
        }
    }
    fn value(&self, n: i32) -> i64 {
        unsafe { sqlite3_column_int64(self.0, n) }
    }
    fn reset(&mut self) -> Answer<()> {
        success(unsafe { sqlite3_reset(self.0) })
    }
}
fn decimal(s: &str, max: i64) -> Answer<i64> {
    if !s.as_bytes().iter().all(u8::is_ascii_digit) || s.starts_with('0') {
        return Err(400);
    }
    s.parse::<i64>()
        .ok()
        .filter(|v| (1..=max).contains(v))
        .ok_or(400)
}
fn handle(reader: &mut impl BufRead, deadline: Instant) -> Answer<String> {
    let mut header = String::new();
    let mut bounded = reader.by_ref().take(16384);
    loop {
        let n = bounded.read_line(&mut header).map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        if header.ends_with("\r\n\r\n") {
            break;
        }
    }
    let mut lines = header.split("\r\n");
    let mut start = lines.next().ok_or(400u16)?.split(' ');
    let (method, path) = (start.next().ok_or(400u16)?, start.next().ok_or(400u16)?);
    let mut actor = "";
    let mut size = 0u64;
    for line in lines.take_while(|s| !s.is_empty()) {
        let (k, v) = line.split_once(':').ok_or(400u16)?;
        if k.eq_ignore_ascii_case("X-Paddock") {
            actor = v.trim()
        }
        if k.eq_ignore_ascii_case("Content-Length") {
            size = v.trim().parse().map_err(|_| 400u16)?;
        }
    }
    if size > 8 * 1024 * 1024 {
        return Err(400);
    }
    let team = match actor {
        "red" | "observer" => 1,
        "blue" => 2,
        "ops" => 0,
        _ => return Err(403),
    };
    if method == "GET" && path == "/health" {
        return Ok("{\"api\":2}".into());
    }
    if team == 0 || (method == "POST" && actor == "observer") {
        return Err(403);
    }
    let db = Database::open()?;
    match (method, path) {
        ("GET", "/v1/best" | "/v2/latest") => {
            let mut s = db.prepare(if path == "/v1/best" {
                c"SELECT lap,ms FROM laps WHERE team=? ORDER BY ms,lap LIMIT 1"
            } else {
                c"SELECT lap,ms FROM laps WHERE team=? ORDER BY lap DESC LIMIT 1"
            })?;
            s.bind(1, team)?;
            if s.step()? {
                Ok(format!("{{\"lap\":{},\"ms\":{}}}", s.value(0), s.value(1)))
            } else {
                Ok("{}".into())
            }
        }
        ("POST", "/v1/laps") => {
            db.exec(c"BEGIN IMMEDIATE")?;
            let mut body = reader.take(size);
            let mut count = 0;
            let mut line = String::with_capacity(32);
            {
                let mut s=db.prepare(c"INSERT INTO laps VALUES(?,?,?) ON CONFLICT(team,lap) DO UPDATE SET ms=excluded.ms")?;
                while body.limit() > 0 {
                    if Instant::now() >= deadline {
                        return Err(504);
                    }
                    line.clear();
                    let n = body
                        .by_ref()
                        .take(4096)
                        .read_line(&mut line)
                        .map_err(|_| 400u16)?;
                    if n > 22 || !line.ends_with('\n') {
                        return Err(400);
                    }
                    let (a, b) = line[..n - 1].split_once(',').ok_or(400u16)?;
                    let lap = decimal(a, 1_000_000_000)?;
                    let ms = decimal(b, 1_200_000)?;
                    if ms < 10_000 {
                        return Err(400);
                    }
                    s.bind(1, team)?;
                    s.bind(2, lap)?;
                    s.bind(3, ms)?;
                    if s.step()? {
                        return Err(503);
                    }
                    s.reset()?;
                    count += 1;
                }
            }
            if count == 0 {
                return Err(400);
            }
            if Instant::now() >= deadline {
                return Err(504);
            }
            db.exec(c"COMMIT")?;
            Ok(format!("{{\"stored\":{count}}}"))
        }
        _ => Err(404),
    }
}

trait Connection: Read + Write + Send + 'static {
    fn timeout(&self, t: Duration) -> io::Result<()>;
}
impl Connection for TcpStream {
    fn timeout(&self, t: Duration) -> io::Result<()> {
        self.set_read_timeout(Some(t))?;
        self.set_write_timeout(Some(t))
    }
}
impl Connection for UnixStream {
    fn timeout(&self, t: Duration) -> io::Result<()> {
        self.set_read_timeout(Some(t))?;
        self.set_write_timeout(Some(t))
    }
}
fn reply(s: &mut impl Connection, answer: Answer<String>) {
    let (code, body) = match answer {
        Ok(v) => (200, v),
        Err(code) => (code, "{}".to_string()),
    };
    let reason = if code == 200 { "OK" } else { "Response" };
    let msg=format!("HTTP/1.0 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
    let _ = s.write_all(msg.as_bytes());
}

fn run<S: Connection>(sockets: impl Iterator<Item = io::Result<S>>, count: usize) {
    let (tx, rx) = mpsc::sync_channel::<(S, Instant)>(16);
    let q = Arc::new(Mutex::new(rx));
    let mut jobs = vec![];
    for _ in 0..4 {
        let q = q.clone();
        jobs.push(std::thread::spawn(move || loop {
            let item = q.lock().unwrap().recv();
            let Ok((mut s, deadline)) = item else { break };
            let remaining = deadline.saturating_duration_since(Instant::now());
            let r = if remaining.is_zero() || s.timeout(remaining).is_err() {
                Err(504)
            } else {
                handle(&mut BufReader::with_capacity(16384, &mut s), deadline)
            };
            reply(&mut s, r);
        }));
    }
    println!("ready");
    for item in sockets.take(count) {
        let s = item.unwrap();
        if let Err(mpsc::TrySendError::Full((mut s, _))) =
            tx.try_send((s, Instant::now() + Duration::from_secs(5)))
        {
            reply(&mut s, Err(503));
        }
    }
    drop(tx);
    for j in jobs {
        j.join().unwrap();
    }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().unwrap().parse().unwrap();
    let count: usize = args.next().unwrap().parse().unwrap();
    if port == 0 {
        let listener = UnixListener::bind("thorn-http.sock").unwrap();
        run(listener.incoming(), count);
        std::fs::remove_file("thorn-http.sock").unwrap();
    } else {
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        run(listener.incoming(), count);
    }
}
