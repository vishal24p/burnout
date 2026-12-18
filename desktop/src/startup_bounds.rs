pub fn startup_bounds(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
    desired: (u32, u32),
) -> (i32, i32, u32, u32) {
    let fit = |available: u32, preferred: u32| {
        let padding = (32.0 * scale).round() as u32;
        let room = available
            .checked_sub(padding)
            .filter(|size| *size != 0)
            .unwrap_or(available);
        room.min((preferred as f64 * scale).round() as u32)
    };
    let w = fit(width, desired.0);
    let h = fit(height, desired.1);
    (
        x + ((width - w) / 2) as i32,
        y + ((height - h) / 2) as i32,
        w,
        h,
    )
}

#[cfg(test)]
mod tests {
    use super::startup_bounds;

    #[test]
    fn fits_small_scaled_and_offset_displays() {
        assert_eq!(
            startup_bounds(0, 0, 1366, 728, 1.0, (1280, 800)),
            (43, 16, 1280, 696)
        );
        assert_eq!(
            startup_bounds(0, 0, 1920, 1040, 1.5, (1280, 800)),
            (24, 24, 1872, 992)
        );
        assert_eq!(
            startup_bounds(-1200, 40, 1200, 760, 1.25, (1280, 800)),
            (-1180, 60, 1160, 720)
        );
        assert_eq!(
            startup_bounds(0, 0, 1920, 1040, 1.0, (1280, 800)),
            (320, 120, 1280, 800)
        );
        assert_eq!(
            startup_bounds(0, 0, 20, 10, 1.0, (1280, 800)),
            (0, 0, 20, 10)
        );
    }
}
