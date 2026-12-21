//! Par times in seconds, which the intermission shows beside the level time.
//! The values are the ones the games show. Source: `pars`, `cpars` and
//! `WI_drawStats`; Doom shows none for its fourth episode, and TNT and
//! Plutonia share Doom II's.

const EPISODE_PARS: [[u16; 9]; 3] = [
    [30, 75, 120, 90, 165, 180, 180, 30, 165],
    [90, 90, 90, 120, 90, 360, 240, 30, 170],
    [90, 45, 90, 150, 90, 90, 165, 30, 135],
];

const NUMBERED_PARS: [u16; 32] = [
    30, 90, 120, 120, 90, 150, 120, 120, 270, 90, //
    210, 150, 150, 150, 210, 150, 420, 150, 210, 150, //
    240, 150, 180, 150, 150, 300, 330, 420, 300, 180, //
    120, 30,
];

/// The par time of a map named `E#M#` or `MAP##`, if it has one.
/// See the [example](crate::episode_map).
#[must_use]
pub fn par_seconds(map: &str) -> Option<u16> {
    let map = map.to_ascii_uppercase();
    if let Some(number) = map.strip_prefix("MAP") {
        let number: usize = number.parse().ok()?;
        return NUMBERED_PARS.get(number.checked_sub(1)?).copied();
    }
    let rest = map.strip_prefix('E')?;
    let (episode, number) = rest.split_once('M')?;
    let (episode, number): (usize, usize) =
        (episode.parse().ok()?, number.parse().ok()?);
    EPISODE_PARS
        .get(episode.checked_sub(1)?)?
        .get(number.checked_sub(1)?)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::par_seconds;

    #[test]
    fn par_times_follow_the_map_name() {
        assert_eq!(par_seconds("E1M1"), Some(30));
        assert_eq!(par_seconds("e2m6"), Some(360));
        assert_eq!(par_seconds("E3M9"), Some(135));
        assert_eq!(par_seconds("E4M1"), None);
        assert_eq!(par_seconds("MAP01"), Some(30));
        assert_eq!(par_seconds("MAP32"), Some(30));
        assert_eq!(par_seconds("MAP33"), None);
        assert_eq!(par_seconds("MAP00"), None);
    }
}
