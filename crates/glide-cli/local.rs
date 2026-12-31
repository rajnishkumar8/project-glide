//! Offline intents are exact so a longer request cannot accidentally trigger a partial action.
use glide_core::agent::{Decision, Evidence, Tool};
use glide_core::input::Stop;

pub fn parse(text: &str) -> Option<Decision> {
    let normalized = text.trim().to_lowercase();
    let action = match normalized.as_str() {
        "open calculator" => Tool::Calculator {},
        "open notepad" => Tool::Notepad {},
        "scroll down" | "page down" => Tool::PageDown {},
        "scroll up" | "page up" => Tool::PageUp {},
        "read screen" | "read active window" => Tool::Ocr {
            contains: String::new(),
        },
        "list windows" => Tool::Windows {
            contains: String::new(),
        },
        "inspect focus" => Tool::Focus {
            contains: String::new(),
        },
        _ => {
            let term = normalized.strip_prefix("find on screen:")?.trim();
            if term.is_empty() {
                return None;
            }
            Tool::Ocr {
                contains: term.to_string(),
            }
        }
    };
    let d = Decision {
        purpose: text.trim().to_string(),
        action,
    };
    d.validate().ok()?;
    Some(d)
}

pub fn run(d: &Decision, stop: Stop) -> Result<(String, Evidence), String> {
    let search = matches!(&d.action,Tool::Ocr{contains} if !contains.is_empty());
    if !search {
        return super::plan::perform(d, stop);
    }
    use glide_core::{Action, Engine, Mode, Outcome};
    use glide_platform_windows::WindowsDriver;
    let gate = Engine::default();
    let token = gate.begin(Mode::Observe);
    let target = || match gate.dispatch(token, &Action::InspectForeground, &mut WindowsDriver) {
        Ok(Outcome::Foreground(Some(w))) => Ok(w),
        _ => Err("No active window".to_string()),
    };
    let initial = target()?;
    for page in 1..=4 {
        if target()? != initial || stop.cancelled() {
            return Err("Target changed or stopped".into());
        }
        let (_, result) = super::plan::perform(d, stop.clone())?;
        if target()? != initial {
            return Err("Target changed".into());
        }
        if result == Evidence::Matched {
            return Ok((
                format!("Found on view {page}. The matching page is still visible."),
                result,
            ));
        }
        if result != Evidence::Missing {
            return Err("No readable text".into());
        }
        if page < 4 {
            super::plan::perform(
                &Decision {
                    purpose: "Move one page".into(),
                    action: Tool::PageDown {},
                },
                stop.clone(),
            )?;
        }
    }
    Ok(("No match in four views.".into(), Evidence::Missing))
}
#[test]
fn exact_local_scope() {
    assert!(parse("OPEN CALCULATOR").is_some());
    assert!(parse("open calculator then send results").is_none());
    assert!(parse("find on screen: ").is_none());
    assert!(parse("find on screen: Quarterly forecast").is_some());
}
