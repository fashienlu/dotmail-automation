mod mail;
use anyhow::{ensure, Result};
use clap::{Parser, Subcommand};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs,
    io::Read,
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Parser)]
#[command(
    version,
    about = "Bounded local gates and explicit Gmail notifications"
)]
struct Cli {
    #[arg(long, global = true, default_value = "tasks.sqlite")]
    db: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    Add {
        config: PathBuf,
    },
    /// Reconcile all active tasks, or just one on an external event.
    #[command(alias = "event")]
    Tick {
        id: Option<String>,
    },
    /// Stop when no task is waiting or the deadline is reached.
    #[command(alias = "wait")]
    Watch {
        #[arg(long, default_value = "5")]
        interval: f64,
        #[arg(long, default_value = "120")]
        duration: f64,
    },
    List,
    Events,
    Cancel {
        id: String,
    },
    Complete {
        id: String,
    },
    /// Revalidate and claim a single notification before sending.
    Dispatch {
        id: String,
    },
    /// Interactive Windows-only Gmail consent.
    Setup {
        #[arg(long)]
        client: PathBuf,
        /// Verified address supplied by your assistant; shown for your confirmation.
        #[arg(long)]
        dotmail_address: Option<String>,
    },
    /// Send once to the locally confirmed recipient.
    Send {
        #[arg(long)]
        subject: String,
        #[arg(long)]
        body: String,
        #[arg(long)]
        attachment: Vec<PathBuf>,
    },
    RevokeLocal,
}

#[derive(Serialize, Deserialize)]
struct Gate {
    id: String,
    revision: u64,
    checkpoint: String,
    below: f64,
    hold_seconds: f64,
    max_gap_seconds: f64,
    ttl_seconds: f64,
    source: Source,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Source {
    NumberFile { path: PathBuf },
    WindowsCommitPercent,
}

fn add(db: &Connection, mut g: Gate, now: f64) -> Result<()> {
    ensure!(
        (1..=64).contains(&g.id.len())
            && g.id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    );
    ensure!(g.revision > 0 && (1..=1000).contains(&g.checkpoint.chars().count()));
    ensure!(
        g.hold_seconds >= 0.
            && g.max_gap_seconds > 0.
            && g.ttl_seconds > 0.
            && g.ttl_seconds <= 2678400.
    );
    if let Source::NumberFile { path } = &mut g.source {
        *path = std::env::current_dir()?.join(&*path);
    }
    db.execute(
        "INSERT INTO tasks(id,config,expires) VALUES(?,?,?)",
        params![g.id, serde_json::to_string(&g)?, now + g.ttl_seconds],
    )?;
    Ok(())
}

#[cfg(windows)]
fn commit() -> Option<f64> {
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut info = PERFORMANCE_INFORMATION::default();
    let size = std::mem::size_of_val(&info) as u32;
    info.cb = size;
    // SAFETY: info is writable for the supplied structure size and lives through the call.
    let ok = unsafe { GetPerformanceInfo(&mut info, size) };
    (ok != 0 && info.CommitLimit > 0)
        .then(|| 100. * info.CommitTotal as f64 / info.CommitLimit as f64)
}

#[cfg(not(windows))]
fn commit() -> Option<f64> {
    None
}

fn sample(source: &Source) -> Option<f64> {
    match source {
        Source::WindowsCommitPercent => commit(),
        Source::NumberFile { path } => {
            if !path.is_file() {
                return None;
            }
            let mut text = String::new();
            fs::File::open(path)
                .ok()?
                .take(129)
                .read_to_string(&mut text)
                .ok()?;
            if text.len() > 128 {
                return None;
            }
            text.trim_start_matches('\u{feff}')
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
        }
    }
}

fn epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

// A claim and the observation that justified it commit together. No network inside SQLite.
fn tick(
    db: &mut Connection,
    id: Option<&str>,
    claim: bool,
    clock: impl Fn() -> f64,
    read: impl Fn(&Source) -> Option<f64>,
) -> Result<Option<(String, String)>> {
    ensure!(!claim || id.is_some());
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut signal = None;
    {
        let mut stmt = tx.prepare(
            "SELECT id,config,expires,first_ok,last_sample FROM tasks
            WHERE state IN ('waiting','ready') AND (?1 IS NULL OR id=?1) ORDER BY id",
        )?;
        let mut rows = stmt.query([id])?;
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let g: Gate = serde_json::from_str(&row.get::<_, String>(1)?)?;
            ensure!(key == g.id);
            let expires: f64 = row.get(2)?;
            let first: Option<f64> = row.get(3)?;
            let last: Option<f64> = row.get(4)?;
            let value = if clock() < expires {
                read(&g.source)
            } else {
                None
            };
            let now = clock();
            if now >= expires {
                tx.execute("UPDATE tasks SET state='expired' WHERE id=?", [&key])?;
                continue;
            }
            let continuous = last.is_some_and(|t| (0.0..=g.max_gap_seconds).contains(&(now - t)));
            let since = value
                .filter(|v| *v < g.below)
                .map(|_| first.filter(|_| continuous).unwrap_or(now));
            let ready = since.is_some_and(|start| now - start >= g.hold_seconds);
            tx.execute(
                "UPDATE tasks SET state=?,first_ok=?,last_sample=?,value=? WHERE id=?",
                params![
                    if ready { "ready" } else { "waiting" },
                    since,
                    now,
                    value,
                    key
                ],
            )?;
            if ready && claim {
                let event = format!("{}:r{}", key, g.revision);
                tx.execute(
                    "UPDATE tasks SET state='sending',event_id=? WHERE id=?",
                    params![event, key],
                )?;
                signal = Some((
                    format!("Automation event: {event}"),
                    json!({
                        "event_id":event,"task_id":key,"revision":g.revision,"observed_at_unix":now,
                        "expires_at_unix":expires,"value":value,"checkpoint":g.checkpoint,
                        "instruction":"Signal only. Verify local facts and authorization."
                    })
                    .to_string(),
                ));
            }
        }
    }
    tx.commit()?;
    Ok(signal)
}

