use std::sync::mpsc;

use super::super::*;

use file_oracle::Oracle;

const SNAPSHOT_LOG_BYTES: u64 = 3_000;

pub(super) fn spawn_observed(scratch: &Scratch, mode: OpenMode) -> Server {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "crash::observed::serve_with_oracle",
            "--ignored",
            "--nocapture",
        ])
        .env_clear()
        .env("TMPDIR", std::env::temp_dir())
        .env("TASKS_ORACLE_TEST", &scratch.0);
    Server::launch(command, scratch, SNAPSHOT_LOG_BYTES, mode)
}

#[test]
#[ignore = "subprocess of the concurrent kill tests"]
fn serve_with_oracle() {
    use engine::Served;
    use transport_http::{RunError, Settings, serve};

    let Some(path) = std::env::var_os("TASKS_ORACLE_TEST").map(PathBuf::from) else {
        return;
    };
    let directory = path.join("store");
    let compare = path.join("oracle");
    fs::create_dir_all(&compare).unwrap();
    let mode = if std::env::var_os("TASKS_CREATE_STORE").is_some() {
        OpenMode::CreateIfMissing
    } else {
        OpenMode::Existing
    };
    let (journal, oracle) = Oracle::open(
        &directory,
        &compare,
        mode,
        SNAPSHOT_LOG_BYTES,
        tasks::rebuild_snapshot,
    );
    let provider = tasks::drivers::FileProvider::new(directory.join("mail")).unwrap();
    let oracle = std::sync::Arc::new(std::sync::Mutex::new(oracle));
    let (stop, stopped) = tokio::sync::oneshot::channel();
    thread::scope(|scope| {
        let (handle, writer) =
            mpsc::sync_channel::<transport_http::WriterHandle<tasks::generated::App>>(1);
        let stop_file = path.join("stop-oracle-server");
        let control = scope.spawn(move || {
            let Ok(writer) = writer.recv() else { return };
            loop {
                let oracle = oracle.clone();
                let stopping = stop_file.exists();
                let observed = writer.run_shared(move |app, now, _| {
                    let mut oracle = oracle.lock().unwrap();
                    let previous = oracle.rollovers;
                    oracle.maintain(app, || app.snapshot().unwrap(), now);
                    if oracle.rollovers != previous {
                        eprintln!(
                            "replay oracle verified sequence {}",
                            app.sequences().durable
                        );
                    }
                    if stopping {
                        app.finish_journal().unwrap();
                        oracle.check_tail(app, &app.snapshot().unwrap());
                    }
                });
                match observed {
                    Ok(()) => {}
                    Err(RunError::Unavailable | RunError::Full) => {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    Err(error) => panic!("replay oracle lost the writer: {error}"),
                }
                if stopping {
                    let _ = stop.send(());
                    return;
                }
                thread::sleep(Duration::from_millis(40));
            }
        });
        serve(
            move |now, seed, entropy| tasks::start_with_journal(now, seed, entropy, Some(journal)),
            tasks::http(),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                drivers: vec![tasks::drivers::timing(), tasks::drivers::mail(provider)],
                on_listening: Box::new(move |address, writer| {
                    println!("Tasks listening on {address}");
                    handle.send(writer).unwrap();
                }),
                ..Settings::default()
            },
            async {
                let _ = stopped.await;
            },
        )
        .unwrap();
        control.join().unwrap();
    });
}
