//! Weapon stats and aiming maths, free of server calls.

#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub title: &'static str,
    pub magazine: i32,
    /// Hearts are two points of damage.
    pub damage: f32,
    pub pellets: u32,
    pub range: f64,
    /// Largest random aim error, in degrees.
    pub spread: f32,
    pub fire_ms: u64,
    pub reload_ms: u64,
    /// Sound pitch: lower is heavier.
    pub pitch: f32,
}

const fn gun(
    title: &'static str,
    magazine: i32,
    damage: f32,
    pellets: u32,
    range: f64,
    spread: f32,
    fire_ms: u64,
    reload_ms: u64,
    pitch: f32,
) -> Gun {
    Gun {
        title,
        magazine,
        damage,
        pellets,
        range,
        spread,
        fire_ms,
        reload_ms,
        pitch,
    }
}

pub fn gun_named(name: &str) -> Option<Gun> {
    Some(match name {
        "pistol" => gun("Pistol", 12, 5.0, 1, 32.0, 1.0, 350, 1200, 1.6),
        "smg" => gun("SMG", 30, 3.0, 1, 24.0, 3.5, 180, 1800, 1.9),
        "rifle" => gun("Rifle", 20, 6.0, 1, 56.0, 1.0, 380, 2000, 1.2),
        "shotgun" => gun("Shotgun", 6, 2.5, 8, 16.0, 7.0, 900, 2500, 0.7),
        "sniper" => gun("Sniper Rifle", 4, 16.0, 1, 96.0, 0.0, 1600, 3000, 0.5),
        _ => return None,
    })
}

/// Unit vector for a Minecraft yaw and pitch in degrees.
pub fn direction(yaw: f32, pitch: f32) -> (f64, f64, f64) {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    (
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

/// A value in -1..1 from a small random generator.
pub fn jitter(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 2001) as f32 / 1000.0 - 1.0
}
