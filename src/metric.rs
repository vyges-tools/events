//! Results an engine reports at the end of a stage: wire length, overflow, cells moved, markers. ORFS keeps
//! the same kind of record per stage (`report_metrics`, read into one JSON per run); a flow's results guard
//! reads these lines instead of each engine's wording.
//!
//! ```no_run
//! vyges_events::metric::metric("vyges-grt", "global_route", &[("wirelength_um", 42933.0), ("overflow", 0.0)]);
//! ```
//!
//! One `info` event with code `VYGES-METRIC`, its `stage` field set, and the text
//! `stage=global_route wirelength_um=42933 overflow=0`, in the shape of the `VYGES-STAGE` line, so the
//! `vyges-events/1.0` schema does not change. Always on: a handful of lines per run.
//!
//! - Names are lower-case letters, digits and `_`, with the unit at the end (`_um`, `_pct`, `_s`).
//! - A value that is not finite is left out of the line rather than written as `NaN`.

use crate::{emit, Event, Severity};

/// The code a metric line carries.
pub const METRIC_CODE: &str = "VYGES-METRIC";

fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// The text of a metric line: `stage=NAME key=value ...`, in the order given. A name that is not
/// `[a-z0-9_]+` is a caller's bug: it is left out, so the line stays parseable.
#[must_use]
pub fn metric_line(stage: &str, values: &[(&str, f64)]) -> String {
    let mut s = format!("stage={stage}");
    for &(k, v) in values {
        if valid_name(k) && v.is_finite() {
            s.push_str(&format!(" {k}={v}"));
        }
    }
    s
}

/// Emit one metric line for `stage` from `tool`.
pub fn metric(tool: &str, stage: &str, values: &[(&str, f64)]) {
    let mut ev = Event::new(tool, Severity::Info, metric_line(stage, values)).with_code(METRIC_CODE);
    ev.stage = Some(stage.to_string());
    emit(&ev);
}

/// Read a metric line back: the stage and its values. `None` when the text is not a metric line.
#[must_use]
pub fn parse_metric_line(text: &str) -> Option<(String, Vec<(String, f64)>)> {
    let mut words = text.split_whitespace();
    let stage = words.next()?.strip_prefix("stage=")?.to_string();
    let mut values = Vec::new();
    for w in words {
        let (k, v) = w.split_once('=')?;
        if !valid_name(k) {
            return None;
        }
        values.push((k.to_string(), v.parse::<f64>().ok().filter(|x| x.is_finite())?));
    }
    Some((stage, values))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_back_as_written() {
        let l = metric_line("global_route", &[("wirelength_um", 42933.0), ("usage_pct", 18.3), ("overflow", 0.0)]);
        assert_eq!(l, "stage=global_route wirelength_um=42933 usage_pct=18.3 overflow=0");
        let (s, v) = parse_metric_line(&l).expect("a metric line");
        assert_eq!(s, "global_route");
        assert_eq!(v, vec![("wirelength_um".into(), 42933.0), ("usage_pct".into(), 18.3), ("overflow".into(), 0.0)]);
    }

    #[test]
    fn bad_names_and_values_are_left_out_not_written() {
        let l = metric_line("dpl", &[("Cells", 3.0), ("moved", f64::NAN), ("failed", 0.0), ("x y", 1.0)]);
        assert_eq!(l, "stage=dpl failed=0");
    }

    #[test]
    fn other_text_is_not_a_metric_line() {
        assert!(parse_metric_line("Total wirelength: 42933 um").is_none());
        assert!(parse_metric_line("stage=x wall_s=abc").is_none());
        assert!(parse_metric_line("stage=x Wall=1").is_none());
        assert!(parse_metric_line("stage=x").is_some_and(|(_, v)| v.is_empty()));
    }
}
