use crate::processor::{ProcessResult, OperationType};
use serde::Serialize;
use std::path::Path;

/// JSON output structure following linter tool standards
/// 
/// This structure represents the complete JSON output format for the tool,
/// following the schema design from popular linter tools like ESLint and RuboCop.
/// It includes metadata about the tool, analysis summary, and detailed issue information.
#[derive(Debug, Serialize)]
pub struct JsonOutput {
    /// Schema version for backward compatibility
    pub version: String,
    /// Tool information
    pub tool: ToolInfo,
    /// Analysis timestamp in ISO 8601 format
    pub timestamp: String,
    /// Summary statistics of the analysis
    pub summary: Summary,
    /// List of detected issues (global variable usages)
    pub issues: Vec<Issue>,
}

/// Tool metadata information
#[derive(Debug, Serialize)]
pub struct ToolInfo {
    /// Tool name
    pub name: String,
    /// Tool version
    pub version: String,
}

/// Analysis summary statistics
#[derive(Debug, Serialize)]
pub struct Summary {
    /// Total number of files analyzed
    pub total_files: usize,
    /// Total number of issues found
    pub total_issues: usize,
    /// Number of files that contain issues
    pub files_with_issues: usize,
}

/// Individual issue representing a global variable usage pattern
/// 
/// This structure follows the standard linter issue format with rule ID,
/// severity, message, file location, and detailed metadata about the global variable usage.
#[derive(Debug, Serialize)]
pub struct Issue {
    /// Rule identifier for the type of issue
    #[serde(rename = "ruleId")]
    pub rule_id: String,
    /// Severity level of the issue
    pub severity: String,
    /// Human-readable message describing the issue
    pub message: String,
    /// File path where the issue was found
    pub file: String,
    /// List of specific locations where the global variable was accessed
    pub locations: Vec<Location>,
    /// Additional metadata about the global variable usage
    pub metadata: IssueMetadata,
}

/// Specific location of a global variable access
#[derive(Debug, Serialize)]
pub struct Location {
    /// Line number (1-based)
    pub line: usize,
    /// Column number (1-based, currently fixed at 1)
    pub column: usize,
    /// Type of operation: "get" for read, "set" for write
    pub operation: String,
}

/// Additional metadata about the global variable usage
#[derive(Debug, Serialize)]
pub struct IssueMetadata {
    /// Name of the global variable
    pub global_name: String,
    /// Total number of occurrences in the file
    pub total_occurrences: usize,
    /// Number of read operations
    pub read_count: usize,
    /// Number of write operations
    pub write_count: usize,
}

impl JsonOutput {
    /// Create a new JsonOutput from analysis results
    /// 
    /// # Arguments
    /// 
    /// * `results` - Vector of ProcessResult from the analysis
    /// * `total_files` - Total number of files that were analyzed
    /// 
    /// # Returns
    /// 
    /// A JsonOutput structure ready for serialization
    pub fn from_results(results: &[ProcessResult], total_files: usize) -> Self {
        let issues: Vec<Issue> = results.iter().map(Issue::from).collect();
        let files_with_issues = results.iter()
            .map(|r| &r.file_path)
            .collect::<std::collections::HashSet<_>>()
            .len();

        Self {
            version: "1.0.0".to_string(),
            tool: ToolInfo {
                name: crate::NAME.to_string(),
                version: crate::VERSION.to_string(),
            },
            timestamp: chrono::Utc::now().to_rfc3339(),
            summary: Summary {
                total_files,
                total_issues: issues.len(),
                files_with_issues,
            },
            issues,
        }
    }
}

