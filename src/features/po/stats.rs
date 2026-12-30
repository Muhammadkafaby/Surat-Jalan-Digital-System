// Port of src/features/po/utils/stats.ts

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoStatus {
    Kosong,
    BelumDimulai,
    DalamProses,
    Selesai,
}

impl PoStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            PoStatus::Kosong => "Kosong",
            PoStatus::BelumDimulai => "Belum Dimulai",
            PoStatus::DalamProses => "Dalam Proses",
            PoStatus::Selesai => "Selesai",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoStats {
    pub total_count: i64,
    pub total_item_count: i64,
    pub printed_count: i64,
    pub not_printed_count: i64,
    pub printed_percentage: f64,
    pub not_printed_percentage: f64,
    pub status: PoStatus,
}

/// Mirrors `calculatePOStats`. Percentages are rounded like
/// `Math.round(x * 1000) / 10` in JS, which rounds half up (toward +inf).
fn js_round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn calculate_po_stats(total_count: i64, printed_count: i64, total_item_count: i64) -> PoStats {
    let safe_total = total_count.max(0);
    let safe_printed = safe_total.min(printed_count.max(0));
    let not_printed = safe_total - safe_printed;

    let mut printed_percentage = 0.0f64;
    let mut not_printed_percentage = 0.0f64;
    if safe_total > 0 {
        let t = safe_total as f64;
        printed_percentage = js_round_half_up((safe_printed as f64 / t) * 1000.0) / 10.0;
        not_printed_percentage = js_round_half_up((not_printed as f64 / t) * 1000.0) / 10.0;
        printed_percentage = printed_percentage.clamp(0.0, 100.0);
        not_printed_percentage = not_printed_percentage.clamp(0.0, 100.0);
    }

    let status = if safe_total > 0 {
        if safe_printed == 0 {
            PoStatus::BelumDimulai
        } else if safe_printed == safe_total {
            PoStatus::Selesai
        } else {
            PoStatus::DalamProses
        }
    } else {
        PoStatus::Kosong
    };

    PoStats {
        total_count: safe_total,
        total_item_count: total_item_count.max(0),
        printed_count: safe_printed,
        not_printed_count: not_printed,
        printed_percentage,
        not_printed_percentage,
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_returns_kosong_and_zero_progress() {
        assert_eq!(
            calculate_po_stats(0, 0, 0),
            PoStats {
                total_count: 0,
                total_item_count: 0,
                printed_count: 0,
                not_printed_count: 0,
                printed_percentage: 0.0,
                not_printed_percentage: 0.0,
                status: PoStatus::Kosong,
            }
        );
    }

    #[test]
    fn distinguishes_belum_dimulai_dalam_proses_selesai() {
        assert_eq!(calculate_po_stats(4, 0, 0).status, PoStatus::BelumDimulai);
        assert_eq!(calculate_po_stats(4, 1, 0).status, PoStatus::DalamProses);
        assert_eq!(calculate_po_stats(4, 4, 0).status, PoStatus::Selesai);
    }

    #[test]
    fn counts_printed_and_not_printed_consistently() {
        let stats = calculate_po_stats(4, 1, 12);
        assert_eq!(stats.total_item_count, 12);
        assert_eq!(stats.printed_count, 1);
        assert_eq!(stats.not_printed_count, 3);
        assert_eq!(stats.printed_percentage, 25.0);
        assert_eq!(stats.not_printed_percentage, 75.0);
    }

    #[test]
    fn clamps_negative_and_over_counts() {
        let stats = calculate_po_stats(-3, 5, -1);
        assert_eq!(stats.total_count, 0);
        assert_eq!(stats.printed_count, 0);
        assert_eq!(stats.total_item_count, 0);
        let stats = calculate_po_stats(4, 9, 0);
        assert_eq!(stats.printed_count, 4);
        assert_eq!(stats.not_printed_count, 0);
        assert_eq!(stats.printed_percentage, 100.0);
    }
}
