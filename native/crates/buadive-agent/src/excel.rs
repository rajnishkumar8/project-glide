//! Verify populated rectangular tables in the active desktop Excel workbook.
//! No cell text, workbook names or user prompts are sent to the child.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Table {
    rows: usize,
    cols: usize,
    formulas: bool,
}

fn count(text: &str) -> Option<usize> {
    match text {
        "ten" => Some(10),
        "hundred" => Some(100),
        _ => text.parse::<usize>().ok().filter(|n| *n > 0),
    }
}

impl Table {
    pub(crate) fn requested(goal: &str) -> Option<Self> {
        let lower = goal.to_ascii_lowercase().replace("one hundred ", "100 ").replace("a hundred ", "100 ");
        if !["sample", "populate", "fill", "create", "data", "generate", "table", "formula"].iter()
            .any(|v| lower.contains(v)) { return None; }
        let words: Vec<_> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let mut rows = None;
        let mut cols = None;
        for pair in words.windows(2) {
            match pair[1] {
                "row" | "rows" => rows = count(pair[0]),
                "column" | "columns" | "cols" => cols = count(pair[0]),
                _ => {}
            }
        }
        Some(Self { rows: rows?, cols: cols?, formulas: words.iter().any(|w| matches!(*w,"formula"|"formulas"))
            && !lower.contains("no formula") && !lower.contains("without formula") })
    }

    fn check(&self, result: &str) -> Result<(), String> {
        let counts: Vec<_> = result.split_whitespace().map(str::parse::<usize>)
            .collect::<Result<_, _>>().map_err(|_| "Invalid Excel range response".to_owned())?;
        let [rows, cols, filled, formulas] = counts.as_slice() else {
            return Err("Missing Excel range counts".into());
        };
        if *rows < self.rows || *cols < self.cols || Some(*filled) != self.rows.checked_mul(self.cols)
            || (self.formulas && *formulas == 0) {
            return Err(format!("Excel reports {rows} rows, {cols} columns, {filled} populated cells and {formulas} detected formulas. Need {} rows by {} columns{}.",
                self.rows, self.cols, if self.formulas { " with formulas" } else { "" }));
        }
        Ok(())
    }

    pub(crate) async fn verify(self, hwnd: isize) -> Result<(), String> {
        let unavailable = || "Could not verify the active Excel range. Check the workbook and sheet.".to_owned();
        let mut cmd = tokio::process::Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", include_str!("excel_check.ps1")])
            .creation_flags(0x0800_0000).kill_on_drop(true)
            .env("GLIDE_EXCEL_HWND", hwnd.to_string()).env("GLIDE_EXCEL_ROWS", self.rows.to_string())
            .env("GLIDE_EXCEL_COLS", self.cols.to_string())
            .env("GLIDE_EXCEL_FORMULAS", if self.formulas { "1" } else { "0" });
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), cmd.output())
            .await.map_err(|_| unavailable())?.map_err(|_| unavailable())?;
        if !result.status.success() { return Err(unavailable()); }
        self.check(&String::from_utf8_lossy(&result.stdout))
    }
}

#[test]
fn rejects_tiny_samples_holes_and_missing_formulas() {
    let t = Table::requested("In 10 columns and 100 rows populate sample data and put formulas on it").unwrap();
    for bad in ["6 4 0 0", "100 10 998 1", "100 10 1000 0", "error"] {
        assert!(t.check(bad).is_err());
    }
    assert!(t.check("100 10 1000 99").is_ok());
    assert!(Table::requested("Open Excel").is_none());
}
