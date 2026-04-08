//! Human-readable time formatting.

use chrono::{DateTime, Utc};

/// Format a UTC timestamp as a relative phrase like "hace 2h" / "ayer" / "hace 3 días".
pub fn relative_es(dt: &DateTime<Utc>) -> String {
    let now = Utc::now();
    let delta = now.signed_duration_since(*dt);
    if delta.num_seconds() < 60 {
        "ahora".to_string()
    } else if delta.num_minutes() < 60 {
        format!("hace {} min", delta.num_minutes())
    } else if delta.num_hours() < 24 {
        format!("hace {}h", delta.num_hours())
    } else if delta.num_days() == 1 {
        "ayer".to_string()
    } else if delta.num_days() < 7 {
        format!("hace {} días", delta.num_days())
    } else if delta.num_weeks() < 5 {
        format!("hace {} sem", delta.num_weeks())
    } else {
        dt.format("%Y-%m-%d").to_string()
    }
}

pub fn size_human(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_human_formats() {
        assert_eq!(size_human(0), "0 B");
        assert_eq!(size_human(512), "512 B");
        assert_eq!(size_human(2048), "2.0 KB");
        assert_eq!(size_human(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn relative_recent_is_now() {
        let now = Utc::now();
        assert_eq!(relative_es(&now), "ahora");
    }
}
