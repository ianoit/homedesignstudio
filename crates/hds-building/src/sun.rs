//! Sun position from date, clock time and site (NOAA's general solar
//! position equations, accurate to a fraction of a degree), turned into a
//! light direction in the model's 3D frame using the plan's north.
use std::f64::consts::PI;

use hds_core::RenderSettings;
use hds_geometry::DVec2;
use serde::{Deserialize, Serialize};

/// Where the sun is and how it lights the scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct SunInfo {
    /// Degrees clockwise from north.
    pub azimuth: f64,
    /// Degrees above the horizon (negative at night).
    pub elevation: f64,
    /// Unit vector from the model towards the sun (3D, Y up).
    pub direction: [f64; 3],
    /// 0 at night, 1 in full daylight, smooth through twilight.
    pub daylight: f64,
    /// Sunlight colour `#rrggbb` (warmer near the horizon).
    pub color: String,
    /// Sun direction drawn on the plan: unit vector in plan coordinates.
    pub plan_direction: [f64; 2],
}

/// Day of the year (1 = 1 January) in a non-leap year.
pub fn day_of_year(month: u32, day: u32) -> u32 {
    let before: u32 = (1..month.clamp(1, 12)).map(hds_core::days_in_month).sum();
    before + day.max(1)
}

/// Solar azimuth (clockwise from north) and elevation in degrees.
pub fn solar_position(r: &RenderSettings) -> (f64, f64) {
    let doy = day_of_year(r.month, r.day) as f64;
    let g = 2.0 * PI / 365.0 * (doy - 1.0 + (r.time - 12.0) / 24.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    // True solar time in minutes, then the hour angle (0 at solar noon).
    let tst = r.time * 60.0 + eqtime + 4.0 * r.longitude - 60.0 * r.utc_offset;
    let ha = (tst / 4.0 - 180.0).to_radians();
    let lat = r.latitude.to_radians();
    let cos_zen = (lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos()).clamp(-1.0, 1.0);
    let elevation = 90.0 - cos_zen.acos().to_degrees();
    // Azimuth measured from south towards west, then shifted to north.
    let from_south = ha
        .sin()
        .atan2(ha.cos() * lat.sin() - decl.tan() * lat.cos());
    let azimuth = (from_south.to_degrees() + 180.0).rem_euclid(360.0);
    (azimuth, elevation)
}

/// Plan direction of north for a north angle (degrees clockwise from "up").
/// The plan's y axis points down the screen.
pub fn plan_north(north_deg: f64) -> DVec2 {
    let a = north_deg.to_radians();
    DVec2::new(a.sin(), -a.cos())
}

fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn sun(r: &RenderSettings) -> SunInfo {
    let (azimuth, elevation) = solar_position(r);
    let north = plan_north(r.north);
    // East is north turned a quarter clockwise on screen.
    let east = DVec2::new(-north.y, north.x);
    let a = azimuth.to_radians();
    let h = north * a.cos() + east * a.sin();
    let e = elevation.to_radians();
    let direction = [h.x * e.cos(), e.sin(), h.y * e.cos()];
    let daylight = smoothstep(-5.0, 6.0, elevation);
    // From a deep orange at the horizon to a warm white high up.
    let warm = smoothstep(0.0, 35.0, elevation);
    let lerp = |a: f64, b: f64| (a + (b - a) * warm).round().clamp(0.0, 255.0) as u8;
    let color = format!(
        "#{:02x}{:02x}{:02x}",
        lerp(255.0, 255.0),
        lerp(170.0, 246.0),
        lerp(95.0, 234.0)
    );
    SunInfo {
        azimuth,
        elevation,
        direction,
        daylight,
        color,
        plan_direction: [h.x, h.y],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lat: f64, lon: f64, tz: f64, month: u32, day: u32, time: f64) -> RenderSettings {
        RenderSettings {
            latitude: lat,
            longitude: lon,
            utc_offset: tz,
            month,
            day,
            time,
            ..Default::default()
        }
    }

    #[test]
    fn day_numbers() {
        assert_eq!(day_of_year(1, 1), 1);
        assert_eq!(day_of_year(3, 21), 80);
        assert_eq!(day_of_year(12, 31), 365);
    }

    #[test]
    fn noon_heights_match_the_textbook() {
        // London at the June solstice, solar noon ≈ 12:01 UTC: 90 − 51.5 + 23.44.
        let (az, el) = solar_position(&at(51.5, -0.13, 0.0, 6, 21, 12.03));
        assert!((el - 61.9).abs() < 0.5, "{el}");
        assert!((az - 180.0).abs() < 3.0, "{az}");
        // Jakarta at the March equinox around noon: nearly overhead, low in the north.
        let (_, el) = solar_position(&at(-6.2, 106.85, 7.0, 3, 21, 11.95));
        assert!((el - 83.8).abs() < 0.7, "{el}");
        // Sydney in June: the sun stands in the north at noon.
        let (az, el) = solar_position(&at(-33.87, 151.21, 10.0, 6, 21, 11.95));
        assert!((el - 32.7).abs() < 0.6, "{el}");
        assert!(!(10.0..=350.0).contains(&az), "{az}");
    }

    #[test]
    fn morning_east_evening_west_night_below() {
        let (az, el) = solar_position(&at(-6.2, 106.85, 7.0, 3, 21, 7.0));
        assert!((80.0..100.0).contains(&az) && el > 5.0, "{az} {el}");
        let (az, el) = solar_position(&at(-6.2, 106.85, 7.0, 3, 21, 17.0));
        assert!((260.0..280.0).contains(&az) && el > 5.0, "{az} {el}");
        let (_, el) = solar_position(&at(-6.2, 106.85, 7.0, 3, 21, 0.0));
        assert!(el < -60.0);
    }

    #[test]
    fn north_turns_the_light_with_the_plan() {
        // Equinox evening: the sun is in the west. With north up, west is
        // −x in the plan and in 3D.
        let mut r = at(0.0, 0.0, 0.0, 3, 21, 17.0);
        let s = sun(&r);
        assert!(
            s.direction[0] < -0.9 && s.direction[1] > 0.1,
            "{:?}",
            s.direction
        );
        // North pointing right (+x): west is now up the screen (−y → −z).
        r.north = 90.0;
        let s = sun(&r);
        assert!(s.direction[2] < -0.9, "{:?}", s.direction);
        let len = s.direction.iter().map(|c| c * c).sum::<f64>().sqrt();
        assert!((len - 1.0).abs() < 1e-9);
        assert!(s.daylight > 0.9 && s.color.starts_with("#ff"));
        r.time = 23.0;
        assert_eq!(sun(&r).daylight, 0.0);
    }
}
