//! Gutter / line numbers rendering.

pub fn gutter_width_for(line_count: usize, char_width: f32) -> f32 {
    let digits = line_count.max(1).to_string().len() as f32;
    digits * char_width + 20.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gutter_scales_with_digits() {
        let w1 = gutter_width_for(9, 8.0);
        let w2 = gutter_width_for(10, 8.0);
        assert!(w2 > w1);
    }
}
