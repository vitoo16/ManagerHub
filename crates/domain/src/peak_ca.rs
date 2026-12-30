//! Realistic Peak CA Predictor & "PA Trap" Risk Detector.
//!
//! Uses only verified in-game hidden & personality inputs (`Professionalism`, `Ambition`,
//! `Determination`, `Injury Proneness`, `Natural Fitness`, `Age`, `CA/PA`, and optional
//! club `Training Facilities`) to forecast realistic career ceiling without inventing numbers.

/// Inputs observed from live FM2013 / FM2026 Editor data.
#[derive(Clone, Copy, Debug)]
pub struct PeakCaInput {
    pub age: u8,
    pub ca: i16,
    pub pa: i16,
    pub is_goalkeeper: bool,
    pub professionalism: u8,
    pub ambition: u8,
    pub determination: u8,
    pub injury_proneness: u8,
    pub natural_fitness: u8,
    pub club_training_facilities: Option<u8>,
}

/// Actionable recruitment verdict for a player's development outlook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeakCaVerdict {
    /// High ceiling with strong mentality & low injury risk.
    MustBuy,
    /// Solid upside worth monitoring or developing carefully.
    Monitor,
    /// High raw PA headroom (`PA - CA >= 18`) undermined by poor mentality, injury proneness, or late age.
    PaTrap,
    /// Already at or near maximum potential.
    Peaked,
    /// Past prime age with physical regression risk.
    Declining,
}

impl PeakCaVerdict {
    pub const fn label_en(self) -> &'static str {
        match self {
            Self::MustBuy => "Buy Now",
            Self::Monitor => "Monitor",
            Self::PaTrap => "PA Trap",
            Self::Peaked => "At Peak",
            Self::Declining => "Declining",
        }
    }

    pub const fn label_vi(self) -> &'static str {
        match self {
            Self::MustBuy => "Nên mua ngay",
            Self::Monitor => "Theo dõi",
            Self::PaTrap => "Bẫy PA (Rủi ro cao)",
            Self::Peaked => "Đã chạm đỉnh",
            Self::Declining => "Đang xuống dốc",
        }
    }
}

/// Individual explainable factor influencing the Peak CA projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeakCaDriver {
    pub positive: bool,
    pub en: String,
    pub vi: String,
}

/// Realistic development projection & probability of reaching full PA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeakCaPrediction {
    pub realistic_peak_ca: i16,
    pub remaining_realistic_gain: i16,
    pub reach_pa_probability: u8,
    pub peak_age: u8,
    pub verdict: PeakCaVerdict,
    pub drivers: Vec<PeakCaDriver>,
}

