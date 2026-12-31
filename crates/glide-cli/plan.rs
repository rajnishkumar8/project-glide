use glide_core::{Action, App};

pub const INSTRUCTION:&str="Return only a JSON array of 1 to 6 distinct step names in execution order. Allowed names: notepad (launch), calculator (launch), windows (list titles), foreground (inspect active window), focus (read focused control), ocr (read visible foreground window). All reads stay local. If the full task is unsupported return []. Task:\n";

pub fn parse(text: &str) -> Result<Vec<String>, String> {
    let steps: Vec<String> =
        serde_json::from_str(text).map_err(|_| "Expected a JSON list of actions.")?;
    if steps.is_empty()
        || steps.len() > 6
        || steps.iter().enumerate().any(|(i, s)| {
            steps[..i].contains(s) || (action(s).is_none() && s != "focus" && s != "ocr")
        })
    {
        return Err("Unsupported or repeated step. No actions taken.".into());
    }
    Ok(steps)
}

fn action(name: &str) -> Option<Action> {
    Some(match name {
        "notepad" => Action::OpenApp(App::Notepad),
        "calculator" => Action::OpenApp(App::Calculator),
        "windows" => Action::ListWindows,
        "foreground" => Action::InspectForeground,
        _ => return None,
    })
}

#[cfg(windows)]
pub fn execute(name: &str) -> Result<String, String> {
    use glide_core::{Engine, Mode, Outcome};
    use glide_platform_windows::{perception, WindowsDriver};
    match name {
        "ocr" => {
            return perception::read_screen().map_err(|_| {
                "Check Windows OCR languages and active window size (max 4096 per side).".into()
            })
        }
        "focus" => return perception::focused_control().map_err(|_| "Control unavailable.".into()),
        _ => {}
    }
    let step = action(name).ok_or("Unknown step")?;
    let engine = Engine::default();
    let token = engine.begin(if matches!(step, Action::OpenApp(_)) {
        Mode::Agent
    } else {
        Mode::Observe
    });
    match engine.dispatch(token, &step, &mut WindowsDriver) {
        Ok(Outcome::Windows(items)) => Ok(items
            .into_iter()
            .map(|w| w.title)
            .collect::<Vec<_>>()
            .join("\n")),
        Ok(Outcome::Foreground(Some(w))) => Ok(w.title),
        Ok(Outcome::AppStarted { process_id }) => {
            Ok(format!("Launch requested (PID {process_id})"))
        }
        _ => Err("Windows action unavailable.".into()),
    }
}

#[test]
fn validate_entire_plan_before_dispatch() {
    assert_eq!(
        parse(r#"["notepad","windows"]"#).unwrap(),
        ["notepad", "windows"]
    );
    for s in [
        "[]",
        "{}",
        r#"["ocr","cmd"]"#,
        r#"["calculator","calculator"]"#,
        r#"["windows",42]"#,
    ] {
        assert!(parse(s).is_err())
    }
}
