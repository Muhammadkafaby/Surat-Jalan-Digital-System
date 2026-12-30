// Port of src/features/delivery-notes/services/print-audit.ts
use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct CurrentPrintAudit {
    pub first_printed_at: Option<DateTime<Utc>>,
    pub print_count: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NextPrintAudit {
    pub first_printed_at: DateTime<Utc>,
    pub last_printed_at: DateTime<Utc>,
    pub print_count: i32,
    pub print_status: &'static str,
}

pub fn calculate_next_print_audit(
    current: &CurrentPrintAudit,
    server_time: DateTime<Utc>,
) -> NextPrintAudit {
    NextPrintAudit {
        print_status: "PRINTED",
        first_printed_at: current.first_printed_at.unwrap_or(server_time),
        last_printed_at: server_time,
        print_count: current.print_count + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn dt(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn fills_first_print_audit() {
        let server_time = dt("2026-08-02T03:00:00.000Z");
        let next = calculate_next_print_audit(
            &CurrentPrintAudit {
                first_printed_at: None,
                print_count: 0,
            },
            server_time,
        );
        assert_eq!(
            next,
            NextPrintAudit {
                print_status: "PRINTED",
                first_printed_at: server_time,
                last_printed_at: server_time,
                print_count: 1,
            }
        );
    }

    #[test]
    fn keeps_first_printed_at_and_increments_reprint() {
        let first_printed_at = dt("2026-08-01T03:00:00.000Z");
        let server_time = dt("2026-08-02T03:00:00.000Z");
        let next = calculate_next_print_audit(
            &CurrentPrintAudit {
                first_printed_at: Some(first_printed_at),
                print_count: 2,
            },
            server_time,
        );
        assert_eq!(
            next,
            NextPrintAudit {
                print_status: "PRINTED",
                first_printed_at,
                last_printed_at: server_time,
                print_count: 3,
            }
        );
    }

    #[test]
    fn utc_epoch_sanity() {
        let t = Utc.timestamp_opt(0, 0).unwrap();
        let next = calculate_next_print_audit(
            &CurrentPrintAudit {
                first_printed_at: None,
                print_count: 0,
            },
            t,
        );
        assert_eq!(next.first_printed_at, t);
    }
}
