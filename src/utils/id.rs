//! ID generation.

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Short 8-character ID suitable for display.
pub fn short_id() -> String {
    let full = new_id();
    full[..8].to_string()
}
