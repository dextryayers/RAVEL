//! Deterministic performance budget evaluation.
//!
//! Missing measurements are first-class `unavailable` states. The report
//! aggregates only named samples and never fabricates a zero or percentage.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Minimum compatible samples before a budget may pass or fail (PHASE-18
/// ratification: single runs are tracked warnings, never verdicts).
pub const MIN_SAMPLES_PER_BUDGET: usize = 3;

/// One explicit performance budget.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerformanceBudget {
    /// Stable metric name.
    pub metric: String,
    /// Unit of both budget and measurements.
    pub unit: String,
    /// Maximum allowed observed percentile value.
    pub max_value: f64,
}

impl PerformanceBudget {
    fn validate(&self) -> Result<(), PerformanceError> {
        if self.metric.trim().is_empty()
            || self.unit.trim().is_empty()
            || !self.max_value.is_finite()
            || self.max_value < 0.0
        {
            return Err(PerformanceError::Invalid("budget fields are invalid".into()));
        }
        Ok(())
    }
}

/// One named measurement sample.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    /// Metric name.
    pub metric: String,
    /// Unit.
    pub unit: String,
    /// Observed value; `None` means the producer could not measure it.
    pub value: Option<f64>,
    /// Fixture/run identifier.
    pub sample_id: String,
}

impl Measurement {
    fn validate(&self) -> Result<(), PerformanceError> {
        if self.metric.trim().is_empty() || self.unit.trim().is_empty() || self.sample_id.trim().is_empty()
        {
            return Err(PerformanceError::Invalid("measurement identity is incomplete".into()));
        }
        if self.value.is_some_and(|value| !value.is_finite() || value < 0.0) {
            return Err(PerformanceError::Invalid("measurement value is invalid".into()));
        }
        Ok(())
    }
}

/// Budget evaluation status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetStatus {
    /// Measurement exists and remains under the budget.
    Passed,
    /// Measurement exists and exceeds the budget.
    Exceeded,
    /// No compatible measurement exists.
    Unavailable,
    /// Input was malformed.
    Invalid,
}

/// One budget result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BudgetResult {
    /// Budget identity.
    pub metric: String,
    /// Unit.
    pub unit: String,
    /// Observed p95 value, when available.
    pub observed: Option<f64>,
    /// Number of compatible samples.
    pub sample_count: usize,
    /// Evaluation status.
    pub status: BudgetStatus,
    /// Safe explanation.
    pub detail: String,
}

/// Deterministic performance report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerformanceReport {
    /// Report schema revision.
    pub revision: u32,
    /// Evaluated budgets.
    pub results: Vec<BudgetResult>,
    /// Whether upstream collection was truncated.
    pub truncated: bool,
    /// Disclosure of missing or bounded data.
    pub disclosure: String,
}

impl PerformanceReport {
    /// Evaluate budgets against compatible named samples.
    pub fn evaluate(
        budgets: &[PerformanceBudget],
        measurements: &[Measurement],
        truncated: bool,
    ) -> Result<Self, PerformanceError> {
        for budget in budgets {
            budget.validate()?;
        }
        for measurement in measurements {
            measurement.validate()?;
        }
        let mut identities = BTreeSet::new();
        for budget in budgets {
            if !identities.insert((budget.metric.clone(), budget.unit.clone())) {
                return Err(PerformanceError::Invalid(format!(
                    "duplicate budget for {} ({})",
                    budget.metric, budget.unit
                )));
            }
        }
        let mut groups: BTreeMap<(&str, &str), Vec<f64>> = BTreeMap::new();
        for measurement in measurements {
            if let Some(value) = measurement.value {
                groups
                    .entry((&measurement.metric, &measurement.unit))
                    .or_default()
                    .push(value);
            }
        }
        let results = budgets
            .iter()
            .map(|budget| {
                let values = groups.get(&(budget.metric.as_str(), budget.unit.as_str()));
                let observed = values.and_then(|values| percentile(values, 95));
                let count = values.map_or(0, Vec::len);
                let (status, detail) = match observed {
                    Some(_) if count < MIN_SAMPLES_PER_BUDGET => (
                        BudgetStatus::Unavailable,
                        format!(
                            "insufficient samples: {count} < {MIN_SAMPLES_PER_BUDGET} required to ratify this budget"
                        ),
                    ),
                    Some(value) if value <= budget.max_value => (
                        BudgetStatus::Passed,
                        format!("p95 {:.3} {} <= budget {:.3} {}", value, budget.unit, budget.max_value, budget.unit),
                    ),
                    Some(value) => (
                        BudgetStatus::Exceeded,
                        format!("p95 {:.3} {} > budget {:.3} {}", value, budget.unit, budget.max_value, budget.unit),
                    ),
                    None => (
                        BudgetStatus::Unavailable,
                        "no compatible measurement was supplied".into(),
                    ),
                };
                BudgetResult {
                    metric: budget.metric.clone(),
                    unit: budget.unit.clone(),
                    observed,
                    sample_count: values.map_or(0, Vec::len),
                    status,
                    detail,
                }
            })
            .collect();
        let disclosure = if truncated {
            "Performance collection was truncated; results are bounded and not a complete run.".into()
        } else {
            "Performance results are based only on named compatible measurements; unavailable metrics are not treated as zero.".into()
        };
        Ok(Self {
            revision: 1,
            results,
            truncated,
            disclosure,
        })
    }
}