/// Predicts realistic Peak CA, PA completion probability (`0..=100%`), and PA Trap risks.
///
/// Returns `None` when `CA <= 0`, `PA <= 0`, or `PA < CA`.
#[must_use]
pub fn predict_peak_ca(input: PeakCaInput) -> Option<PeakCaPrediction> {
    if input.ca <= 0 || input.pa <= 0 || input.pa < input.ca {
        return None;
    }
    let gap = (input.pa - input.ca).max(0);
    let peak_age: u8 = if input.is_goalkeeper {
        if input.natural_fitness >= 15 { 32 } else { 30 }
    } else if input.natural_fitness >= 16 {
        29
    } else if input.natural_fitness >= 12 {
        28
    } else {
        26
    };

    let mut drivers = Vec::new();
    let pro = input.professionalism.clamp(1, 20);
    let amb = input.ambition.clamp(1, 20);
    let det = input.determination.clamp(1, 20);
    let inj = input.injury_proneness.clamp(1, 20);
    let nat = input.natural_fitness.clamp(1, 20);
    let fac = input.club_training_facilities.unwrap_or(13).clamp(1, 20);

    // 1. Mentality growth multiplier (FM development engine heavily weights Professionalism > Ambition > Det).
    let dev_mentality = f32::from(pro) * 0.55 + f32::from(amb) * 0.25 + f32::from(det) * 0.20;
    let mentality_factor = (0.35 + (dev_mentality - 4.0) / 16.0 * 0.72).clamp(0.30, 1.08);

    // 2. Age runway multiplier (development slows sharply after 23–24 for outfield, 26 for GK).
    let fast_growth_cutoff: u8 = if input.is_goalkeeper { 27 } else { 24 };
    let years_to_peak = i32::from(peak_age) - i32::from(input.age);
    let age_factor: f32 = if years_to_peak <= 0 {
        0.08
    } else if input.age <= 20 {
        1.0
    } else if input.age <= fast_growth_cutoff {
        0.78 + 0.05 * f32::from(fast_growth_cutoff - input.age)
    } else {
        (f32::from(years_to_peak as u8) / 7.0).clamp(0.18, 0.65)
    };

    // 3. Injury penalty (high injury proneness steals match minutes & resets training rhythm).
    let injury_factor: f32 = if inj <= 8 {
        1.04
    } else if inj <= 12 {
        0.96
    } else if inj <= 15 {
        0.82
    } else {
        (0.75 - f32::from(inj - 15) * 0.07).clamp(0.42, 0.75)
    };

    // 4. Club training environment modifier.
    let facility_factor: f32 = (0.84 + f32::from(fac) * 0.01).clamp(0.85, 1.04);

    // Realizable fraction of remaining `PA - CA` headroom.
    let annual_capacity = if input.age <= 21 {
        14.0
    } else if input.age <= 24 {
        9.5
    } else if input.age <= peak_age {
        5.5
    } else {
        1.0
    };
    let max_runway_gain = (years_to_peak.max(0) as f32)
        * annual_capacity
        * mentality_factor
        * injury_factor
        * facility_factor;
    let completion_ratio = if gap == 0 {
        1.0
    } else {
        let weighted =
            (mentality_factor * age_factor * injury_factor * facility_factor).clamp(0.05, 1.0);
        let runway_cap = (max_runway_gain / f32::from(gap)).clamp(0.05, 1.0);
        weighted.min(runway_cap)
    };

    let realistic_gain = (f32::from(gap) * completion_ratio).round() as i16;
    let realistic_peak_ca = (input.ca + realistic_gain).clamp(input.ca, input.pa);
    let reach_pa_probability = if gap <= 3 {
        98
    } else {
        (completion_ratio * 100.0).round().clamp(5.0, 96.0) as u8
    };

    // Explainable drivers (strictly from real observed attributes).
    if pro >= 15 {
        drivers.push(PeakCaDriver {
            positive: true,
            en: format!("Elite Professionalism ({pro}/20)"),
            vi: format!("Chuyên nghiệp rất cao ({pro}/20)"),
        });
    } else if pro <= 8 {
        drivers.push(PeakCaDriver {
            positive: false,
            en: format!("Low Professionalism ({pro}/20) stalls growth"),
            vi: format!("Chuyên nghiệp thấp ({pro}/20) kìm hãm phát triển"),
        });
    }
    if amb >= 15 && det >= 14 {
        drivers.push(PeakCaDriver {
            positive: true,
            en: format!("Strong drive (Amb {amb} · Det {det})"),
            vi: format!("Khát khao lớn (Tham vọng {amb} · Quyết tâm {det})"),
        });
    } else if amb <= 7 {
        drivers.push(PeakCaDriver {
            positive: false,
            en: format!("Low Ambition ({amb}/20)"),
            vi: format!("Tham vọng thấp ({amb}/20)"),
        });
    }
    if inj >= 14 {
        drivers.push(PeakCaDriver {
            positive: false,
            en: format!("Injury-prone ({inj}/20) disrupts match rhythm"),
            vi: format!("Dễ chấn thương ({inj}/20) làm đứt mạch tăng trưởng"),
        });
    } else if inj <= 6 {
        drivers.push(PeakCaDriver {
            positive: true,
            en: format!("Durable body (Injury Proneness {inj}/20)"),
            vi: format!("Ít chấn thương (Nguy cơ {inj}/20)"),
        });
    }
    if let Some(f) = input.club_training_facilities {
        if f >= 16 {
            drivers.push(PeakCaDriver {
                positive: true,
                en: format!("Top training facilities ({f}/20)"),
                vi: format!("Cơ sở tập luyện hàng đầu ({f}/20)"),
            });
        } else if f <= 9 {
            drivers.push(PeakCaDriver {
                positive: false,
                en: format!("Weak club training ({f}/20)"),
                vi: format!("Cơ sở tập luyện CLB yếu ({f}/20)"),
            });
        }
    }
    if input.age >= 24 && gap >= 20 && !input.is_goalkeeper {
        drivers.push(PeakCaDriver {
            positive: false,
            en: format!("Late age ({}) with +{gap} CA still unfulfilled", input.age),
            vi: format!("Đã {} tuổi nhưng còn thiếu +{gap} CA", input.age),
        });
    }
    drivers.truncate(4);

    // Verdict classification
    let decline_age: u8 = if input.is_goalkeeper { 34 } else { 30 };
    let verdict = if input.age >= decline_age && (nat < 15 || input.age >= decline_age + 2) {
        PeakCaVerdict::Declining
    } else if gap >= 18 && (reach_pa_probability < 42 || pro <= 8 || inj >= 16) {
        PeakCaVerdict::PaTrap
    } else if gap <= 6 {
        PeakCaVerdict::Peaked
    } else if reach_pa_probability >= 65 && (realistic_peak_ca >= 150 || realistic_gain >= 18) {
        PeakCaVerdict::MustBuy
    } else {
        PeakCaVerdict::Monitor
    };

    Some(PeakCaPrediction {
        realistic_peak_ca,
        remaining_realistic_gain: realistic_peak_ca - input.ca,
        reach_pa_probability,
        peak_age,
        verdict,
        drivers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_pro_wonderkid_is_must_buy_with_high_probability() {
        let pred = predict_peak_ca(PeakCaInput {
            age: 18,
            ca: 122,
            pa: 174,
            is_goalkeeper: false,
            professionalism: 18,
            ambition: 17,
            determination: 16,
            injury_proneness: 5,
            natural_fitness: 15,
            club_training_facilities: Some(18),
        })
        .unwrap();
        assert_eq!(pred.verdict, PeakCaVerdict::MustBuy);
        assert!(
            pred.reach_pa_probability >= 75,
            "got {}",
            pred.reach_pa_probability
        );
        assert!(
            pred.realistic_peak_ca >= 162,
            "got {}",
            pred.realistic_peak_ca
        );
    }

    #[test]
    fn lazy_injury_prone_high_pa_player_triggers_pa_trap() {
        let pred = predict_peak_ca(PeakCaInput {
            age: 22,
            ca: 125,
            pa: 175,
            is_goalkeeper: false,
            professionalism: 6,
            ambition: 7,
            determination: 8,
            injury_proneness: 17,
            natural_fitness: 10,
            club_training_facilities: Some(12),
        })
        .unwrap();
        assert_eq!(pred.verdict, PeakCaVerdict::PaTrap);
        assert!(
            pred.reach_pa_probability < 40,
            "got {}",
            pred.reach_pa_probability
        );
        assert!(
            pred.realistic_peak_ca < 150,
            "got {}",
            pred.realistic_peak_ca
        );
    }

    #[test]
    fn veteran_over_31_is_marked_declining() {
        let pred = predict_peak_ca(PeakCaInput {
            age: 32,
            ca: 152,
            pa: 160,
            is_goalkeeper: false,
            professionalism: 15,
            ambition: 14,
            determination: 15,
            injury_proneness: 9,
            natural_fitness: 12,
            club_training_facilities: Some(15),
        })
        .unwrap();
        assert_eq!(pred.verdict, PeakCaVerdict::Declining);
    }
}
