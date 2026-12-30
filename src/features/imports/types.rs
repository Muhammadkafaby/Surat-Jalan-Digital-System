//! Port of `features/imports/types/import-types.ts` (+ error type).
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ImportIssue {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
}

impl ImportIssue {
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_string(),
            column: None,
            message: message.to_string(),
            row: None,
            sheet: None,
        }
    }
    pub fn with_sheet(code: &str, message: &str, sheet: &str) -> Self {
        Self {
            sheet: Some(sheet.to_string()),
            ..Self::new(code, message)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SkippedRow {
    pub reason: String,
    pub row: i64,
    pub sheet: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkippedCell {
    pub column: String,
    pub reason: String,
    pub row: i64,
    pub sheet: String,
}

/// TS `WorkbookCellValue` collapsed: calamine `Data` mapped at read time.
/// `Number` keeps the JS `Number#toString` rendering (see normalize).
#[derive(Debug, Clone, PartialEq)]
pub enum CellValue {
    Str(String),
    Number(f64),
    Bool(bool),
    /// Excel serial date-time: TS keeps a JS `Date`; normalizeQuantity
    /// rejects it as INVALID_QUANTITY. Rendered via `format!("{}", f)` fallback.
    DateTime(f64),
    Null,
}

impl CellValue {
    pub fn as_header_str(&self) -> Option<String> {
        match self {
            CellValue::Str(s) => Some(s.clone()),
            CellValue::Number(n) => Some(crate::features::imports::normalize::js_number_to_string(*n)),
            _ => None,
        }
    }
    /// TS `String(value)` for branch cells.
    pub fn to_display_string(&self) -> Option<String> {
        match self {
            CellValue::Str(s) => Some(s.clone()),
            CellValue::Number(n) => Some(crate::features::imports::normalize::js_number_to_string(*n)),
            CellValue::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
            CellValue::DateTime(_) | CellValue::Null => None,
        }
    }
    pub fn is_empty_like(&self) -> bool {
        matches!(self, CellValue::Null) || matches!(self, CellValue::Str(s) if s.is_empty())
    }
}

#[derive(Debug, Clone)]
pub struct WorkbookCell {
    pub address: String,
    pub value: CellValue,
    pub has_formula: bool,
}

impl WorkbookCell {
    pub fn empty(address: String) -> Self {
        Self {
            address,
            value: CellValue::Null,
            has_formula: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProductColumn {
    pub column_index: usize,
    pub display_product_name: String,
    pub normalized_product_name: String,
    pub original_product_name: String,
    #[allow(dead_code)]
    pub positive_value_count: i64,
    pub sort_order: i64,
}

#[derive(Debug, Clone)]
pub struct HeaderCandidate {
    pub ambiguity_errors: Vec<ImportIssue>,
    pub branch_column_index: usize,
    pub data_row_count: i64,
    pub header_row_index: usize,
    pub number_column_index: usize,
    pub product_columns: Vec<ProductColumn>,
    pub quantity_error_count: i64,
    pub quantity_value_count: i64,
    pub score: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Hidden,
    VeryHidden,
}

#[derive(Debug, Clone)]
pub struct WorksheetInspection {
    pub column_count: i64,
    pub header_candidates: Vec<HeaderCandidate>,
    pub metadata_candidates: Vec<String>,
    pub origin_column_index: i64,
    pub origin_row_index: i64,
    pub rows: Vec<Vec<WorkbookCell>>,
    pub sheet_name: String,
    pub visibility: Visibility,
}

impl WorksheetInspection {
    pub fn empty(sheet_name: String, visibility: Visibility) -> Self {
        Self {
            column_count: 0,
            header_candidates: Vec::new(),
            metadata_candidates: Vec::new(),
            origin_column_index: 0,
            origin_row_index: 0,
            rows: Vec::new(),
            sheet_name,
            visibility,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedDeliveryNoteItem {
    #[serde(rename = "displayProductName")]
    pub display_product_name: String,
    #[serde(rename = "normalizedProductName")]
    pub normalized_product_name: String,
    #[serde(rename = "originalProductName")]
    pub original_product_name: String,
    pub quantity: String,
    #[serde(rename = "sortOrder")]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedDeliveryNote {
    #[serde(rename = "branchName")]
    pub branch_name: String,
    pub items: Vec<ParsedDeliveryNoteItem>,
    #[serde(rename = "normalizedBranchName")]
    pub normalized_branch_name: String,
    #[serde(rename = "originalBranchName")]
    pub original_branch_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedImportSummary {
    #[serde(rename = "deliveryNoteCount")]
    pub delivery_note_count: i64,
    #[serde(rename = "itemCount")]
    pub item_count: i64,
    #[serde(rename = "productColumnCount")]
    pub product_column_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedImportDiagnostics {
    pub errors: Vec<ImportIssue>,
    #[serde(rename = "headerRow")]
    pub header_row: i64,
    #[serde(rename = "skippedCells")]
    pub skipped_cells: Vec<SkippedCell>,
    #[serde(rename = "skippedRows")]
    pub skipped_rows: Vec<SkippedRow>,
    pub warnings: Vec<ImportIssue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsedImport {
    #[serde(rename = "companyCode")]
    pub company_code: String,
    #[serde(rename = "companyName")]
    pub company_name: String,
    pub confidence: i64,
    #[serde(rename = "deliveryNotes")]
    pub delivery_notes: Vec<ParsedDeliveryNote>,
    #[serde(rename = "detectedSheet")]
    pub detected_sheet: String,
    pub diagnostics: ParsedImportDiagnostics,
    #[serde(rename = "normalizedPoNumber")]
    pub normalized_po_number: String,
    pub period: Option<String>,
    #[serde(rename = "poNumber")]
    pub po_number: String,
    pub summary: ParsedImportSummary,
}

#[derive(Debug, Clone, Serialize)]
pub struct DatabaseChanges {
    #[serde(rename = "purchaseOrdersCreated")]
    pub purchase_orders_created: i64,
    #[serde(rename = "purchaseOrdersUpdated")]
    pub purchase_orders_updated: i64,
    #[serde(rename = "deliveryNotesCreated")]
    pub delivery_notes_created: i64,
    #[serde(rename = "deliveryNotesUpdated")]
    pub delivery_notes_updated: i64,
    #[serde(rename = "itemsCreated")]
    pub items_created: i64,
    #[serde(rename = "itemsUpdated")]
    pub items_updated: i64,
}

impl DatabaseChanges {
    pub fn zero() -> Self {
        Self {
            purchase_orders_created: 0,
            purchase_orders_updated: 0,
            delivery_notes_created: 0,
            delivery_notes_updated: 0,
            items_created: 0,
            items_updated: 0,
        }
    }
}

/// TS `ImportFileResult`. Field order mirrors the TS type literal order.
/// Optional TS fields are `skip_serializing_if = "Option::is_none"` except
/// `extension`/`fileSize`, which TS route sets only on the oversize path.
#[derive(Debug, Clone, Serialize)]
pub struct ImportFileResult {
    pub confidence: Option<i64>,
    #[serde(rename = "deliveryNotes")]
    pub delivery_notes: i64,
    #[serde(rename = "detectedSheet")]
    pub detected_sheet: Option<String>,
    pub errors: Vec<ImportIssue>,
    #[serde(rename = "fileName")]
    pub file_name: String,
    pub items: i64,
    #[serde(rename = "purchaseOrders")]
    pub purchase_orders: i64,
    pub status: String,
    pub warnings: Vec<ImportIssue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classification: Option<String>,
    #[serde(rename = "companyCode", skip_serializing_if = "Option::is_none")]
    pub company_code: Option<String>,
    #[serde(rename = "companyName", skip_serializing_if = "Option::is_none")]
    pub company_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    #[serde(rename = "fileSize", skip_serializing_if = "Option::is_none")]
    pub file_size: Option<i64>,
    pub period: Option<String>,
    #[serde(rename = "poNumber", skip_serializing_if = "Option::is_none")]
    pub po_number: Option<String>,
    #[serde(rename = "existingPurchaseOrderId", skip_serializing_if = "Option::is_none")]
    pub existing_purchase_order_id: Option<String>,
    #[serde(rename = "databaseChanges", skip_serializing_if = "Option::is_none")]
    pub database_changes: Option<DatabaseChanges>,
}

impl ImportFileResult {
    pub fn failed(file_name: String) -> Self {
        Self {
            confidence: None,
            delivery_notes: 0,
            detected_sheet: None,
            errors: Vec::new(),
            file_name,
            items: 0,
            purchase_orders: 0,
            status: "FAILED".to_string(),
            warnings: Vec::new(),
            classification: None,
            company_code: None,
            company_name: None,
            extension: None,
            file_size: None,
            period: None,
            po_number: None,
            existing_purchase_order_id: None,
            database_changes: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractedPurchaseOrderMetadata {
    pub company_code: String,
    pub company_name: String,
    pub normalized_po_number: String,
    pub period: Option<String>,
    pub po_number: String,
    pub warnings: Vec<ImportIssue>,
}

/// Port of `ImportPipelineError`.
#[derive(Debug, Clone)]
pub struct ImportPipelineError {
    pub code: String,
    pub message: String,
    pub diagnostics: Option<ParsedImportDiagnostics>,
    pub issues: Vec<ImportIssue>,
}

impl ImportPipelineError {
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
            diagnostics: None,
            issues: vec![ImportIssue::new(code, message)],
        }
    }
    pub fn with_issues(code: &str, message: &str, issues: Vec<ImportIssue>) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
            diagnostics: None,
            issues,
        }
    }
    pub fn with_diagnostics(
        code: &str,
        message: &str,
        diagnostics: ParsedImportDiagnostics,
        issues: Vec<ImportIssue>,
    ) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
            diagnostics: Some(diagnostics),
            issues,
        }
    }
}

impl std::fmt::Display for ImportPipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ImportPipelineError {}
