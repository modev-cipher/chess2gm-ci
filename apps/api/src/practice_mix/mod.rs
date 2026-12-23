use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BAG_LEN: usize = 20;
pub const CANDIDATE_LIMIT: i64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MixRole {
    Own,
    Easier,
    Harder,
    Sound,
}

impl MixRole {
    pub const ALL: [Self; 4] = [Self::Own, Self::Easier, Self::Harder, Self::Sound];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Own => "OWN",
            Self::Easier => "EASIER",
            Self::Harder => "HARDER",
            Self::Sound => "SOUND",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "OWN" => Some(Self::Own),
            "EASIER" => Some(Self::Easier),
            "HARDER" => Some(Self::Harder),
            "SOUND" => Some(Self::Sound),
            _ => None,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Own => 0,
            Self::Easier => 1,
            Self::Harder => 2,
            Self::Sound => 3,
        }
    }

    pub const fn max_run(self) -> usize {
        match self {
            Self::Own => 3,
            Self::Easier | Self::Harder | Self::Sound => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PracticeLevel {
    Easy,
    #[default]
    Medium,
    Hard,
}

impl PracticeLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "EASY",
            Self::Medium => "MEDIUM",
            Self::Hard => "HARD",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "EASY" => Some(Self::Easy),
            "MEDIUM" => Some(Self::Medium),
            "HARD" => Some(Self::Hard),
            _ => None,
        }
    }

    pub const fn own_band(self) -> i16 {
        match self {
            Self::Easy => 2,
            Self::Medium => 3,
            Self::Hard => 4,
        }
    }

    pub const fn easier_bands(self) -> &'static [i16] {
        match self {
            Self::Easy => &[1],
            Self::Medium | Self::Hard => &[1, 2],
        }
    }

    pub const fn harder_band(self) -> i16 {
        match self {
            Self::Easy => 3,
            Self::Medium => 4,
            Self::Hard => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PositionKind {
    Standard,
    NoTactic,
}

impl PositionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "STANDARD",
            Self::NoTactic => "NO_TACTIC",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "STANDARD" => Some(Self::Standard),
            "NO_TACTIC" => Some(Self::NoTactic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MixSettings {
    pub own: u8,
    pub easier: u8,
    pub harder: u8,
    pub sound: u8,
}

impl Default for MixSettings {
    fn default() -> Self {
        Self {
            own: 11,
            easier: 3,
            harder: 2,
            sound: 4,
        }
    }
}

impl MixSettings {
    pub fn from_settings_value(val: Option<&Value>) -> Result<Self, &'static str> {
        let Some(v) = val else {
            return Ok(Self::default());
        };
        if v.is_null() {
            return Ok(Self::default());
        }
        let cfg: Self =
            serde_json::from_value(v.clone()).map_err(|_| "INVALID_PRACTICE_MIX_SETTINGS")?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let sum = usize::from(self.own)
            + usize::from(self.easier)
            + usize::from(self.harder)
            + usize::from(self.sound);
        if sum != BAG_LEN {
            return Err("INVALID_PRACTICE_MIX_SETTINGS");
        }
        Ok(())
    }

    fn counts(&self) -> [usize; 4] {
        [
            usize::from(self.own),
            usize::from(self.easier),
            usize::from(self.harder),
            usize::from(self.sound),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntropyError {
    Unavailable,
}

pub trait MixRng {
    fn next_u64(&mut self) -> Result<u64, EntropyError>;
}

pub struct OsRng;

impl MixRng for OsRng {
    fn next_u64(&mut self) -> Result<u64, EntropyError> {
        let mut buf = [0u8; 8];
        getrandom::fill(&mut buf).map_err(|_| EntropyError::Unavailable)?;
        Ok(u64::from_le_bytes(buf))
    }
}

fn rand_below(rng: &mut impl MixRng, upper: usize) -> Result<usize, EntropyError> {
    debug_assert!(upper > 0);
    let upper_u64 = upper as u64;
    let zone = u64::MAX - (u64::MAX % upper_u64);
    loop {
        let x = rng.next_u64()?;
        if x < zone {
            return Ok((x % upper_u64) as usize);
        }
    }
}

fn trailing_run(history: &[MixRole]) -> Option<(MixRole, usize)> {
    let &last = history.last()?;
    let count = history.iter().rev().take_while(|&&r| r == last).count();
    Some((last, count))
}

fn state_feasible(remaining: [usize; 4], last_role: MixRole, run_len: usize) -> bool {
    let total: usize = remaining.iter().sum();
    for role in MixRole::ALL {
        let count = remaining[role.index()];
        let others = total - count;
        let cap = role.max_run();
        let allowed = if role == last_role {
            if run_len > cap {
                return false;
            }
            (cap - run_len) + others * cap
        } else {
            (others + 1) * cap
        };
        if count > allowed {
            return false;
        }
    }
    true
}

fn pick_weighted(
    choices: &[(MixRole, usize)],
    rng: &mut impl MixRng,
) -> Result<MixRole, EntropyError> {
    let total: usize = choices.iter().map(|(_, w)| *w).sum();
    let mut draw = rand_below(rng, total)?;
    for &(role, weight) in choices {
        if draw < weight {
            return Ok(role);
        }
        draw -= weight;
    }
    Ok(choices[choices.len() - 1].0)
}

fn build_bag(
    mut remaining: [usize; 4],
    last_roles_of_previous_bag: &[MixRole],
    rng: &mut impl MixRng,
) -> Result<Vec<MixRole>, EntropyError> {
    let total: usize = remaining.iter().sum();
    let mut bag = Vec::with_capacity(total);
    let mut tail = trailing_run(last_roles_of_previous_bag);

    for _ in 0..total {
        let mut feasible = Vec::with_capacity(4);
        let mut non_blocked = Vec::with_capacity(4);
        let mut available = Vec::with_capacity(4);

        for role in MixRole::ALL {
            let count = remaining[role.index()];
            if count == 0 {
                continue;
            }
            available.push((role, count));

            let run_len = match tail {
                Some((prev, prev_len)) if prev == role => prev_len + 1,
                _ => 1,
            };
            if run_len <= role.max_run() {
                non_blocked.push((role, count));
                let mut next_rem = remaining;
                next_rem[role.index()] -= 1;
                if state_feasible(next_rem, role, run_len) {
                    feasible.push((role, count));
                }
            }
        }

        let pool = if !feasible.is_empty() {
            &feasible
        } else if !non_blocked.is_empty() {
            &non_blocked
        } else {
            &available
        };
        let picked = pick_weighted(pool, rng)?;
        remaining[picked.index()] -= 1;
        tail = Some(match tail {
            Some((prev, prev_len)) if prev == picked => (picked, prev_len + 1),
            _ => (picked, 1),
        });
        bag.push(picked);
    }

    Ok(bag)
}

const SHUFFLE_ATTEMPTS: usize = 200;

pub fn shuffle<T>(items: &mut [T], rng: &mut impl MixRng) -> Result<(), EntropyError> {
    for last in (1..items.len()).rev() {
        items.swap(last, rand_below(rng, last + 1)?);
    }
    Ok(())
}

fn respects_run_caps(previous: &[MixRole], bag: &[MixRole]) -> bool {
    let mut tail = trailing_run(previous);
    bag.iter().all(|&role| {
        let run = match tail {
            Some((last, length)) if last == role => length + 1,
            _ => 1,
        };
        tail = Some((role, run));
        run <= role.max_run()
    })
}

/// Whole shuffles are redrawn until one fits: building the order slot by slot leaves the most
/// common role for the end, a pattern a player could learn.
pub fn new_bag(
    shares: &MixSettings,
    last_roles_of_previous_bag: &[MixRole],
    rng: &mut impl MixRng,
) -> Result<Vec<MixRole>, EntropyError> {
    let counts = shares.counts();
    let mut bag: Vec<MixRole> = MixRole::ALL
        .into_iter()
        .flat_map(|role| std::iter::repeat_n(role, counts[role.index()]))
        .collect();
    for _ in 0..SHUFFLE_ATTEMPTS {
        shuffle(&mut bag, rng)?;
        if respects_run_caps(last_roles_of_previous_bag, &bag) {
            return Ok(bag);
        }
    }
    build_bag(counts, last_roles_of_previous_bag, rng)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandidateQuery {
    pub position_kind: PositionKind,
    pub bands: &'static [i16],
    pub depth: Option<&'static str>,
    pub fallback_reason: Option<&'static str>,
}

const fn outward_bands(target: i16) -> &'static [&'static [i16]] {
    match target {
        1 => &[&[2], &[3], &[4], &[5]],
        2 => &[&[1], &[3], &[4], &[5]],
        3 => &[&[2], &[4], &[1], &[5]],
        4 => &[&[3], &[5], &[2], &[1]],
        5 => &[&[4], &[3], &[2], &[1]],
        _ => &[],
    }
}

const fn band_slice(band: i16) -> &'static [i16] {
    match band {
        1 => &[1],
        2 => &[2],
        3 => &[3],
        4 => &[4],
        _ => &[5],
    }
}

pub fn fallback_queries(role: MixRole, level: PracticeLevel) -> Vec<CandidateQuery> {
    let query = |position_kind, bands, depth, fallback_reason| CandidateQuery {
        position_kind,
        bands,
        depth,
        fallback_reason,
    };
    let from_band = |target: i16, first_reason, next_reason| {
        std::iter::once(query(
            PositionKind::Standard,
            band_slice(target),
            None,
            first_reason,
        ))
        .chain(
            outward_bands(target)
                .iter()
                .map(move |bands| query(PositionKind::Standard, bands, None, next_reason)),
        )
    };
    let any_quiet = |reason| query(PositionKind::NoTactic, &[], None, reason);
    let nearest = Some("NEAREST_BAND");
    let any = Some("ANY_ELIGIBLE");

    match role {
        MixRole::Own => from_band(level.own_band(), None, nearest)
            .chain([any_quiet(any)])
            .collect(),
        MixRole::Harder => from_band(level.harder_band(), None, nearest)
            .chain([any_quiet(any)])
            .collect(),
        MixRole::Easier => {
            let easier = level.easier_bands();
            let hardest_easier = easier[easier.len() - 1];
            [Some("FLUENCY"), None]
                .into_iter()
                .map(|depth| query(PositionKind::Standard, easier, depth, None))
                .chain(
                    (hardest_easier + 1..=5)
                        .map(|band| query(PositionKind::Standard, band_slice(band), None, nearest)),
                )
                .chain([any_quiet(any)])
                .collect()
        }
        MixRole::Sound => {
            let own = level.own_band();
            let to_own = Some("SOUND_TO_OWN");
            [
                query(PositionKind::NoTactic, band_slice(own), None, None),
                any_quiet(None),
            ]
            .into_iter()
            .chain(from_band(own, to_own, to_own))
            .collect()
        }
    }
}

pub fn classify_served_role(
    level: PracticeLevel,
    position_kind: PositionKind,
    difficulty_band: i16,
) -> MixRole {
    if position_kind == PositionKind::NoTactic {
        return MixRole::Sound;
    }
    if level.easier_bands().contains(&difficulty_band) {
        MixRole::Easier
    } else if difficulty_band <= level.own_band() {
        MixRole::Own
    } else {
        MixRole::Harder
    }
}

pub fn pick_theme_candidate(themes: &[&str], recent_most_first: &[&str]) -> (usize, bool) {
    debug_assert!(!themes.is_empty());
    if recent_most_first.is_empty() {
        return (0, false);
    }
    let last_two = &recent_most_first[..recent_most_first.len().min(2)];
    if let Some(idx) = themes.iter().position(|t| !last_two.contains(t)) {
        return (idx, false);
    }
    if last_two.len() == 2
        && last_two[0] != last_two[1]
        && let Some(idx) = themes.iter().position(|t| *t == last_two[1])
    {
        return (idx, true);
    }
    (0, true)
}

pub fn combine_fallback(
    requested: MixRole,
    served: MixRole,
    query_reason: Option<&str>,
    variety_relaxed: bool,
) -> Option<String> {
    let role_reason = query_reason.or((requested != served).then_some("ROLE_FALLBACK"));
    match (role_reason, variety_relaxed) {
        (None, false) => None,
        (Some(reason), false) => Some(reason.to_owned()),
        (None, true) => Some("VARIETY_RELAXED".to_owned()),
        (Some(reason), true) => Some(format!("{reason},VARIETY_RELAXED")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestRng(u64);

    impl MixRng for TestRng {
        fn next_u64(&mut self) -> Result<u64, EntropyError> {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            Ok(x)
        }
    }

    fn count_roles(bag: &[MixRole]) -> [usize; 4] {
        let mut counts = [0usize; 4];
        for &role in bag {
            counts[role.index()] += 1;
        }
        counts
    }

    fn assert_run_limits(prefix: &[MixRole], bag: &[MixRole]) {
        let mut full = Vec::with_capacity(prefix.len() + bag.len());
        full.extend_from_slice(prefix);
        full.extend_from_slice(bag);
        let mut run_role = full[0];
        let mut run_len = 1usize;
        for &role in &full[1..] {
            if role == run_role {
                run_len += 1;
            } else {
                run_role = role;
                run_len = 1;
            }
            assert!(
                run_len <= role.max_run(),
                "role {:?} had run length {run_len} (max {}) in {full:?}",
                role,
                role.max_run()
            );
        }
    }

    #[test]
    fn settings_defaults_and_validation() {
        let defaults = MixSettings::from_settings_value(None).unwrap();
        assert_eq!(
            defaults,
            MixSettings {
                own: 11,
                easier: 3,
                harder: 2,
                sound: 4
            }
        );
        assert_eq!(
            MixSettings::from_settings_value(Some(&Value::Null)).unwrap(),
            defaults
        );

        let custom = serde_json::json!({ "own": 10, "easier": 4, "harder": 3, "sound": 3 });
        assert!(MixSettings::from_settings_value(Some(&custom)).is_ok());

        for bad in [
            serde_json::json!({ "own": 11, "easier": 3, "harder": 2, "sound": 3 }),
            serde_json::json!({ "own": 12, "easier": 3, "harder": 2, "sound": 4 }),
            serde_json::json!({ "own": 11, "easier": 3, "harder": 2, "sound": 4, "extra": 0 }),
            serde_json::json!({ "own": -1, "easier": 11, "harder": 5, "sound": 5 }),
        ] {
            assert!(
                MixSettings::from_settings_value(Some(&bad)).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn new_bag_respects_counts_and_run_limits_across_boundary() {
        let shares = MixSettings::default();
        let mut rng = TestRng(0x9e37_79b9_7f4a_7c15);
        let mut prev_tail: Vec<MixRole> = Vec::new();
        for _ in 0..200 {
            let bag = new_bag(&shares, &prev_tail, &mut rng).unwrap();
            assert_eq!(bag.len(), BAG_LEN);
            assert_eq!(count_roles(&bag), [11, 3, 2, 4]);
            assert_run_limits(&prev_tail, &bag);
            prev_tail = bag[bag.len() - 3..].to_vec();
        }

        // Forced previous tails right at each role's max run.
        for (role, len) in [
            (MixRole::Own, 3),
            (MixRole::Easier, 2),
            (MixRole::Harder, 2),
            (MixRole::Sound, 2),
        ] {
            let tail = vec![role; len];
            for seed in 1..=25u64 {
                let mut r = TestRng(seed * 7919);
                let bag = new_bag(&shares, &tail, &mut r).unwrap();
                assert_ne!(bag[0], role);
                assert_run_limits(&tail, &bag);
            }
        }
    }

    #[test]
    fn new_bag_terminates_on_odd_and_infeasible_shares() {
        let mut rng = TestRng(42);
        for shares in [
            MixSettings {
                own: 20,
                easier: 0,
                harder: 0,
                sound: 0,
            },
            MixSettings {
                own: 16,
                easier: 4,
                harder: 0,
                sound: 0,
            },
            MixSettings {
                own: 0,
                easier: 0,
                harder: 0,
                sound: 20,
            },
            MixSettings {
                own: 15,
                easier: 5,
                harder: 0,
                sound: 0,
            },
        ] {
            let bag = new_bag(&shares, &[MixRole::Own; 3], &mut rng).unwrap();
            assert_eq!(bag.len(), BAG_LEN);
            assert_eq!(count_roles(&bag), shares.counts());
            if shares.own == 15 && shares.easier == 5 {
                assert_run_limits(&[MixRole::Own; 3], &bag);
            }
        }
    }

    #[test]
    fn new_bag_uses_os_entropy_and_varies() {
        let shares = MixSettings::default();
        let a = new_bag(&shares, &[], &mut OsRng).unwrap();
        let mut saw_different = false;
        for _ in 0..8 {
            if new_bag(&shares, &[], &mut OsRng).unwrap() != a {
                saw_different = true;
                break;
            }
        }
        assert!(saw_different, "expected random bags to vary");
    }

    #[test]
    fn no_bag_slot_gives_its_role_away() {
        let mut rng = TestRng(7);
        let mut previous = Vec::new();
        let mut own_at = [0_u32; BAG_LEN];
        let bags = 4000;
        for _ in 0..bags {
            let bag = new_bag(&MixSettings::default(), &previous, &mut rng).unwrap();
            for (slot, role) in bag.iter().enumerate() {
                own_at[slot] += u32::from(*role == MixRole::Own);
            }
            previous = bag[BAG_LEN - 3..].to_vec();
        }
        for (slot, own) in own_at.into_iter().enumerate() {
            let share = f64::from(own) / f64::from(bags);
            assert!((0.45..=0.67).contains(&share), "slot {slot}: {share}");
        }
    }

    #[test]
    fn every_role_reaches_every_item_nearest_first() {
        for level in [
            PracticeLevel::Easy,
            PracticeLevel::Medium,
            PracticeLevel::Hard,
        ] {
            for role in MixRole::ALL {
                let queries = fallback_queries(role, level);
                let standard: std::collections::BTreeSet<i16> = queries
                    .iter()
                    .filter(|q| q.position_kind == PositionKind::Standard && q.depth.is_none())
                    .flat_map(|q| q.bands.iter().copied())
                    .collect();
                assert_eq!(standard, (1..=5).collect(), "{role:?} {level:?}");
                assert!(
                    queries
                        .iter()
                        .any(|q| q.position_kind == PositionKind::NoTactic && q.bands.is_empty())
                );
            }
        }
        let bands = |role, level| -> Vec<Vec<i16>> {
            fallback_queries(role, level)
                .iter()
                .map(|q| q.bands.to_vec())
                .collect()
        };
        assert_eq!(
            bands(MixRole::Easier, PracticeLevel::Easy),
            [vec![1], vec![1], vec![2], vec![3], vec![4], vec![5], vec![]]
        );
        assert_eq!(
            bands(MixRole::Easier, PracticeLevel::Hard),
            [vec![1, 2], vec![1, 2], vec![3], vec![4], vec![5], vec![]]
        );
        assert_eq!(
            bands(MixRole::Own, PracticeLevel::Hard),
            [vec![4], vec![3], vec![5], vec![2], vec![1], vec![]]
        );
        assert_eq!(
            bands(MixRole::Harder, PracticeLevel::Hard)[..2],
            [vec![5], vec![4]]
        );
        let sound = fallback_queries(MixRole::Sound, PracticeLevel::Easy);
        assert_eq!(sound[0].position_kind, PositionKind::NoTactic);
        assert_eq!(sound[0].bands, &[2]);
        assert_eq!(sound[2].position_kind, PositionKind::Standard);
        assert_eq!(sound[2].bands, &[2]);
    }

    #[test]
    fn classify_served_role_checks_kind_then_band() {
        assert_eq!(
            classify_served_role(PracticeLevel::Easy, PositionKind::NoTactic, 1),
            MixRole::Sound
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Easy, PositionKind::Standard, 1),
            MixRole::Easier
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Easy, PositionKind::Standard, 2),
            MixRole::Own
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Easy, PositionKind::Standard, 3),
            MixRole::Harder
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Medium, PositionKind::Standard, 2),
            MixRole::Easier
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Medium, PositionKind::Standard, 3),
            MixRole::Own
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Medium, PositionKind::Standard, 4),
            MixRole::Harder
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Hard, PositionKind::Standard, 2),
            MixRole::Easier
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Hard, PositionKind::Standard, 3),
            MixRole::Own
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Hard, PositionKind::Standard, 4),
            MixRole::Own
        );
        assert_eq!(
            classify_served_role(PracticeLevel::Hard, PositionKind::Standard, 5),
            MixRole::Harder
        );
    }

    #[test]
    fn theme_variety_and_fallback_combining() {
        assert_eq!(pick_theme_candidate(&["fork", "pin"], &[]), (0, false));
        assert_eq!(
            pick_theme_candidate(&["fork", "pin"], &["fork"]),
            (1, false)
        );
        assert_eq!(
            pick_theme_candidate(&["fork", "fork"], &["fork"]),
            (0, true)
        );
        assert_eq!(
            pick_theme_candidate(&["fork", "pin", "skewer"], &["fork", "pin"]),
            (2, false)
        );
        assert_eq!(
            pick_theme_candidate(&["fork", "pin"], &["fork", "pin"]),
            (1, true)
        );
        assert_eq!(
            pick_theme_candidate(&["fork", "pin"], &["fork", "fork"]),
            (1, false)
        );
        assert_eq!(
            pick_theme_candidate(&["fork", "fork"], &["fork", "fork"]),
            (0, true)
        );

        assert_eq!(
            combine_fallback(MixRole::Own, MixRole::Own, None, false),
            None
        );
        assert_eq!(
            combine_fallback(MixRole::Own, MixRole::Own, Some("NEAREST_BAND"), false).as_deref(),
            Some("NEAREST_BAND")
        );
        assert_eq!(
            combine_fallback(MixRole::Own, MixRole::Own, None, true).as_deref(),
            Some("VARIETY_RELAXED")
        );
        assert_eq!(
            combine_fallback(MixRole::Sound, MixRole::Own, Some("SOUND_TO_OWN"), false).as_deref(),
            Some("SOUND_TO_OWN")
        );
        assert_eq!(
            combine_fallback(MixRole::Sound, MixRole::Own, Some("SOUND_TO_OWN"), true).as_deref(),
            Some("SOUND_TO_OWN,VARIETY_RELAXED")
        );
    }
}
