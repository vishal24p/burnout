use std::collections::BTreeMap;

use rust_decimal::Decimal;
use serde::Serialize;

use crate::pricing::{
    Estimate, PriceBook, SpeedStatus, UnpricedReason, Usage, OFFICIAL_SOURCE, OFFICIAL_VERSION,
};
use crate::store::{Overview, ProjectRecord, SessionRecord, UsageTotals};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CreditView {
    Priced {
        credits: String,
        #[serde(rename = "rateVersion")]
        rate_version: String,
        speed: String,
    },
    Unpriced {
        reason: String,
    },
    None,
    Mixed {
        credits: String,
        priced: u32,
        unpriced: u32,
        speed: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    #[serde(flatten)]
    pub session: SessionRecord,
    pub estimate: CreditView,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub path: String,
    pub consent: String,
    pub updated_at: i64,
    pub session_count: i64,
    pub usage: Option<UsageTotals>,
    pub incomplete: bool,
    pub estimate: CreditView,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupSummary {
    pub role: String,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub thread_count: i64,
    pub usage: Option<UsageTotals>,
    pub incomplete: bool,
    pub estimate: CreditView,
    pub thread_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyPoint {
    pub date: String,
    pub session_count: i64,
    pub usage: Option<UsageTotals>,
    pub incomplete: bool,
    pub estimate: CreditView,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingInfo {
    pub source: String,
    pub version: String,
    pub models: Vec<PricingModel>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingModel {
    pub model: String,
    pub input_per_million: String,
    pub cached_input_per_million: String,
    pub output_per_million: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub has_codex_home: bool,
    pub overview: Overview,
    pub estimate: CreditView,
    pub approved_project_count: i64,
    pub pending_project_count: i64,
    pub projects: Vec<ProjectSummary>,
    pub sessions: Vec<SessionView>,
    pub agents: Vec<GroupSummary>,
    pub models: Vec<GroupSummary>,
    pub daily: Vec<DailyPoint>,
    pub pricing: PricingInfo,
}

pub fn build(
    has_codex_home: bool,
    overview: Overview,
    projects: Vec<ProjectRecord>,
    sessions: Vec<SessionRecord>,
) -> Dashboard {
    let book = PriceBook::official_individual();
    let sessions: Vec<SessionView> = sessions
        .into_iter()
        .map(|session| {
            let estimate = estimate_session(&book, &session);
            SessionView { session, estimate }
        })
        .collect();
    let approved_project_count = projects
        .iter()
        .filter(|project| project.consent == "usage_approved")
        .count() as i64;
    let pending_project_count = projects
        .iter()
        .filter(|project| project.consent != "usage_approved")
        .count() as i64;
    let estimate = combine(sessions.iter().map(|session| session.estimate.clone()));
    let agents = group(&sessions, GroupBy::Agent);
    let models = group(&sessions, GroupBy::Model);
    let daily = daily_points(&sessions);
    let projects = projects
        .into_iter()
        .map(|project| {
            let rows = sessions
                .iter()
                .filter(|session| session.session.project_path == project.path);
            let session_count = rows.clone().count() as i64;
            let incomplete = rows.clone().any(|session| {
                session.session.incomplete
                    || session
                        .session
                        .usage
                        .as_ref()
                        .is_some_and(|usage| usage.incomplete)
            });
            let usage = sum_usage(rows.clone().map(|session| session.session.usage.as_ref())).map(
                |mut usage| {
                    usage.incomplete |= incomplete;
                    usage
                },
            );
            let estimate = combine(rows.map(|session| session.estimate.clone()));
            ProjectSummary {
                path: project.path,
                consent: project.consent,
                updated_at: project.updated_at,
                session_count,
                usage,
                incomplete,
                estimate,
            }
        })
        .collect();
    Dashboard {
        has_codex_home,
        overview,
        estimate,
        approved_project_count,
        pending_project_count,
        projects,
        sessions,
        agents,
        models,
        daily,
        pricing: pricing_info(),
    }
}

pub fn build_range(
    has_codex_home: bool,
    mut overview: Overview,
    projects: Vec<ProjectRecord>,
    sessions: Vec<SessionRecord>,
    range: &str,
    now_ms: i64,
) -> Result<Dashboard, String> {
    let cutoff = match range {
        "week" => Some(now_ms.saturating_sub(7 * 86_400_000)),
        "month" => Some(now_ms.saturating_sub(30 * 86_400_000)),
        "all" => None,
        _ => return Err("Invalid dashboard range".into()),
    };
    let sessions: Vec<_> = sessions
        .into_iter()
        .filter(|session| cutoff.is_none_or(|cutoff| session.last_seen_at >= cutoff))
        .collect();
    overview.session_count = sessions.len() as i64;
    overview.usage = sum_usage(sessions.iter().map(|session| session.usage.as_ref()));
    overview.incomplete = overview.source_error_count > 0
        || sessions.iter().any(|session| {
            session.incomplete || session.usage.as_ref().is_some_and(|usage| usage.incomplete)
        });
    if let Some(usage) = overview.usage.as_mut() {
        usage.incomplete |= overview.incomplete;
    }
    Ok(build(has_codex_home, overview, projects, sessions))
}

fn pricing_info() -> PricingInfo {
    let book = PriceBook::official_individual();
    let version = book
        .versions()
        .iter()
        .find(|item| item.id == OFFICIAL_VERSION)
        .expect("official version");
    PricingInfo {
        source: OFFICIAL_SOURCE.to_owned(),
        version: OFFICIAL_VERSION.to_owned(),
        models: version
            .models
            .iter()
            .map(|(model, rate)| PricingModel {
                model: model.clone(),
                input_per_million: rate.input_per_million.to_string(),
                cached_input_per_million: rate.cached_input_per_million.to_string(),
                output_per_million: rate.output_per_million.to_string(),
            })
            .collect(),
    }
}

fn estimate_session(book: &PriceBook, session: &SessionRecord) -> CreditView {
    let Some(usage) = &session.usage else {
        return CreditView::None;
    };
    let Some(model) = session
        .model
        .as_deref()
        .filter(|model| !model.trim().is_empty())
    else {
        return CreditView::Unpriced {
            reason: "missing_model".into(),
        };
    };
    let Ok(input) = u64::try_from(usage.input) else {
        return CreditView::Unpriced {
            reason: "invalid_usage".into(),
        };
    };
    let Ok(cached_input) = u64::try_from(usage.cached_input) else {
        return CreditView::Unpriced {
            reason: "invalid_usage".into(),
        };
    };
    let Ok(output) = u64::try_from(usage.output) else {
        return CreditView::Unpriced {
            reason: "invalid_usage".into(),
        };
    };
    let Ok(reasoning) = u64::try_from(usage.reasoning) else {
        return CreditView::Unpriced {
            reason: "invalid_usage".into(),
        };
    };
    let Ok(cache_write_input) = u64::try_from(usage.cache_write_input) else {
        return CreditView::Unpriced {
            reason: "invalid_usage".into(),
        };
    };
    match book.estimate(
        model,
        Some(session.last_seen_at),
        None,
        Usage {
            input,
            cached_input,
            output,
            reasoning,
            cache_write_input,
        },
    ) {
        Ok(Estimate::Priced {
            credits,
            rate_version,
            speed,
        }) => CreditView::Priced {
            credits: credits.normalize().to_string(),
            rate_version,
            speed: speed_label(speed),
        },
        Ok(Estimate::Unpriced(reason)) => CreditView::Unpriced {
            reason: unpriced_label(reason),
        },
        Err(_) => CreditView::Unpriced {
            reason: "invalid_usage".into(),
        },
    }
}

fn speed_label(speed: SpeedStatus) -> String {
    match speed {
        SpeedStatus::Unknown => "unavailable".into(),
        SpeedStatus::Standard => "standard".into(),
        SpeedStatus::Multiplier => "multiplier".into(),
    }
}

fn unpriced_label(reason: UnpricedReason) -> String {
    match reason {
        UnpricedReason::UnknownModel => "unknown_model".into(),
        UnpricedReason::UnknownEventTime => "unknown_event_time".into(),
        UnpricedReason::NoApplicableRate => "no_applicable_rate".into(),
    }
}

fn combine(views: impl IntoIterator<Item = CreditView>) -> CreditView {
    let mut credits = Decimal::ZERO;
    let mut priced = 0u32;
    let mut unpriced = 0u32;
    let mut speed = "unavailable".to_owned();
    for view in views {
        match view {
            CreditView::None => {}
            CreditView::Priced {
                credits: value,
                speed: item_speed,
                ..
            } => {
                let Ok(parsed) = value.parse::<Decimal>() else {
                    unpriced += 1;
                    continue;
                };
                credits += parsed;
                priced += 1;
                speed = item_speed;
            }
            CreditView::Unpriced { .. } => unpriced += 1,
            CreditView::Mixed {
                credits: value,
                priced: mixed_priced,
                unpriced: mixed_unpriced,
                speed: item_speed,
            } => {
                if let Ok(parsed) = value.parse::<Decimal>() {
                    credits += parsed;
                }
                priced += mixed_priced;
                unpriced += mixed_unpriced;
                speed = item_speed;
            }
        }
    }
    if priced == 0 && unpriced == 0 {
        CreditView::None
    } else if unpriced == 0 {
        CreditView::Priced {
            credits: credits.normalize().to_string(),
            rate_version: OFFICIAL_VERSION.to_owned(),
            speed,
        }
    } else if priced == 0 {
        CreditView::Unpriced {
            reason: "unpriced".into(),
        }
    } else {
        CreditView::Mixed {
            credits: credits.normalize().to_string(),
            priced,
            unpriced,
            speed,
        }
    }
}

enum GroupBy {
    Agent,
    Model,
}

fn group(sessions: &[SessionView], by: GroupBy) -> Vec<GroupSummary> {
    let mut grouped: BTreeMap<(String, String, String), Vec<&SessionView>> = BTreeMap::new();
    for session in sessions {
        let role = session
            .session
            .agent_role
            .as_deref()
            .filter(|role| !role.trim().is_empty())
            .unwrap_or("Unknown role")
            .to_owned();
        let model = session.session.model.clone().unwrap_or_default();
        let effort = session.session.reasoning_effort.clone().unwrap_or_default();
        let key = match by {
            GroupBy::Agent => (role, model, effort),
            GroupBy::Model => (model, effort, String::new()),
        };
        grouped.entry(key).or_default().push(session);
    }
    let mut rows: Vec<GroupSummary> = grouped
        .into_iter()
        .map(|(key, rows)| {
            let usage = sum_usage(rows.iter().map(|row| row.session.usage.as_ref()));
            let incomplete = rows.iter().any(|row| {
                row.session.incomplete
                    || row
                        .session
                        .usage
                        .as_ref()
                        .is_some_and(|usage| usage.incomplete)
            });
            let usage = usage.map(|mut usage| {
                usage.incomplete |= incomplete;
                usage
            });
            let estimate = combine(rows.iter().map(|row| row.estimate.clone()));
            match by {
                GroupBy::Agent => GroupSummary {
                    role: key.0,
                    model: empty_to_none(key.1),
                    reasoning_effort: empty_to_none(key.2),
                    thread_count: rows.len() as i64,
                    usage,
                    incomplete,
                    estimate,
                    thread_ids: rows
                        .iter()
                        .map(|row| row.session.thread_id.clone())
                        .collect(),
                },
                GroupBy::Model => GroupSummary {
                    role: String::new(),
                    model: empty_to_none(key.0),
                    reasoning_effort: empty_to_none(key.1),
                    thread_count: rows.len() as i64,
                    usage,
                    incomplete,
                    estimate,
                    thread_ids: rows
                        .iter()
                        .map(|row| row.session.thread_id.clone())
                        .collect(),
                },
            }
        })
        .collect();
    rows.sort_by(|left, right| right.thread_count.cmp(&left.thread_count));
    rows
}

fn empty_to_none(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

fn sum_usage<'a>(usages: impl Iterator<Item = Option<&'a UsageTotals>>) -> Option<UsageTotals> {
    let mut total = UsageTotals::default();
    let mut any = false;
    for usage in usages.flatten() {
        any = true;
        total.input += usage.input;
        total.cached_input += usage.cached_input;
        total.output += usage.output;
        total.reasoning += usage.reasoning;
        total.cache_write_input += usage.cache_write_input;
        total.incomplete |= usage.incomplete;
    }
    any.then_some(total)
}

fn daily_points(sessions: &[SessionView]) -> Vec<DailyPoint> {
    let mut days: BTreeMap<String, Vec<&SessionView>> = BTreeMap::new();
    for session in sessions {
        days.entry(utc_date(session.session.last_seen_at))
            .or_default()
            .push(session);
    }
    days.into_iter()
        .map(|(date, rows)| {
            let incomplete = rows.iter().any(|row| {
                row.session.incomplete
                    || row
                        .session
                        .usage
                        .as_ref()
                        .is_some_and(|usage| usage.incomplete)
            });
            let usage =
                sum_usage(rows.iter().map(|row| row.session.usage.as_ref())).map(|mut usage| {
                    usage.incomplete |= incomplete;
                    usage
                });
            DailyPoint {
                date,
                session_count: rows.len() as i64,
                usage,
                incomplete,
                estimate: combine(rows.iter().map(|row| row.estimate.clone())),
            }
        })
        .collect()
}

fn utc_date(ms: i64) -> String {
    let days = (ms.max(0) / 1000).div_euclid(86_400) as i32;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant civil_from_days. `days` is days since 1970-01-01 UTC.
fn civil_from_days(days: i32) -> (i32, u32, u32) {
    let z = days as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pricing::OFFICIAL_OBSERVED_AT_MS;

    fn session(model: &str, input: i64, output: i64) -> SessionRecord {
        SessionRecord {
            thread_id: format!("t-{model}-{input}"),
            project_path: r"C:\proj".into(),
            parent_thread_id: None,
            forked_from_id: None,
            cwd: None,
            agent_role: Some("worker".into()),
            agent_nickname: Some("Scout".into()),
            model: Some(model.into()),
            reasoning_effort: Some("medium".into()),
            incomplete: false,
            first_seen_at: OFFICIAL_OBSERVED_AT_MS,
            last_seen_at: OFFICIAL_OBSERVED_AT_MS,
            usage: Some(UsageTotals {
                input,
                cached_input: 0,
                output,
                reasoning: 0,
                cache_write_input: 0,
                incomplete: false,
            }),
        }
    }

    #[test]
    fn filtered_dashboard_aggregates_only_selected_sessions() {
        let now = OFFICIAL_OBSERVED_AT_MS + 8 * 86_400_000;
        let mut inside = session("gpt-6.2-sol", 1_000_000, 0);
        inside.last_seen_at = now - 1;
        let mut unknown = session("mystery", 500_000, 0);
        unknown.last_seen_at = now;
        let mut outside = session("gpt-6.2-sol", 1_000_000, 0);
        outside.last_seen_at = now - 8 * 86_400_000;

        let dashboard = build_range(
            true,
            Overview {
                session_count: 3,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![],
            vec![inside, unknown, outside],
            "week",
            now,
        )
        .unwrap();

        assert_eq!(dashboard.overview.session_count, 2);
        assert_eq!(dashboard.overview.usage.as_ref().unwrap().input, 1_500_000);
        assert!(matches!(
            dashboard.estimate,
            CreditView::Mixed {
                priced: 1,
                unpriced: 1,
                ..
            }
        ));
        assert_eq!(
            dashboard
                .daily
                .iter()
                .map(|point| point.session_count)
                .sum::<i64>(),
            2
        );
        assert_eq!(
            dashboard
                .agents
                .iter()
                .map(|row| row.thread_count)
                .sum::<i64>(),
            2
        );
    }

    #[test]
    fn filtered_dashboard_includes_cutoff_and_handles_empty_ranges() {
        let now = OFFICIAL_OBSERVED_AT_MS + 8 * 86_400_000;
        let mut on_boundary = session("gpt-6.2-sol", 1_000_000, 0);
        on_boundary.last_seen_at = now - 7 * 86_400_000;
        let mut before_boundary = session("gpt-6.2-sol", 2_000_000, 0);
        before_boundary.last_seen_at = now - 7 * 86_400_000 - 1;
        let dashboard = build_range(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![],
            vec![on_boundary, before_boundary],
            "week",
            now,
        )
        .unwrap();
        assert_eq!(dashboard.sessions.len(), 1);
        assert_eq!(dashboard.daily.len(), 1);
        assert_eq!(dashboard.daily[0].date, utc_date(now - 7 * 86_400_000));

        let empty = build_range(
            true,
            Overview {
                session_count: 0,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![],
            vec![],
            "week",
            now,
        )
        .unwrap();
        assert_eq!(empty.overview.session_count, 0);
        assert!(empty.overview.usage.is_none());
        assert_eq!(empty.estimate, CreditView::None);
        assert!(empty.daily.is_empty());
    }

    #[test]
    fn filtered_overview_ignores_out_of_range_incomplete_sessions() {
        let now = OFFICIAL_OBSERVED_AT_MS + 8 * 86_400_000;
        let mut current = session("gpt-6.2-sol", 10, 0);
        current.last_seen_at = now;
        let mut old_incomplete = session("gpt-6.2-sol", 0, 0);
        old_incomplete.last_seen_at = now - 8 * 86_400_000;
        old_incomplete.usage = None;
        old_incomplete.incomplete = true;

        let dashboard = build_range(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: true,
                source_error_count: 0,
            },
            vec![],
            vec![current, old_incomplete],
            "week",
            now,
        )
        .unwrap();

        assert!(!dashboard.overview.incomplete);
        assert_eq!(dashboard.overview.source_error_count, 0);
    }

    #[test]
    fn missing_snapshot_stays_unknown_and_marks_group_and_day_incomplete() {
        let mut missing = session("gpt-6.2-sol", 0, 0);
        missing.usage = None;
        missing.incomplete = true;
        let dashboard = build(
            true,
            Overview {
                session_count: 1,
                usage: None,
                incomplete: true,
                source_error_count: 0,
            },
            vec![],
            vec![missing],
        );

        assert!(dashboard.overview.usage.is_none());
        assert!(dashboard.overview.incomplete);
        assert!(dashboard.agents[0].usage.is_none());
        assert!(dashboard.agents[0].incomplete);
        assert!(dashboard.models[0].usage.is_none());
        assert!(dashboard.models[0].incomplete);
        assert!(dashboard.daily[0].usage.is_none());
        assert!(dashboard.daily[0].incomplete);

        let known = session("gpt-6.2-sol", 10, 0);
        let mut missing = session("gpt-6.2-sol", 0, 0);
        missing.last_seen_at = known.last_seen_at;
        missing.usage = None;
        missing.incomplete = true;
        let mixed = build(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: true,
                source_error_count: 0,
            },
            vec![],
            vec![known, missing],
        );
        assert_eq!(mixed.agents[0].usage.as_ref().unwrap().input, 10);
        assert!(mixed.agents[0].usage.as_ref().unwrap().incomplete);
        assert!(mixed.agents[0].incomplete);
        assert_eq!(mixed.daily[0].usage.as_ref().unwrap().input, 10);
        assert!(mixed.daily[0].usage.as_ref().unwrap().incomplete);
        assert!(mixed.daily[0].incomplete);
    }

    #[test]
    fn mixed_range_usage_marks_totals_incomplete_when_snapshot_is_missing() {
        let now = OFFICIAL_OBSERVED_AT_MS + 1;
        let known = session("gpt-6.2-sol", 10, 0);
        let mut missing = session("gpt-6.2-sol", 0, 0);
        missing.usage = None;
        missing.incomplete = true;
        let dashboard = build_range(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: true,
                source_error_count: 0,
            },
            vec![],
            vec![known, missing],
            "week",
            now,
        )
        .unwrap();

        assert!(dashboard.overview.incomplete);
        assert!(dashboard.overview.usage.as_ref().unwrap().incomplete);
    }

    #[test]
    fn credit_totals_use_exact_decimal_addition() {
        let priced = |credits: &str| CreditView::Priced {
            credits: credits.into(),
            rate_version: OFFICIAL_VERSION.into(),
            speed: "standard".into(),
        };
        assert!(matches!(
            combine([priced("0.1"), priced("0.2")]),
            CreditView::Priced { credits, .. } if credits == "0.3"
        ));
    }

    #[test]
    fn priced_and_unknown_models_mark_incomplete_totals() {
        let dashboard = build(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![],
            vec![
                session("gpt-6.2-sol", 1_000_000, 0),
                session("mystery", 10, 0),
            ],
        );
        assert!(matches!(
            dashboard.estimate,
            CreditView::Mixed {
                unpriced: 1,
                priced: 1,
                ..
            }
        ));
        assert_eq!(dashboard.agents.len(), 2);
        assert!(dashboard
            .models
            .iter()
            .any(|row| row.model.as_deref() == Some("mystery")));
    }

    #[test]
    fn missing_role_is_unknown_role() {
        let mut row = session("gpt-6.2-sol", 10, 0);
        row.agent_role = None;
        let dashboard = build(
            true,
            Overview {
                session_count: 1,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![],
            vec![row],
        );
        assert_eq!(dashboard.agents[0].role, "Unknown role");
    }

    #[test]
    fn project_and_group_totals_match_session_credit_estimates() {
        let mut first = session("gpt-6.2-sol", 1_000_000, 0);
        first.thread_id = "first".into();
        first.project_path = r"C:\alpha".into();
        let mut second = session("mystery", 500_000, 0);
        second.thread_id = "second".into();
        second.project_path = r"C:\alpha".into();
        second.agent_role = Some("worker".into());
        let mut third = session("gpt-6.2-sol", 2_000_000, 0);
        third.thread_id = "third".into();
        third.project_path = r"C:\beta".into();
        third.agent_role = Some("reviewer".into());

        let dashboard = build(
            true,
            Overview {
                session_count: 3,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![
                ProjectRecord {
                    path: r"C:\alpha".into(),
                    consent: "usage_approved".into(),
                    updated_at: 1,
                    session_count: 2,
                },
                ProjectRecord {
                    path: r"C:\beta".into(),
                    consent: "usage_approved".into(),
                    updated_at: 1,
                    session_count: 1,
                },
            ],
            vec![first, second, third],
        );

        let alpha = dashboard
            .projects
            .iter()
            .find(|project| project.path == r"C:\alpha")
            .unwrap();
        assert_eq!(alpha.usage.as_ref().unwrap().input, 1_500_000);
        assert_eq!(alpha.incomplete, false);
        assert_eq!(alpha.usage.as_ref().unwrap().incomplete, false);
        assert!(matches!(
            &alpha.estimate,
            CreditView::Mixed {
                credits,
                priced: 1,
                unpriced: 1,
                ..
            } if credits == "50"
        ));
        assert!(matches!(
            &dashboard
                .sessions
                .iter()
                .find(|row| row.session.thread_id == "first")
                .unwrap()
                .estimate,
            CreditView::Priced { credits, .. } if credits == "50"
        ));
        let worker = dashboard
            .agents
            .iter()
            .filter(|row| row.role == "worker")
            .map(|row| row.estimate.clone());
        assert!(matches!(
            combine(worker),
            CreditView::Mixed {
                credits,
                priced: 1,
                unpriced: 1,
                ..
            } if credits == "50"
        ));
        let model = dashboard
            .models
            .iter()
            .find(|row| row.model.as_deref() == Some("gpt-6.2-sol"))
            .unwrap();
        assert_eq!(model.thread_count, 2);
        assert!(matches!(
            &model.estimate,
            CreditView::Priced { credits, .. } if credits == "150"
        ));
    }

    #[test]
    fn project_session_counts_follow_dashboard_range() {
        let now = OFFICIAL_OBSERVED_AT_MS + 8 * 86_400_000;
        let mut current = session("gpt-6.2-sol", 10, 0);
        current.project_path = r"C:\current".into();
        current.last_seen_at = now;
        let mut old = session("gpt-6.2-sol", 20, 0);
        old.project_path = r"C:\old".into();
        old.last_seen_at = now - 8 * 86_400_000 - 1;

        let dashboard = build_range(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![
                ProjectRecord {
                    path: r"C:\current".into(),
                    consent: "usage_approved".into(),
                    updated_at: 1,
                    session_count: 50,
                },
                ProjectRecord {
                    path: r"C:\old".into(),
                    consent: "usage_approved".into(),
                    updated_at: 1,
                    session_count: 25,
                },
            ],
            vec![current, old],
            "week",
            now,
        )
        .unwrap();

        assert_eq!(
            dashboard
                .projects
                .iter()
                .find(|project| project.path == r"C:\current")
                .unwrap()
                .session_count,
            1
        );
        let old_project = dashboard
            .projects
            .iter()
            .find(|project| project.path == r"C:\old")
            .unwrap();
        assert_eq!(old_project.session_count, 0);
        assert!(old_project.usage.is_none());
        assert_eq!(old_project.estimate, CreditView::None);
    }

    #[test]
    fn project_range_totals_keep_exact_in_range_usage_and_incomplete_state() {
        let now = OFFICIAL_OBSERVED_AT_MS + 8 * 86_400_000;
        let mut current = session("gpt-6.2-sol", 1_000_000, 0);
        current.thread_id = "current".into();
        current.project_path = r"C:\alpha".into();
        current.last_seen_at = now;
        current.incomplete = true;
        current.usage.as_mut().unwrap().incomplete = true;
        let mut old = session("gpt-6.2-sol", 2_000_000, 0);
        old.thread_id = "old".into();
        old.project_path = r"C:\alpha".into();
        old.last_seen_at = now - 8 * 86_400_000 - 1;

        let dashboard = build_range(
            true,
            Overview {
                session_count: 2,
                usage: None,
                incomplete: false,
                source_error_count: 0,
            },
            vec![ProjectRecord {
                path: r"C:\alpha".into(),
                consent: "usage_approved".into(),
                updated_at: 1,
                session_count: 99,
            }],
            vec![current, old],
            "week",
            now,
        )
        .unwrap();

        let project = &dashboard.projects[0];
        assert_eq!(project.session_count, 1);
        assert_eq!(project.usage.as_ref().unwrap().input, 1_000_000);
        assert!(project.incomplete);
        assert!(project.usage.as_ref().unwrap().incomplete);
        assert!(matches!(
            &project.estimate,
            CreditView::Priced { credits, speed, .. }
                if credits == "50" && speed == "unavailable"
        ));
        assert_eq!(dashboard.overview.session_count, 1);
        assert_eq!(dashboard.agents[0].thread_count, 1);
        assert_eq!(dashboard.models[0].thread_count, 1);
        assert!(matches!(
            &dashboard.models[0].estimate,
            CreditView::Priced { credits, speed, .. }
                if credits == "50" && speed == "unavailable"
        ));
    }

    #[test]
    fn priced_credit_view_uses_camel_case_rate_version_wire_field() {
        let value = serde_json::to_value(CreditView::Priced {
            credits: "50".into(),
            rate_version: "rates-v1".into(),
            speed: "unavailable".into(),
        })
        .unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "kind": "priced",
                "credits": "50",
                "rateVersion": "rates-v1",
                "speed": "unavailable"
            })
        );
    }
}