impl From<&ProcessResult> for Issue {
    fn from(result: &ProcessResult) -> Self {
        let read_count = result.occurrences.iter()
            .filter(|o| o.operation_type == OperationType::Get)
            .count();
        let write_count = result.occurrences.iter()
            .filter(|o| o.operation_type == OperationType::Set)
            .count();

        let locations: Vec<Location> = result.occurrences.iter()
            .map(|o| Location {
                line: o.line_number,
                column: 1, // Fixed at 1 for now, can be extended later
                operation: match o.operation_type {
                    OperationType::Get => "get".to_string(),
                    OperationType::Set => "set".to_string(),
                },
            })
            .collect();

        Issue {
            rule_id: "global-variable-usage".to_string(),
            severity: "warning".to_string(),
            message: format!(
                "Global variable '{}' accessed {} times",
                result.global_name,
                result.count()
            ),
            file: normalize_file_path(&result.file_path),
            locations,
            metadata: IssueMetadata {
                global_name: result.global_name.to_string(),
                total_occurrences: result.count(),
                read_count,
                write_count,
            },
        }
    }
}

/// Normalize file path for consistent output
/// 
/// Converts file paths to use forward slashes and makes them relative
/// to the current working directory when possible. This ensures consistent
/// output across different platforms and makes paths more suitable for CI/CD tools.
/// 
/// # Arguments
/// 
/// * `file_path` - The file path to normalize
/// 
/// # Returns
/// 
/// A normalized string representation of the file path
fn normalize_file_path(file_path: &Path) -> String {
    // Try to make the path relative to current working directory
    let normalized = if let Ok(current_dir) = std::env::current_dir() {
        file_path.strip_prefix(&current_dir)
            .unwrap_or(file_path)
    } else {
        file_path
    };

    // Convert to string and normalize path separators to forward slashes
    normalized.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::processor::{Occurrence, OperationType};
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn test_json_output_creation() {
        let result = ProcessResult {
            file_path: PathBuf::from("test.lua"),
            global_name: Arc::from("TestGlobal"),
            occurrences: vec![
                Occurrence { line_number: 42, operation_type: OperationType::Get },
                Occurrence { line_number: 84, operation_type: OperationType::Set },
            ],
        };

        let json_output = JsonOutput::from_results(&[result], 1);

        assert_eq!(json_output.version, "1.0.0");
        assert_eq!(json_output.tool.name, crate::NAME);
        assert_eq!(json_output.summary.total_files, 1);
        assert_eq!(json_output.summary.total_issues, 1);
        assert_eq!(json_output.summary.files_with_issues, 1);
        assert_eq!(json_output.issues.len(), 1);

        let issue = &json_output.issues[0];
        assert_eq!(issue.rule_id, "global-variable-usage");
        assert_eq!(issue.severity, "warning");
        assert_eq!(issue.metadata.global_name, "TestGlobal");
        assert_eq!(issue.metadata.total_occurrences, 2);
        assert_eq!(issue.metadata.read_count, 1);
        assert_eq!(issue.metadata.write_count, 1);
        assert_eq!(issue.locations.len(), 2);
    }

    #[test]
    fn test_issue_from_process_result() {
        let result = ProcessResult {
            file_path: PathBuf::from("addon.lua"),
            global_name: Arc::from("SomeGlobal"),
            occurrences: vec![
                Occurrence { line_number: 10, operation_type: OperationType::Get },
                Occurrence { line_number: 20, operation_type: OperationType::Get },
                Occurrence { line_number: 30, operation_type: OperationType::Set },
            ],
        };

        let issue = Issue::from(&result);

        assert_eq!(issue.rule_id, "global-variable-usage");
        assert_eq!(issue.severity, "warning");
        assert_eq!(issue.message, "Global variable 'SomeGlobal' accessed 3 times");
        assert_eq!(issue.metadata.global_name, "SomeGlobal");
        assert_eq!(issue.metadata.total_occurrences, 3);
        assert_eq!(issue.metadata.read_count, 2);
        assert_eq!(issue.metadata.write_count, 1);
        assert_eq!(issue.locations.len(), 3);

        // Check specific locations
        assert_eq!(issue.locations[0].line, 10);
        assert_eq!(issue.locations[0].operation, "get");
        assert_eq!(issue.locations[2].line, 30);
        assert_eq!(issue.locations[2].operation, "set");
    }

    #[test]
    fn test_normalize_file_path() {
        let path = PathBuf::from("src\\test\\file.lua");
        let normalized = normalize_file_path(&path);
        assert_eq!(normalized, "src/test/file.lua");
    }
}