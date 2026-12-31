#[cfg(windows)]
mod mcp;
#[cfg(windows)]
#[path = "../plan.rs"]
#[allow(dead_code)]
mod plan;
#[cfg(windows)]
fn main() {
    use glide_core::{Action, App, Engine, Mode};
    use glide_platform_windows::WindowsDriver;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, action) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["mcp"] => return mcp::serve().expect("MCP stdio failed"),
        ["watch"] => return watch(),
        ["inspect"] => (Mode::Observe, Action::InspectForeground),
        ["windows"] => (Mode::Observe, Action::ListWindows),
        ["open", "notepad"] => (Mode::Agent, Action::OpenApp(App::Notepad)),
        ["open", "calculator"] => (Mode::Agent, Action::OpenApp(App::Calculator)),
        _ => { println!("Project Glide 0.3 — native Windows desktop assistant\nCommands: watch | inspect | windows | open notepad | open calculator"); return; }
    };
    let engine = Engine::default(); let session = engine.begin(mode); let mut driver = WindowsDriver;
    let result = engine.dispatch(session, &action, &mut driver); engine.stop();
    match result { Ok(outcome) => println!("{outcome:?}"), Err(err) => { eprintln!("{err:?}"); std::process::exit(1); } }
}
#[cfg(not(windows))]
fn main() { eprintln!("Project Glide: native adapter not implemented for this platform. Portable core tests are supported."); }

#[cfg(windows)]
fn watch() {
    use glide_core::{Action, Engine, Mode, Outcome};
    use glide_platform_windows::WindowsDriver;
    use std::{io, sync::mpsc, thread, time::Duration};

    let engine = Engine::default();
    let session = engine.begin(Mode::Observe);
    let (tx, rx) = mpsc::channel();
    println!("Watching foreground windows locally. Press Enter to stop.");
    thread::spawn(move || {
        let mut line = String::new();
        let _ = io::stdin().read_line(&mut line);
        let _ = tx.send(());
    });
    let mut driver = WindowsDriver;
    let mut previous = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            _ => break,
        }
        match engine.dispatch(session, &Action::InspectForeground, &mut driver) {
            Ok(Outcome::Foreground(current)) => {
                if previous != current {
                    match &current {
                        Some(info) => println!("{}  {}", info.process_id, info.title.escape_default()),
                        None => println!("No active window"),
                    }
                    previous = current;
                }
            }
            other => { eprintln!("Inspection failed: {other:?}"); break; }
        }
    }
    engine.stop();
    println!("Stopped.");
}
