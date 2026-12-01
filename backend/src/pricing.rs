use std::collections::BTreeMap;

use rust_decimal::Decimal;

pub const OFFICIAL_SOURCE: &str =
    "https://learn.chatgpt.com/docs/pricing?codex-pricing-plans=individual";
pub const OFFICIAL_VERSION: &str = "codex-individual-2026-11-30-1";
pub const OFFICIAL_OBSERVED_AT_MS: i64 = 1_795_996_800_000;

const MILLION: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);
const MULTIPLIER_EFFECTIVE_UNTIL_MS: i64 = 1_801_526_400_000; // 2027-01-01 UTC

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Speed {
    Standard,
    Fast,
    Ultrafast,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpeedStatus {
    Standard,
    Multiplier,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Usage {
    /// Total input tokens, including cached and cache-write input.
    pub input: u64,
    pub cached_input: u64,
    /// Output includes reasoning tokens.
    pub output: u64,
    pub reasoning: u64,
    /// Subset of uncached input; charged at the ordinary input rate.
    pub cache_write_input: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelRate {
    pub input_per_million: Decimal,
    pub cached_input_per_million: Decimal,
    pub output_per_million: Decimal,
}

impl ModelRate {
    pub fn new(
        input: Decimal,
        cached_input: Decimal,
        output: Decimal,
    ) -> Result<Self, PricingError> {
        if input <= Decimal::ZERO || output <= Decimal::ZERO || cached_input < Decimal::ZERO {
            return Err(PricingError::InvalidRate);
        }
        Ok(Self {
            input_per_million: input,
            cached_input_per_million: cached_input,
            output_per_million: output,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpeedRate {
    pub speed: Speed,
    pub multiplier: Decimal,
    pub effective_from_ms: i64,
    pub effective_until_ms: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateVersion {
    pub id: String,
    pub source: String,
    pub observed_at_ms: i64,
    /// Inclusive. `None` means the start date is unknown and cannot price events.
    pub effective_from_ms: Option<i64>,
    /// Exclusive.
    pub effective_until_ms: Option<i64>,
    pub models: BTreeMap<String, ModelRate>,
    pub speed_rates: BTreeMap<String, Vec<SpeedRate>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Estimate {
    Priced {
        credits: Decimal,
        rate_version: String,
        speed: SpeedStatus,
    },
    Unpriced(UnpricedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnpricedReason {
    UnknownModel,
    UnknownEventTime,
    NoApplicableRate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PricingError {
    InvalidRate,
    InvalidDateRange,
    InvalidSpeedRate,
    InvalidUsage,
    OverlappingVersions,
    ArithmeticOverflow,
}

#[derive(Clone, Debug, Default)]
pub struct PriceBook {
    versions: Vec<RateVersion>,
}

impl PriceBook {
    pub fn new(versions: Vec<RateVersion>) -> Result<Self, PricingError> {
        for version in &versions {
            if version.id.is_empty() || version.source.is_empty() || version.observed_at_ms < 0 {
                return Err(PricingError::InvalidDateRange);
            }
            if version
                .effective_from_ms
                .zip(version.effective_until_ms)
                .is_some_and(|(from, until)| from >= until)
            {
                return Err(PricingError::InvalidDateRange);
            }
            for rate in version.models.values() {
                ModelRate::new(
                    rate.input_per_million,
                    rate.cached_input_per_million,
                    rate.output_per_million,
                )?;
            }
            for periods in version.speed_rates.values() {
                for period in periods {
                    if period.multiplier <= Decimal::ZERO
                        || period.effective_from_ms < 0
                        || period
                            .effective_until_ms
                            .is_some_and(|until| period.effective_from_ms >= until)
                    {
                        return Err(PricingError::InvalidSpeedRate);
                    }
                }
            }
        }
        for (index, left) in versions.iter().enumerate() {
            for right in &versions[index + 1..] {
                if left
                    .models
                    .keys()
                    .any(|model| right.models.contains_key(model))
                    && windows_overlap(left, right)
                {
                    return Err(PricingError::OverlappingVersions);
                }
            }
        }
        Ok(Self { versions })
    }

    pub fn versions(&self) -> &[RateVersion] {
        &self.versions
    }

    pub fn official_individual() -> Self {
        let mut models = BTreeMap::new();
        let mut add = |model: &str, input: &str, cached: &str, output: &str| {
            models.insert(
                model.to_owned(),
                ModelRate::new(
                    input.parse().expect("valid official input rate"),
                    cached.parse().expect("valid official cached-input rate"),
                    output.parse().expect("valid official output rate"),
                )
                .expect("valid official rate"),
            );
        };
        add("gpt-6.2-astra", "200", "10", "1000");
        add("gpt-6-astra", "250", "25", "1250");
        add("gpt-6.2-sol", "50", "2.5", "250");
        add("gpt-6.1-sol", "50", "2.5", "250");
        add("gpt-6.1-terra", "25", "1.25", "125");
        add("gpt-6-sol", "50", "5", "250");
        add("gpt-6-luna", "2.5", "0.25", "12.5");
        add("gpt-5.6-sol", "100", "10", "500");
        add("daybreak-blue", "100", "10", "500");
        add("daybreak-red", "312.5", "31.25", "1875");
        add("gpt-5.6-terra", "50", "5", "300");
        add("gpt-5.6-luna", "5", "0.5", "30");
        add("gpt-6-rosalind-research", "250", "25", "1250");
        add("gpt-5.5-rosalind-research", "125", "12.5", "625");
        add("gpt-5.5-rosalind-discovery", "125", "12.5", "625");

        let mut speed_rates = BTreeMap::new();
        for model in ["gpt-6.2-sol", "gpt-6.1-terra", "gpt-6-luna"] {
            speed_rates.insert(
                model.to_owned(),
                vec![speed_rate(Speed::Fast, "2", OFFICIAL_OBSERVED_AT_MS, None)],
            );
        }
        for model in ["gpt-6.2-astra", "gpt-6.2-sol"] {
            speed_rates
                .entry(model.to_owned())
                .or_insert_with(Vec::new)
                .push(speed_rate(
                    Speed::Ultrafast,
                    "3",
                    OFFICIAL_OBSERVED_AT_MS,
                    Some(MULTIPLIER_EFFECTIVE_UNTIL_MS),
                ));
            speed_rates.get_mut(model).unwrap().push(speed_rate(
                Speed::Ultrafast,
                "6",
                MULTIPLIER_EFFECTIVE_UNTIL_MS,
                None,
            ));
        }
        for model in ["gpt-6-astra", "gpt-6.1-sol"] {
            speed_rates
                .entry(model.to_owned())
                .or_insert_with(Vec::new)
                .push(speed_rate(
                    Speed::Ultrafast,
                    "6",
                    OFFICIAL_OBSERVED_AT_MS,
                    None,
                ));
        }

        Self::new(vec![RateVersion {
            id: OFFICIAL_VERSION.to_owned(),
            source: OFFICIAL_SOURCE.to_owned(),
            observed_at_ms: OFFICIAL_OBSERVED_AT_MS,
            effective_from_ms: Some(OFFICIAL_OBSERVED_AT_MS),
            effective_until_ms: None,
            models,
            speed_rates,
        }])
        .expect("valid official rate schedule")
    }

    pub fn estimate(
        &self,
        model: &str,
        event_at_ms: Option<i64>,
        speed: Option<Speed>,
        usage: Usage,
    ) -> Result<Estimate, PricingError> {
        validate_usage(usage)?;
        let Some(event_at_ms) = event_at_ms.filter(|time| *time >= 0) else {
            return Ok(Estimate::Unpriced(UnpricedReason::UnknownEventTime));
        };
        let model = model.trim().to_ascii_lowercase();
        let matching: Vec<_> = self
            .versions
            .iter()
            .filter(|version| applies(version, event_at_ms) && version.models.contains_key(&model))
            .collect();
        let version = match matching.as_slice() {
            [] => {
                let known_model = self
                    .versions
                    .iter()
                    .any(|version| version.models.contains_key(&model));
                return Ok(Estimate::Unpriced(if known_model {
                    UnpricedReason::NoApplicableRate
                } else {
                    UnpricedReason::UnknownModel
                }));
            }
            [version] => *version,
            _ => return Err(PricingError::OverlappingVersions),
        };
        let rate = &version.models[&model];
        let uncached = usage.input - usage.cached_input;
        let input_cost = Decimal::from(uncached)
            .checked_mul(rate.input_per_million)
            .ok_or(PricingError::ArithmeticOverflow)?;
        let cached_cost = Decimal::from(usage.cached_input)
            .checked_mul(rate.cached_input_per_million)
            .ok_or(PricingError::ArithmeticOverflow)?;
        let output_cost = Decimal::from(usage.output)
            .checked_mul(rate.output_per_million)
            .ok_or(PricingError::ArithmeticOverflow)?;
        let mut credits = input_cost
            .checked_add(cached_cost)
            .and_then(|sum| sum.checked_add(output_cost))
            .and_then(|sum| sum.checked_div(MILLION))
            .ok_or(PricingError::ArithmeticOverflow)?;

        let speed_status = match speed {
            None => SpeedStatus::Unknown,
            Some(Speed::Standard) => SpeedStatus::Standard,
            Some(speed) => match version.speed_rates.get(&model).and_then(|periods| {
                periods.iter().find(|period| {
                    period.speed == speed
                        && event_at_ms >= period.effective_from_ms
                        && period
                            .effective_until_ms
                            .is_none_or(|until| event_at_ms < until)
                })
            }) {
                Some(period) => {
                    credits = credits
                        .checked_mul(period.multiplier)
                        .ok_or(PricingError::ArithmeticOverflow)?;
                    SpeedStatus::Multiplier
                }
                None => SpeedStatus::Unknown,
            },
        };
        Ok(Estimate::Priced {
            credits,
            rate_version: version.id.clone(),
            speed: speed_status,
        })
    }
}

fn speed_rate(speed: Speed, multiplier: &str, from: i64, until: Option<i64>) -> SpeedRate {
    SpeedRate {
        speed,
        multiplier: multiplier.parse().expect("valid official speed multiplier"),
        effective_from_ms: from,
        effective_until_ms: until,
    }
}

fn validate_usage(usage: Usage) -> Result<(), PricingError> {
    let uncached = usage
        .input
        .checked_sub(usage.cached_input)
        .ok_or(PricingError::InvalidUsage)?;
    if usage.reasoning > usage.output || usage.cache_write_input > uncached {
        return Err(PricingError::InvalidUsage);
    }
    Ok(())
}

fn applies(version: &RateVersion, event_at_ms: i64) -> bool {
    version
        .effective_from_ms
        .is_some_and(|from| event_at_ms >= from)
        && version
            .effective_until_ms
            .is_none_or(|until| event_at_ms < until)
}

fn windows_overlap(left: &RateVersion, right: &RateVersion) -> bool {
    let left_start = left.effective_from_ms.unwrap_or(i64::MIN);
    let right_start = right.effective_from_ms.unwrap_or(i64::MIN);
    let left_end = left.effective_until_ms.unwrap_or(i64::MAX);
    let right_end = right.effective_until_ms.unwrap_or(i64::MAX);
    left_start < right_end && right_start < left_end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage() -> Usage {
        Usage {
            input: 1_000_000,
            cached_input: 200_000,
            output: 100_000,
            reasoning: 40_000,
            cache_write_input: 100_000,
        }
    }

    #[test]
    fn prices_uncached_cached_and_output_once() {
        let book = PriceBook::official_individual();
        let result = book
            .estimate(
                "GPT-6.2-SOL",
                Some(OFFICIAL_OBSERVED_AT_MS),
                Some(Speed::Standard),
                usage(),
            )
            .unwrap();
        assert_eq!(
            result,
            Estimate::Priced {
                credits: "65.5".parse().unwrap(),
                rate_version: OFFICIAL_VERSION.to_owned(),
                speed: SpeedStatus::Standard,
            }
        );
    }

    #[test]
    fn cache_writes_and_reasoning_are_not_added_twice() {
        let book = PriceBook::official_individual();
        let mut counts = usage();
        counts.cache_write_input = 0;
        counts.reasoning = 0;
        let without_subsets = book
            .estimate(
                "gpt-6.2-sol",
                Some(OFFICIAL_OBSERVED_AT_MS),
                Some(Speed::Standard),
                counts,
            )
            .unwrap();
        assert_eq!(
            without_subsets,
            book.estimate(
                "gpt-6.2-sol",
                Some(OFFICIAL_OBSERVED_AT_MS),
                Some(Speed::Standard),
                usage()
            )
            .unwrap()
        );
    }

    #[test]
    fn unknown_speed_keeps_standard_baseline_and_is_marked() {
        let result = PriceBook::official_individual()
            .estimate("gpt-6.2-sol", Some(OFFICIAL_OBSERVED_AT_MS), None, usage())
            .unwrap();
        assert!(matches!(
            result,
            Estimate::Priced {
                speed: SpeedStatus::Unknown,
                ..
            }
        ));
    }

    #[test]
    fn published_multiplier_and_period_boundary_are_applied() {
        let book = PriceBook::official_individual();
        let fast = book
            .estimate(
                "gpt-6.2-sol",
                Some(OFFICIAL_OBSERVED_AT_MS),
                Some(Speed::Fast),
                usage(),
            )
            .unwrap();
        assert!(
            matches!(fast, Estimate::Priced { credits, speed: SpeedStatus::Multiplier, .. } if credits == "131".parse().unwrap())
        );
        let ultra_after_change = book
            .estimate(
                "gpt-6.2-sol",
                Some(MULTIPLIER_EFFECTIVE_UNTIL_MS),
                Some(Speed::Ultrafast),
                usage(),
            )
            .unwrap();
        assert!(
            matches!(ultra_after_change, Estimate::Priced { credits, .. } if credits == "393".parse().unwrap())
        );
    }

    #[test]
    fn unknown_models_and_pre_observation_history_are_unpriced() {
        let book = PriceBook::official_individual();
        assert_eq!(
            book.estimate("new-model", Some(OFFICIAL_OBSERVED_AT_MS), None, usage())
                .unwrap(),
            Estimate::Unpriced(UnpricedReason::UnknownModel)
        );
        assert_eq!(
            book.estimate(
                "gpt-6.2-sol",
                Some(OFFICIAL_OBSERVED_AT_MS - 1),
                None,
                usage()
            )
            .unwrap(),
            Estimate::Unpriced(UnpricedReason::NoApplicableRate)
        );
    }

    #[test]
    fn rejects_invalid_counters_and_rates_but_accepts_zero_usage() {
        let book = PriceBook::official_individual();
        let mut invalid = usage();
        invalid.cached_input = invalid.input + 1;
        assert_eq!(
            book.estimate("gpt-6.2-sol", Some(OFFICIAL_OBSERVED_AT_MS), None, invalid),
            Err(PricingError::InvalidUsage)
        );
        assert_eq!(
            ModelRate::new(Decimal::ZERO, Decimal::ZERO, Decimal::ONE),
            Err(PricingError::InvalidRate)
        );
        let mut zero = usage();
        zero.input = 0;
        zero.cached_input = 0;
        zero.output = 0;
        zero.reasoning = 0;
        zero.cache_write_input = 0;
        assert!(
            matches!(book.estimate("gpt-6.2-sol", Some(OFFICIAL_OBSERVED_AT_MS), None, zero), Ok(Estimate::Priced { credits, .. }) if credits == Decimal::ZERO)
        );
    }
}