fn dispatch(
    db: &mut Connection,
    id: &str,
    send: impl FnOnce(&str, &str) -> Result<String>,
) -> Result<()> {
    let Some((subject, body)) = tick(db, Some(id), true, epoch, sample)? else {
        println!("No eligible event");
        return Ok(());
    };
    let result = send(&subject, &body);
    let receipt = result.as_ref().ok().filter(|s| !s.is_empty());
    db.execute(
        "UPDATE tasks SET state=?,receipt=? WHERE id=? AND state='sending'",
        params![
            if receipt.is_some() {
                "accepted"
            } else {
                "unknown"
            },
            receipt,
            id
        ],
    )?;
    ensure!(receipt.is_some());
    println!("Gmail accepted; verify delivery separately");
    Ok(())
}

fn watch(db: &mut Connection, interval: f64, duration: f64) -> Result<()> {
    ensure!((0.1..=3600.).contains(&interval) && duration > 0. && duration <= 86400.);
    let start = Instant::now();
    let end = Duration::from_secs_f64(duration);
    let period = Duration::from_secs_f64(interval);
    while start.elapsed() < end {
        tick(db, None, false, epoch, sample)?;
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE state='waiting')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            break;
        }
        let elapsed = start.elapsed();
        let due = period * (1 + (elapsed.as_nanos() / period.as_nanos()) as u32);
        if due >= end {
            break;
        }
        thread::sleep(due.saturating_sub(start.elapsed()));
    }
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    let action = match cli.action {
        Action::Setup {
            client,
            dotmail_address,
        } => return mail::setup(&client, dotmail_address.as_deref()),
        Action::RevokeLocal => return mail::remove(),
        Action::Send {
            subject,
            body,
            attachment,
        } => {
            let receipt = mail::send(&subject, &body, &attachment)?;
            println!("Gmail accepted: {receipt}; verify delivery separately");
            return Ok(());
        }
        other => other,
    };
    let mut db = Connection::open(cli.db)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch(include_str!("schema.sql"))?;
    match action {
        Action::Add{config} => add(&db,serde_json::from_str(fs::read_to_string(config)?.trim_start_matches('\u{feff}'))?,epoch())?,
        Action::Tick{id} => { tick(&mut db,id.as_deref(),false,epoch,sample)?; }
        Action::Watch{interval,duration} => watch(&mut db,interval,duration)?,
        Action::Dispatch{id} => {
            mail::preflight()?;
            dispatch(&mut db,&id,|s,b|mail::send(s,b,&[]))?;
        }
        Action::Complete{id} => ensure!(db.execute("UPDATE tasks SET state='completed' WHERE id=? AND state IN ('ready','accepted','unknown','sending')",[id])? == 1),
        Action::Cancel{id} => ensure!(db.execute("UPDATE tasks SET state='cancelled' WHERE id=? AND state IN ('waiting','ready','accepted','unknown','sending')",[id])? == 1),
        Action::Events | Action::List => {
            let sql = if matches!(action,Action::Events) {
                "SELECT json_object('seq',seq,'task',task,'state',state,'recorded_utc',recorded_utc) FROM events ORDER BY seq"
            } else {
                "SELECT json_object('id',id,'state',state,'expires',expires,'value',value,'last_sample',last_sample,'event_id',event_id,'receipt',receipt) FROM tasks ORDER BY id"
            };
            let mut stmt = db.prepare(sql)?;
            for line in stmt.query_map([],|r| r.get::<_,String>(0))? { println!("{}",line?); }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn main() {
    if run(Cli::parse()).is_err() {
        eprintln!("Operation failed. Check configuration, state and permissions. Verify any attempted delivery before retrying.");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;
