use rusqlite::Connection;
use std::{env, thread, time::Duration, sync::{Arc, Mutex}};
#[cfg(target_os = "linux")]
unsafe extern "C" { fn OPENSSL_init_crypto(o: u64, s: *const u8) -> i32; }
static mut LATE: u64 = 0;
extern "C" fn late() { unsafe { let t = LATE; if t > 0 { libc::usleep((t * 1000) as u32); } } }
fn open(p: &str) -> rusqlite::Result<Connection> {
    let c = Connection::open(p)?;
    if env::var("PLAIN").is_err() { c.pragma_update(None, "key", "x'2DD29CA851E7B56E4697B0E1F08507293D761A05CE4D1B628663F411A8086D99'")?; }
    c.pragma_update(None, "synchronous", "FULL")?;
    Ok(c)
}
fn main() {
    let a: Vec<String> = env::args().collect();
    let path = &a[2];
    // As on a Mac, where the ciphers have no cleanup of their own at exit.
    if env::var("OPENSSL_STAYS").is_err() { #[cfg(target_os = "linux")] unsafe { assert_eq!(OPENSSL_init_crypto(0x80000, std::ptr::null()), 1); } }
    match a[1].as_str() {
        "check" => {
            let r = open(path).and_then(|c| {
                let s: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
                let n: i64 = c.query_row("SELECT count(*) FROM t", [], |r| r.get(0))?;
                Ok(format!("{s} rows {n}"))
            });
            match r { Ok(s) if s.starts_with("ok") => println!("fine"), Ok(s) => println!("DAMAGED {s}"), Err(e) => println!("DAMAGED {e}") }
        }
        "close" => {
            // The last user of the connection closes it while the process exits.
            let after: u64 = a[3].parse().unwrap();
            unsafe { LATE = a[4].parse().unwrap(); libc::atexit(late); }
            let c = open(path).unwrap();
            c.execute_batch("CREATE TABLE IF NOT EXISTS t(id INTEGER PRIMARY KEY, b BLOB); INSERT INTO t(b) VALUES (randomblob(300))").unwrap();
            let (go, wait) = std::sync::mpsc::channel::<()>();
            thread::spawn(move || { let _ = wait.recv(); drop(c); });
            go.send(()).unwrap();
            let t = std::time::Instant::now();
            while t.elapsed() < Duration::from_nanos(after * 40) {}
            quit();
        }
        "small" => {
            let after: u64 = a[3].parse().unwrap();
            unsafe { LATE = a[4].parse().unwrap(); libc::atexit(late); }
            let hold = a.get(5).is_some_and(|x| x == "hold");
            let c = open(path).unwrap();
            c.execute_batch("CREATE TABLE IF NOT EXISTS t(id INTEGER PRIMARY KEY, b BLOB); INSERT INTO t(b) VALUES (randomblob(300))").unwrap();
            let c = Arc::new(Mutex::new(c));
            let d = Arc::clone(&c);
            thread::spawn(move || loop {
                let c = d.lock().unwrap();
                let _ = c.execute("UPDATE t SET b = randomblob(300) WHERE id = 1 + abs(random()) % (SELECT max(id) FROM t)", []);
                drop(c);
            });
            thread::sleep(Duration::from_micros(after));
            if hold { std::mem::forget(c.lock().unwrap()); }
            quit();
        }
        "write" => {
            let after: u64 = a[3].parse().unwrap(); // microseconds until the exit
            unsafe { LATE = a[4].parse().unwrap(); libc::atexit(late); }
            let hold = a.get(5).is_some_and(|x| x == "hold");
            let c = open(path).unwrap();
            c.execute_batch("CREATE TABLE IF NOT EXISTS t(id INTEGER PRIMARY KEY, b BLOB)").unwrap();
            let c = Arc::new(Mutex::new(c));
            let d = Arc::clone(&c);
            thread::spawn(move || loop {
                let mut c = d.lock().unwrap();
                let t = c.transaction().unwrap();
                t.execute("INSERT INTO t(b) VALUES (randomblob(60000))", []).unwrap();
                t.execute("UPDATE t SET b = randomblob(60000) WHERE id = (SELECT id FROM t ORDER BY random() LIMIT 1)", []).unwrap();
                t.commit().unwrap();
            });
            thread::sleep(Duration::from_micros(after));
            if hold { std::mem::forget(c.lock().unwrap()); }
            quit();
        }
        _ => {}
    }
}
fn quit() -> ! {
    if env::var("AT_ONCE").is_ok() { unsafe { libc::_exit(0) } }
    std::process::exit(0)
}
