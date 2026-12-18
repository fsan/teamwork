use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Default)]
pub struct UsageEvent {
    pub ts: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub tokens: u64,
}

/// Parse token usage records from a Pi JSONL session file.
/// Only assistant messages with a `usage` object are counted.
pub fn parse_usage_events(path: &Path) -> Vec<UsageEvent> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let fallback_ts = std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut events = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if value.get("type").and_then(Value::as_str) != Some("message") {
            continue;
        }
        let Some(msg) = value.get("message") else {
            continue;
        };
        if msg.get("role").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let Some(usage) = msg.get("usage").and_then(Value::as_object) else {
            continue;
        };
        let num = |key: &str| -> u64 {
            usage
                .get(key)
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        let input = num("input");
        let output = num("output");
        let cache_read = num("cacheRead").max(num("cache_read"));
        let cache_write = num("cacheWrite").max(num("cache_write"));
        let computed = input + output + cache_read + cache_write;
        let tokens = usage
            .get("totalTokens")
            .and_then(Value::as_u64)
            .unwrap_or(computed);
        if tokens == 0 && input == 0 && output == 0 {
            continue;
        }
        let ts = msg
            .get("timestamp")
            .and_then(Value::as_u64)
            .or_else(|| {
                value
                    .get("timestamp")
                    .and_then(Value::as_str)
                    .and_then(parse_iso8601_ms)
            })
            .unwrap_or(fallback_ts);
        events.push(UsageEvent {
            ts,
            input,
            output,
            cache_read,
            cache_write,
            tokens,
        });
    }
    events.sort_by_key(|e| e.ts);
    events
}

/// Parse an RFC3339-ish timestamp like `2026-12-18T15:49:41.335Z` into epoch ms.
pub fn parse_iso8601_ms(input: &str) -> Option<u64> {
    let s = input.trim();
    let s = s.strip_suffix('Z').or_else(|| s.strip_suffix('z')).unwrap_or(s);
    let (date, time) = s.split_once('T').or_else(|| s.split_once(' '))?;
    let mut dparts = date.split('-');
    let year: i64 = dparts.next()?.parse().ok()?;
    let month: u32 = dparts.next()?.parse().ok()?;
    let day: u32 = dparts.next()?.parse().ok()?;
    let (time, offset_secs): (&str, i64) = if let Some(pos) = time.len().checked_sub(6) {
        let (t, maybe_tz) = time.split_at(pos);
        if (maybe_tz.starts_with('+') || maybe_tz.starts_with('-'))
            && maybe_tz.as_bytes().get(3) == Some(&b':')
        {
            let sign = if maybe_tz.starts_with('-') { -1 } else { 1 };
            let hh: i64 = maybe_tz[1..3].parse().ok()?;
            let mm: i64 = maybe_tz[4..6].parse().ok()?;
            (t, sign * (hh * 3600 + mm * 60))
        } else {
            (time, 0)
        }
    } else {
        (time, 0)
    };
    let mut tparts = time.split(':');
    let hour: i64 = tparts.next()?.parse().ok()?;
    let minute: i64 = tparts.next()?.parse().ok()?;
    let sec_part = tparts.next()?;
    let (sec_str, frac_str) = sec_part.split_once('.').unwrap_or((sec_part, ""));
    let second: i64 = sec_str.parse().ok()?;
    let mut frac = frac_str.chars().take(3).collect::<String>();
    while frac.len() < 3 {
        frac.push('0');
    }
    let millis: i64 = if frac.is_empty() { 0 } else { frac.parse().unwrap_or(0) };
    let days = days_from_civil(year, month, day);
    let total_secs = days * 86_400 + hour * 3600 + minute * 60 + second - offset_secs;
    if total_secs < 0 {
        return None;
    }
    Some((total_secs as u64) * 1000 + millis as u64)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn iso8601_from_ms(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let millis = ms % 1000;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = sod / 3600;
    let minute = (sod % 3600) / 60;
    let second = sod % 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year, month, day, hour, minute, second, millis
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso_roundtrip() {
        let ms = parse_iso8601_ms("2026-12-18T15:49:41.335Z").unwrap();
        assert_eq!(iso8601_from_ms(ms), "2026-12-18T15:49:41.335Z");
    }

    #[test]
    fn parses_timezone_offset() {
        let utc = parse_iso8601_ms("2026-12-18T15:49:41Z").unwrap();
        let plus2 = parse_iso8601_ms("2026-12-18T17:49:41+02:00").unwrap();
        assert_eq!(utc, plus2);
    }
}
