//! Canonical 8-axis football attribute radar profile (Outfield & Goalkeeper) on the 0..=20 scale.

/// Single axis on the 8-spoke player radar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarAxis {
    pub key: &'static str,
    pub en: &'static str,
    pub vi: &'static str,
    /// Mean observed rating across the axis's constituent attributes (`0.0..=20.0`).
    pub score: f64,
}

/// Complete 8-axis radar profile computed from exact FM2013 ratings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarProfile {
    pub is_goalkeeper: bool,
    pub axes: [RadarAxis; 8],
}

const OUTFIELD_SPECS: [(&str, &str, &str, &[&str]); 8] = [
    (
        "att",
        "Attacking",
        "Tấn công",
        &[
            "finishing",
            "longShots",
            "offTheBall",
            "composure",
            "anticipation",
        ],
    ),
    (
        "tec",
        "Technical",
        "Kỹ thuật",
        &[
            "dribbling",
            "firstTouch",
            "technique",
            "passing",
            "crossing",
        ],
    ),
    (
        "vis",
        "Vision",
        "Tầm nhìn",
        &["creativity", "decisions", "flair", "passing", "teamwork"],
    ),
    (
        "men",
        "Mental",
        "Tinh thần",
        &[
            "determination",
            "workRate",
            "concentration",
            "bravery",
            "positioning",
        ],
    ),
    (
        "phy",
        "Physical",
        "Thể chất",
        &[
            "stamina",
            "strength",
            "naturalFitness",
            "balance",
            "agility",
        ],
    ),
    (
        "spd",
        "Speed",
        "Tốc độ",
        &["pace", "acceleration", "agility"],
    ),
    (
        "def",
        "Defending",
        "Phòng ngự",
        &[
            "tackling",
            "marking",
            "positioning",
            "concentration",
            "anticipation",
        ],
    ),
    (
        "aer",
        "Aerial",
        "Không chiến",
        &["heading", "jumping", "strength", "bravery"],
    ),
];

const GK_SPECS: [(&str, &str, &str, &[&str]); 8] = [
    (
        "shot",
        "Shot Stopping",
        "Phản xạ",
        &["reflexes", "oneOnOnes", "agility", "concentration"],
    ),
    (
        "hand",
        "Handling",
        "Bắt dính",
        &["handling", "firstTouch", "composure"],
    ),
    (
        "aer",
        "Aerial",
        "Chống bổng",
        &["aerialAbility", "jumping", "bravery", "commandOfArea"],
    ),
    (
        "cmd",
        "Command",
        "Chỉ huy",
        &["commandOfArea", "communication", "positioning", "decisions"],
    ),
    (
        "dist",
        "Distribution",
        "Phát bóng",
        &["kicking", "throwing", "passing", "decisions"],
    ),
    (
        "spd",
        "Speed",
        "Băng ra",
        &["rushingOut", "acceleration", "pace", "agility"],
    ),
    (
        "men",
        "Mental",
        "Tâm lý",
        &[
            "anticipation",
            "concentration",
            "determination",
            "composure",
        ],
    ),
    (
        "phy",
        "Physical",
        "Thể chất",
        &["strength", "balance", "stamina", "naturalFitness"],
    ),
];

fn axis_mean(attrs: &[&str], lookup: &impl Fn(&str) -> Option<u8>) -> Option<f64> {
    let mut sum = 0.0_f64;
    let mut count = 0_u32;
    for key in attrs {
        if let Some(v) = lookup(key)
            && (1..=20).contains(&v)
        {
            sum += f64::from(v);
            count += 1;
        }
    }
    (count > 0).then(|| ((sum / f64::from(count)) * 10.0).round() / 10.0)
}

/// Computes an 8-axis radar profile using `lookup` over canonical camelCase attribute keys.
/// Returns `None` if fewer than 4 axes have valid observed data.
pub fn compute_radar(
    is_goalkeeper: bool,
    lookup: impl Fn(&str) -> Option<u8>,
) -> Option<RadarProfile> {
    let specs = if is_goalkeeper {
        &GK_SPECS
    } else {
        &OUTFIELD_SPECS
    };
    let mut observed_axes = 0usize;
    let mut out = [RadarAxis {
        key: "",
        en: "",
        vi: "",
        score: 0.0,
    }; 8];
    for (idx, &(key, en, vi, attrs)) in specs.iter().enumerate() {
        let score = if let Some(m) = axis_mean(attrs, &lookup) {
            observed_axes += 1;
            m.clamp(0.0, 20.0)
        } else {
            0.0
        };
        out[idx] = RadarAxis { key, en, vi, score };
    }
    (observed_axes >= 4).then_some(RadarProfile {
        is_goalkeeper,
        axes: out,
    })
}

#[cfg(test)]
mod tests {
    use super::compute_radar;
    use std::collections::HashMap;

    #[test]
    fn computes_outfield_and_goalkeeper_radars_accurately() {
        let mut attrs = HashMap::new();
        for k in [
            "finishing",
            "longShots",
            "offTheBall",
            "composure",
            "anticipation",
            "dribbling",
            "firstTouch",
            "technique",
            "passing",
            "crossing",
            "creativity",
            "decisions",
            "flair",
            "teamwork",
            "determination",
            "workRate",
            "concentration",
            "bravery",
            "positioning",
            "stamina",
            "strength",
            "naturalFitness",
            "balance",
            "agility",
            "pace",
            "acceleration",
            "tackling",
            "marking",
            "heading",
            "jumping",
        ] {
            attrs.insert(k, 14_u8);
        }
        attrs.insert("pace", 18);
        attrs.insert("acceleration", 17);
        attrs.insert("agility", 16);

        let prof = compute_radar(false, |k| attrs.get(k).copied()).expect("outfield radar");
        assert!(!prof.is_goalkeeper);
        assert_eq!(prof.axes[0].key, "att");
        assert!((prof.axes[0].score - 14.0).abs() < f64::EPSILON);
        assert_eq!(prof.axes[5].key, "spd");
        assert!((prof.axes[5].score - 17.0).abs() < f64::EPSILON);

        // Empty lookup returns None
        assert!(compute_radar(false, |_| None).is_none());

        // GK profile uses GK axes
        let mut gk = HashMap::new();
        for k in [
            "reflexes",
            "oneOnOnes",
            "handling",
            "aerialAbility",
            "commandOfArea",
            "communication",
            "kicking",
            "throwing",
            "rushingOut",
            "anticipation",
            "strength",
        ] {
            gk.insert(k, 16_u8);
        }
        let gk_prof = compute_radar(true, |k| gk.get(k).copied()).expect("gk radar");
        assert!(gk_prof.is_goalkeeper);
        assert_eq!(gk_prof.axes[0].key, "shot");
        assert!((gk_prof.axes[0].score - 16.0).abs() < f64::EPSILON);
    }
}
