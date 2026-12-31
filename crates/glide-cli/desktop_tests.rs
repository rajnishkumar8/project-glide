use super::*;
#[test]
fn response_limits_and_shape() {
    assert_eq!(
        decode(&br#"{"choices":[{"message":{"content":"hello"}}]}"#[..]),
        Ok("hello".into())
    );
    assert!(decode(&b"{}"[..]).is_err());
    assert!(decode(&b"bad"[..]).is_err());
    assert_eq!(decode(std::io::repeat(0)), Err("Response too large"));
}
#[test]
fn hosted_routes_require_opt_in() {
    for service in [1, 2] {
        let client = Client {
            endpoint: String::new(),
            service,
            key: String::new(),
        };
        assert_eq!(
            ask(client, "demo".into(), "hello".into(), false).unwrap_err(),
            "Request blocked by routing policy"
        );
    }
}
#[test]
fn stop_discards_late_responses() {
    let (tx, rx) = mpsc::channel();
    let mut app = Glide::default();
    app.pending.push(("demo", rx));
    app.stop();
    assert!(tx.send(Ok("late".into())).is_err());
}
#[test]
fn private_endpoints() {
    assert!(endpoint("http://127.0.0.1:8080/v1/chat/completions").is_ok());
    for invalid in [
        "http://example.com",
        "https://key@example.com",
        "file:///tmp",
        "https://host/?token=foo",
    ] {
        assert!(endpoint(invalid).is_err());
    }
}
#[test]
fn comparison_deduplicates() {
    let mut app = Glide::default();
    app.accounts[0].selected = true;
    app.accounts[2].selected = true;
    assert_eq!(app.recipients(), [0, 2]);
}
#[cfg(windows)]
#[test]
fn stop_drops_delayed_desktop_work() {
    let mut app = Glide::default();
    for _ in 0..100 {
        app.start(vec!["windows".into(), "foreground".into()]);
        let signal = app.run.as_ref().unwrap().stop.clone();
        let started = std::time::Instant::now();
        app.stop();
        assert!(signal.cancelled());
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(app.run.is_none());
    }
}

#[test]
fn provider_sees_check_results_and_changes_course_without_desktop_text() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/v1/chat/completions",
        listener.local_addr().unwrap()
    );
    let server = std::thread::spawn(move || {
        for _ in 0..3 {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut length = 0;
            loop {
                let mut header = String::new();
                assert!(reader.read_line(&mut header).unwrap() > 0);
                if header.trim().is_empty() {
                    break;
                }
                if let Some(n) = header.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap()
                }
            }
            let mut bytes = vec![0; length];
            reader.read_exact(&mut bytes).unwrap();
            let body: Value = serde_json::from_slice(&bytes).unwrap();
            let prompt = body["messages"][0]["content"].as_str().unwrap();
            assert!(!prompt.contains("PRIVATE"));
            let state: Value =
                serde_json::from_str(prompt.strip_prefix(plan::INSTRUCTION).unwrap()).unwrap();
            let action = match state["history"]
                .as_array()
                .unwrap()
                .last()
                .map(|v| v["result"].as_str().unwrap())
            {
                None => json!({"tool":"foreground","contains":"report"}),
                Some("not found") => json!({"tool":"windows","contains":"report"}),
                Some("matched") => json!({"tool":"done"}),
                _ => panic!("unexpected outcome"),
            };
            let message = json!({"action":action,"purpose":"Find the report"}).to_string();
            let data = json!({"choices":[{"message":{"content":message}}]}).to_string();
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",data.len(),data).unwrap();
        }
    });
    let mut task = Task::default();
    task.reset("Is my report open?");
    for expected in ["foreground", "windows", "done"] {
        let response = ask(
            Client {
                service: 3,
                key: String::new(),
                endpoint: url.clone(),
            },
            "mock".into(),
            plan::prompt(&task),
            true,
        )
        .unwrap();
        let d = plan::decide(&task, &response).unwrap();
        assert_eq!(d.action.name(), expected);
        if expected != "done" {
            let observation = if expected == "foreground" {
                "PRIVATE"
            } else {
                "PRIVATE Report"
            };
            let result = d.assess_read(observation);
            task.record(d, result).unwrap();
        }
    }
    server.join().unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "interactive Windows desktop, launches Calculator if needed"]
fn reviewed_feedback_on_windows() {
    let mut app = Glide::default();
    app.planning = true;
    app.prompt = "Check Calculator and open it if absent".into();
    app.task.reset(&app.prompt);
    for _ in 0..3 {
        // Substitute a deterministic policy only at the provider response boundary.
        let tool = match app.task.history().last().map(|(_, e)| *e) {
            None => json!({"tool":"foreground","contains":"Calculator"}),
            Some(Evidence::Missing | Evidence::Matched) => json!({"tool":"calculator"}),
            Some(Evidence::Verified) => json!({"tool":"done"}),
            other => panic!("unexpected evidence {other:?}"),
        };
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(
            json!({"purpose":"Check Calculator","action":tool}).to_string()
        ))
        .unwrap();
        app.pending.push(("mock", rx));
        app.poll();
        assert!(app.run.is_none());
        if tool["tool"] == "done" {
            assert!(app.next_action.is_none());
            assert!(app.status.contains("reports done"));
            return;
        }
        let d = app.next_action.take().unwrap();
        app.start(vec![d.action.name().to_owned()]);
        let run = app.run.as_mut().unwrap();
        run.decision = Some(d);
        run.next = std::time::Instant::now();
        let started = std::time::Instant::now();
        while app.run.is_some() {
            app.tick();
            assert!(started.elapsed() < Duration::from_secs(7));
            std::thread::sleep(Duration::from_millis(20));
        }
        println!(
            "{:?}",
            app.task.history().last().map(|(d, e)| (d.action.name(), e))
        );
    }
    panic!("No supported completion")
}

#[test]
fn invalid_or_replayed_proposals_are_denied() {
    let mut task = Task::default();
    task.reset("Open a text editor");
    let proposal = |action: Value| json!({"purpose":"test","action":action}).to_string();
    for bad in [
        json!({"tool":"shell"}),
        json!({"tool":"notepad","args":"x"}),
        json!({"tool":"done"}),
        json!({"tool":"paint","paths":[{"color":"Green","points":[[0,0],[1001,0]]}]}),
    ] {
        assert!(plan::decide(&task, &proposal(bad)).is_err());
    }
    let launch = proposal(json!({"tool":"notepad"}));
    task.record(plan::decide(&task, &launch).unwrap(), Evidence::Failed)
        .unwrap();
    assert!(plan::decide(&task, &launch).is_err());
    assert!(plan::decide(&task, &proposal(json!({"tool":"done"}))).is_err());
    task.reset("New instruction");
    assert!(task.history().is_empty());
}

#[test]
fn concurrent_replies_keep_source_and_never_run() {
    let mut app = Glide::default();
    let (a, ra) = mpsc::channel();
    let (b, rb) = mpsc::channel();
    app.pending = vec![("one", ra), ("two", rb)];
    b.send(Ok("second".into())).unwrap();
    app.poll();
    assert_eq!(app.pending.len(), 1);
    a.send(Ok("[\"calculator\"]".into())).unwrap();
    app.poll();
    assert!(app.answer.starts_with("two\nsecond"));
    assert!(app.answer.contains("one\n"));
    assert!(app.proposal.is_empty());
}