/// Calculate a nearest-rank percentile from finite non-negative values.
pub fn percentile(values: &[f64], percentile: u8) -> Option<f64> {
    if values.is_empty() || percentile > 100 || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((usize::from(percentile) * sorted.len()).saturating_add(99) / 100)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    sorted.get(rank).copied()
}

/// Performance report errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PerformanceError {
    /// Input failed validation.
    Invalid(String),
}

impl std::fmt::Display for PerformanceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PerformanceError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget(metric: &str, max: f64) -> PerformanceBudget {
        PerformanceBudget {
            metric: metric.into(),
            unit: "ms".into(),
            max_value: max,
        }
    }

    fn measurement(metric: &str, value: f64) -> Measurement {
        Measurement {
            metric: metric.into(),
            unit: "ms".into(),
            value: Some(value),
            sample_id: "fixture".into(),
        }
    }

    #[test]
    fn evaluates_pass_and_exceeded_budgets_from_real_samples() {
        let report = PerformanceReport::evaluate(
            &[budget("disassembly", 20.0)],
            &[
                measurement("disassembly", 12.0),
                measurement("disassembly", 24.0),
                measurement("disassembly", 10.0),
            ],
            false,
        )
        .expect("report");
        assert_eq!(report.results[0].status, BudgetStatus::Exceeded);
        assert_eq!(report.results[0].observed, Some(24.0));
    }

    #[test]
    fn missing_measurement_is_unavailable_not_zero() {
        let report = PerformanceReport::evaluate(&[budget("graph", 50.0)], &[], false)
            .expect("report");
        assert_eq!(report.results[0].status, BudgetStatus::Unavailable);
        assert_eq!(report.results[0].observed, None);
    }

    #[test]
    fn single_sample_cannot_ratify_a_budget() {
        let one = PerformanceReport::evaluate(
            &[budget("disassembly", 20.0)],
            &[measurement("disassembly", 1.0)],
            false,
        )
        .expect("report");
        assert_eq!(one.results[0].status, BudgetStatus::Unavailable);
        assert_eq!(one.results[0].sample_count, 1);
        assert!(one.results[0].detail.contains("3"), "{}", one.results[0].detail);

        let two = PerformanceReport::evaluate(
            &[budget("disassembly", 20.0)],
            &[measurement("disassembly", 1.0), measurement("disassembly", 2.0)],
            false,
        )
        .expect("report");
        assert_eq!(two.results[0].status, BudgetStatus::Unavailable);
    }

    #[test]
    fn duplicate_budgets_are_rejected() {
        let result = PerformanceReport::evaluate(
            &[budget("disassembly", 20.0), budget("disassembly", 30.0)],
            &[measurement("disassembly", 1.0)],
            false,
        );
        assert!(result.is_err());
    }

    #[test]
    fn percentile_aggregation_is_deterministic_and_truncation_is_disclosed() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(percentile(&values, 95), Some(5.0));
        let report = PerformanceReport::evaluate(
            &[budget("ipc", 10.0)],
            &[measurement("ipc", 1.0)],
            true,
        )
        .expect("report");
        assert!(report.truncated);
        assert!(report.disclosure.contains("truncated"));
    }
}
