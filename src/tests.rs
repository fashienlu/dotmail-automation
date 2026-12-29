use super::*;

fn db() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    c
}
fn gate() -> Gate {
    serde_json::from_str(include_str!("../examples/file-gate.json")).unwrap()
}
fn state(db: &Connection) -> String {
    db.query_row("SELECT state FROM tasks", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn stable_window_requires_fresh_observations() -> Result<()> {
    let mut c = db();
    let mut g = gate();
    g.hold_seconds = 10.;
    g.max_gap_seconds = 6.;
    add(&c, g, 0.)?;
    for (t, v) in [
        (1., Some(1.)),
        (6., None),
        (11., Some(1.)),
        (18., Some(1.)),
        (23., Some(1.)),
    ] {
        tick(&mut c, None, false, || t, |_| v)?;
        assert_eq!(state(&c), "waiting");
    }
    tick(&mut c, None, false, || 28., |_| Some(1.))?;
    assert_eq!(state(&c), "ready");
    tick(&mut c, None, false, || 29., |_| Some(85.))?;
    assert_eq!(state(&c), "waiting");
    tick(&mut c, None, false, || 3600., |_| panic!("expired"))?;
    assert_eq!(state(&c), "expired");
    assert_eq!(
        c.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i32>(0))?,
        4
    );
    Ok(())
}

#[test]
fn restart_preserves_claim_and_releases_files() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("state.sqlite");
    {
        let mut c = Connection::open(&path)?;
        c.execute_batch(include_str!("schema.sql"))?;
        add(&c, gate(), 0.)?;
        assert!(tick(&mut c, Some("demo-ready"), true, || 1., |_| Some(2.))?.is_some());
    }
    let mut c = Connection::open(path)?;
    assert_eq!(state(&c), "sending");
    assert!(tick(&mut c, Some("demo-ready"), true, || 2., |_| panic!())?.is_none());
    drop(c);
    temp.close()?;
    Ok(())
}

#[test]
fn ambiguous_and_accepted_never_repeat() -> Result<()> {
    for accepted in [false, true] {
        let mut c = db();
        let mut g = gate();
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("sample");
        fs::write(&path, "1")?;
        g.source = Source::NumberFile { path };
        add(&c, g, epoch())?;
        let result = dispatch(&mut c, "demo-ready", |_, body| {
            assert!(body.contains("demo-ready:r1"));
            ensure!(accepted);
            Ok("synthetic".into())
        });
        assert_eq!(result.is_ok(), accepted);
        assert_eq!(state(&c), if accepted { "accepted" } else { "unknown" });
        dispatch(&mut c, "demo-ready", |_, _| panic!())?;
    }
    Ok(())
}

#[test]
fn invalid_config_and_interval() {
    let mut c = db();
    let mut g = gate();
    g.id = "../bad".into();
    assert!(add(&c, g, 0.).is_err());
    assert!(watch(&mut c, 0., 1.).is_err());
    assert!(watch(&mut c, 1., f64::NAN).is_err());
}

#[test]
fn cancel_is_terminal() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let db = temp.path().join("tasks.sqlite");
    for args in [
        vec!["cli", "add", "examples/file-gate.json"],
        vec!["cli", "cancel", "demo-ready"],
        vec!["cli", "event", "demo-ready"],
    ] {
        let mut cli = Cli::try_parse_from(args)?;
        cli.db = db.clone();
        run(cli)?;
    }
    assert_eq!(state(&Connection::open(db)?), "cancelled");
    Ok(())
}

#[test]
fn legacy_database_and_fresh_revalidation() -> Result<()> {
    // The legacy runtime created this exact tasks table before event triggers were added.
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("legacy.sqlite");
    let sample_path = temp.path().join("value.txt");
    fs::write(&sample_path, "70")?;
    let mut g = gate();
    g.hold_seconds = 10.;
    g.max_gap_seconds = 6.;
    g.source = Source::NumberFile { path: sample_path };
    {
        let c = Connection::open(&path)?;
        c.execute_batch("CREATE TABLE tasks (
id TEXT PRIMARY KEY, config TEXT NOT NULL, expires REAL NOT NULL,
state TEXT NOT NULL DEFAULT 'waiting', first_ok REAL, last_sample REAL,
value REAL, event_id TEXT, receipt TEXT)")?;
        c.execute("INSERT INTO tasks(id,config,expires,state,first_ok,last_sample,value) VALUES(?,?,?,'waiting',1,6,70)", params![g.id, serde_json::to_string(&g)?, 100.])?;
    }
    let mut c = Connection::open(path)?;
    c.execute_batch(include_str!("schema.sql"))?;
    assert_eq!(state(&c), "waiting");
    tick(&mut c, None, false, || 11., sample)?;
    assert_eq!(state(&c), "ready");
    assert!(tick(&mut c, Some("demo-ready"), true, || 30., sample)?.is_none());
    assert_eq!(state(&c), "waiting");
    tick(&mut c, None, false, || 35., sample)?;
    tick(&mut c, None, false, || 40., sample)?;
    assert_eq!(state(&c), "ready");
    assert!(tick(&mut c, Some("demo-ready"), true, || 41., |_| Some(90.))?.is_none());
    assert_eq!(state(&c), "waiting");
    Ok(())
}

#[test]
fn number_file_bounds_and_validation() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("value");
    let source = Source::NumberFile { path: path.clone() };
    assert_eq!(sample(&source), None);
    fs::write(&path, "\u{feff}70")?;
    assert_eq!(sample(&source), Some(70.));
    fs::write(&path, "NaN")?;
    assert_eq!(sample(&source), None);
    fs::write(&path, "9".repeat(129))?;
    assert_eq!(sample(&source), None);
    Ok(())
}

#[cfg(windows)]
#[test]
fn windows_commit_measurement_is_in_bounds() {
    assert!((0.0..=100.0).contains(&commit().expect("Windows commit sensor")));
}
