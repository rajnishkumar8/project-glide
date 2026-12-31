use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

fn reply(req: Value, mut review: impl FnMut(String) -> bool) -> Option<Value> {
    let id = req.get("id")?;
    let result = match req["method"].as_str()? {
        "initialize" => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"glide","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":[{
            "name":"propose_desktop_plan",
            "description":"Show a plan in Glide on Windows for explicit user review. No results or desktop data returned.",
            "inputSchema":{"type":"object","properties":{"steps":{"type":"array","items":{"type":"string","enum":["notepad","calculator","windows","focus","foreground","ocr"]},"uniqueItems":true,"minItems":1,"maxItems":6}},"required":["steps"],"additionalProperties":false}
        }]}),
        "tools/call" if req["params"]["name"] == "propose_desktop_plan" => {
            let steps = req["params"]["arguments"]["steps"].to_string();
            let ok = super::plan::parse(&steps).is_ok() && review(steps);
            let message = if ok {
                "Sent for review only. Execution is unconfirmed."
            } else {
                "Invalid plan, review already open or Glide unavailable."
            };
            json!({"isError":!ok,"content":[{"type":"text","text":message}]})
        }
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method or tool"}}),
            )
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

pub fn serve() -> io::Result<()> {
    use std::process::{Child, Command, Stdio};
    let exe = std::env::current_exe()?.with_file_name("glide.exe");
    let mut child: Option<Child> = None;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = Vec::new();
        let n = input.by_ref().take(65537).read_until(b'\n', &mut line)?;
        if n == 0 || n > 65536 {
            return Ok(());
        }
        let Ok(req) = serde_json::from_slice(&line) else {
            continue;
        };
        if let Some(response) = reply(req, |steps| {
            if child
                .as_mut()
                .is_some_and(|c| !matches!(c.try_wait(), Ok(Some(_))))
            {
                return false;
            }
            child = Command::new(&exe)
                .args(["--review", &steps])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();
            child.is_some()
        }) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
}

#[test]
fn only_valid_requests_reach_review() {
    let request = |steps: Value| json!({"id":7,"method":"tools/call","params":{"name":"propose_desktop_plan","arguments":{"steps":steps}}});
    assert!(reply(request(json!(["shell"])), |_| panic!()).unwrap()["result"]["isError"] == true);
    assert!(reply(request(json!(["windows"])), |_| true).unwrap()["result"]["isError"] == false);
    assert!(reply(json!({"method":"notifications/initialized"}), |_| panic!()).is_none());
}
