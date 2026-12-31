#[cfg(windows)]
fn main() {
    use glide_core::{Action, App, Engine, Mode};
    use glide_platform_windows::WindowsDriver;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, action) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["inspect"] => (Mode::Observe, Action::InspectForeground),
        ["windows"] => (Mode::Observe, Action::ListWindows),
        ["open", "notepad"] => (Mode::Agent, Action::OpenApp(App::Notepad)),
        ["open", "calculator"] => (Mode::Agent, Action::OpenApp(App::Calculator)),
        _ => { println!("Project Glide 0.2 — native Windows foundation\nCommands: inspect | windows | open notepad | open calculator"); return; }
    };
    let engine = Engine::default(); let session = engine.begin(mode); let mut driver = WindowsDriver;
    let result = engine.dispatch(session, &action, &mut driver); engine.stop();
    match result { Ok(outcome) => println!("{outcome:?}"), Err(err) => { eprintln!("{err:?}"); std::process::exit(1); } }
}
#[cfg(not(windows))]
fn main() { eprintln!("Project Glide: native adapter not implemented for this platform. Portable core tests are supported."); }
