//! Portable policy and feedback for one reviewed decision at a time.
use crate::input::{Gesture, Point, Region, Request, Risk};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub color: String,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "tool", deny_unknown_fields)]
pub enum Tool {
    Foreground { contains: String },
    Windows { contains: String },
    Focus { contains: String },
    Ocr { contains: String },
    Notepad {},
    Calculator {},
    PageUp {},
    PageDown {},
    Paint { paths: Vec<Path> },
    Done {},
    Blocked {},
}
impl Tool {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Foreground { .. } => "foreground",
            Self::Windows { .. } => "windows",
            Self::Focus { .. } => "focus",
            Self::Ocr { .. } => "ocr",
            Self::Notepad {} => "notepad",
            Self::Calculator {} => "calculator",
            Self::PageUp {} => "page_up",
            Self::PageDown {} => "page_down",
            Self::Paint { .. } => "paint",
            Self::Done {} => "done",
            Self::Blocked {} => "blocked",
        }
    }
    pub fn risk(&self) -> Risk {
        match self {
            Self::Notepad {} | Self::Calculator {} | Self::Ocr { .. } => Risk::NeedsReview,
            Self::Paint { .. } => Risk::Edit,
            _ => Risk::View,
        }
    }
    pub fn check(&self) -> Option<&str> {
        match self {
            Self::Foreground { contains }
            | Self::Windows { contains }
            | Self::Focus { contains }
            | Self::Ocr { contains } => Some(contains),
            _ => None,
        }
    }
    pub fn layout(&self, area: Region) -> Result<Vec<Path>, &'static str> {
        let Self::Paint { paths } = self else {
            return Err("Wrong capability");
        };
        let [l, t, r, b] = area.0;
        if !(1..=96).contains(&paths.len())
            || paths.iter().map(|p| p.points.len()).sum::<usize>() > 2048
            || area.0.iter().any(|i| i.unsigned_abs() > 100_000)
            || l >= r
            || t >= b
        {
            return Err("Invalid target or path budget");
        }
        let mut budget = 0;
        let mut scaled = Vec::new();
        for p in paths {
            let valid = |gesture| {
                Request {
                    pid: 1,
                    area,
                    gesture,
                }
                .valid()
            };
            if !valid(Gesture::Palette(p.color.clone()))
                || p.points.iter().flatten().any(|v| !(0..=1000).contains(v))
            {
                return Err("Invalid color or coordinates");
            }
            let points: Vec<_> = p
                .points
                .iter()
                .map(|[x, y]| [l + x * (r - l - 1) / 1000, t + y * (b - t - 1) / 1000])
                .collect();
            if !valid(Gesture::Stroke(points.clone())) {
                return Err("Invalid stroke");
            }
            budget += crate::input::samples(&points).count();
            if budget > 12000 {
                return Err("Input budget exceeded");
            }
            scaled.push(Path {
                color: p.color.clone(),
                points,
            });
        }
        Ok(scaled)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub purpose: String,
    pub action: Tool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    Observed,
    Matched,
    Missing,
    Verified,
    Failed,
}
impl Evidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::Observed => "observed locally",
            Self::Matched => "matched",
            Self::Missing => "not found",
            Self::Verified => "verified",
            Self::Failed => "failed",
        }
    }
}
impl Decision {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.purpose.trim().is_empty()
            || self.purpose.len() > 300
            || self.purpose.chars().any(char::is_control)
        {
            return Err("Invalid step description");
        }
        if let Some(needle) = self.action.check() {
            if needle.len() > 128
                || needle.chars().any(char::is_control)
                || (!needle.is_empty() && needle.trim().is_empty())
            {
                return Err("Invalid check");
            }
        }
        if matches!(self.action, Tool::Paint { .. }) {
            self.action.layout(Region([0, 0, 1001, 1001]))?;
        }
        Ok(())
    }
    pub fn assess_read(&self, value: &str) -> Evidence {
        let Some(needle) = self.action.check() else {
            return Evidence::Failed;
        };
        if value.trim().is_empty() {
            Evidence::Failed
        } else if needle.is_empty() {
            Evidence::Observed
        } else if value.to_lowercase().contains(&needle.to_lowercase()) {
            Evidence::Matched
        } else {
            Evidence::Missing
        }
    }
}
#[derive(Default, Debug)]
pub struct Task {
    goal: String,
    history: Vec<(Decision, Evidence)>,
}
impl Task {
    pub fn reset(&mut self, goal: &str) {
        self.goal = goal.into();
        self.history.clear()
    }
    pub fn goal(&self) -> &str {
        &self.goal
    }
    pub fn history(&self) -> &[(Decision, Evidence)] {
        &self.history
    }
    pub fn review(&self, d: &Decision) -> Result<(), &'static str> {
        d.validate()?;
        if self.goal.trim().is_empty() {
            return Err("Empty goal");
        }
        if matches!(d.action, Tool::Blocked {}) {
            return Ok(());
        }
        if matches!(d.action, Tool::Done {}) {
            return match self.history.last() {
                Some((_, Evidence::Observed | Evidence::Verified | Evidence::Matched)) => Ok(()),
                _ => Err("No successful observation supports completion"),
            };
        }
        if self.history.len() >= 8 {
            return Err("Step limit reached");
        }
        if self.history.iter().any(|(prev, outcome)| {
            prev.action == d.action
                && d.action.check().is_none()
                && (!matches!(d.action, Tool::PageUp {} | Tool::PageDown {})
                    || *outcome != Evidence::Verified)
        }) {
            return Err("Repeated side effect refused");
        }
        if self
            .history
            .last()
            .is_some_and(|(prev, _)| prev.action == d.action)
        {
            return Err("No progress. Change the next action");
        }
        Ok(())
    }
    pub fn record(&mut self, d: Decision, result: Evidence) -> Result<(), &'static str> {
        self.review(&d)?;
        if matches!(d.action, Tool::Done {} | Tool::Blocked {}) {
            return Err("Terminal decision is not an action");
        }
        self.history.push((d, result));
        Ok(())
    }
}
