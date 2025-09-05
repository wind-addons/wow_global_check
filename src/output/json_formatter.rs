use crate::config::Config;
use crate::error::{Result, WowGlobalCheckError};
use crate::output::{JsonOutput, OutputMode};
use crate::processor::ProcessResult;
use std::io::{self, Write};

/// JSON formatter for converting analysis results to structured JSON output
/// 
/// The JsonFormatter is responsible for converting ProcessResult data into
/// standardized JSON format suitable for CI/CD integration. It follows the
/// design patterns of popular linter tools like ESLint and RuboCop.
/// 
/// # Features
/// 
/// - **Standard Format**: Follows common linter JSON schema patterns
/// - **CI/CD Integration**: Optimized for GitHub Actions and similar tools
/// - **Flexible Output**: Supports both stdout and file output
/// - **Path Normalization**: Ensures consistent cross-platform path handling
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, JsonFormatter, OutputMode};
/// 
/// # fn main() -> wow_global_check::Result<()> {
/// let config = Config::default();
/// let formatter = JsonFormatter::new(OutputMode::Json);
/// 
/// // Format results would typically come from ProcessingPipeline
/// let results = vec![]; // ProcessResult vector
/// let json_output = formatter.format_results(&results, &config)?;
/// formatter.output_json(&json_output, &config)?;
/// # Ok(())
/// # }
/// ```
pub struct JsonFormatter {
    #[allow(dead_code)] // Reserved for future use
    output_mode: OutputMode,
}

impl JsonFormatter {
    /// Create a new JsonFormatter with the specified output mode
    /// 
    /// # Arguments
    /// 
    /// * `output_mode` - The output mode that determines formatting behavior
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::{JsonFormatter, OutputMode};
    /// 
    /// let formatter = JsonFormatter::new(OutputMode::Json);
    /// ```
    pub fn new(output_mode: OutputMode) -> Self {
        Self { output_mode }
    }

    /// Convert ProcessResult vector to JsonOutput structure
    /// 
    /// This method transforms the raw analysis results into a structured JSON
    /// format that follows linter tool conventions. It calculates summary
    /// statistics and converts each ProcessResult into an Issue.
    /// 
    /// # Arguments
    /// 
    /// * `results` - Vector of ProcessResult from the analysis pipeline
    /// * `config` - Configuration object containing analysis parameters
    /// 
    /// # Returns
    /// 
    /// A JsonOutput structure ready for serialization, or an error if
    /// the conversion process fails.
    /// 
    /// # Examples
    /// 
    /// ```rust,no_run
    /// use wow_global_check::{Config, JsonFormatter, OutputMode};
    /// 
    /// # fn main() -> wow_global_check::Result<()> {
    /// let config = Config::default();
    /// let formatter = JsonFormatter::new(OutputMode::Json);
    /// let results = vec![]; // Your ProcessResult vector
    /// 
    /// let json_output = formatter.format_results(&results, &config)?;
    /// println!("Found {} issues", json_output.summary.total_issues);
    /// # Ok(())
    /// # }
    /// ```
    pub fn format_results(&self, results: &[ProcessResult], config: &Config) -> Result<JsonOutput> {
        // Calculate total files analyzed
        // This is an approximation based on the configuration
        let total_files = self.estimate_total_files(config)?;
        
        // Create JsonOutput using the existing from_results method
        let json_output = JsonOutput::from_results(results, total_files);
        
        Ok(json_output)
    }

    /// Output JsonOutput to the appropriate destination
    /// 
    /// This method handles the actual output of the JSON data, routing it to
    /// either stdout or a file based on the configuration. It ensures proper
    /// error handling and maintains clean stdout in JSON mode.
    /// 
    /// # Arguments
    /// 
    /// * `json_output` - The JsonOutput structure to serialize and output
    /// * `config` - Configuration containing output destination information
    /// 
    /// # Returns
    /// 
    /// Ok(()) on successful output, or an error if serialization or
    /// output operations fail.
    /// 
    /// # Examples
    /// 
    /// ```rust,no_run
    /// use wow_global_check::{Config, JsonFormatter, OutputMode, JsonOutput};
    /// 
    /// # fn main() -> wow_global_check::Result<()> {
    /// let config = Config::default();
    /// let formatter = JsonFormatter::new(OutputMode::Json);
    /// 
    /// // Assume json_output is created from format_results
    /// # let json_output = JsonOutput::from_results(&[], 0);
    /// formatter.output_json(&json_output, &config)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn output_json(&self, json_output: &JsonOutput, config: &Config) -> Result<()> {
        // Serialize the JSON output
        let json_string = self.serialize_json_output(json_output)?;
        
        // Route output based on configuration
        self.write_json_output(&json_string, config)?;
        
        Ok(())
    }

    /// Serialize JsonOutput to a formatted JSON string
    /// 
    /// This method converts the JsonOutput structure into a pretty-printed
    /// JSON string suitable for output. It uses serde_json for serialization
    /// and handles any serialization errors appropriately.
    /// 
    /// # Arguments
    /// 
    /// * `json_output` - The JsonOutput structure to serialize
    /// 
    /// # Returns
    /// 
    /// A formatted JSON string, or an error if serialization fails
    fn serialize_json_output(&self, json_output: &JsonOutput) -> Result<String> {
        serde_json::to_string_pretty(json_output)
            .map_err(|e| WowGlobalCheckError::JsonSerialization {
                message: format!("Failed to serialize JSON output: {}", e),
            })
    }

    /// Write JSON string to the appropriate output destination
    /// 
    /// This method handles the actual writing of the JSON string, routing it
    /// to either stdout or a file based on the configuration. In JSON mode,
    /// it ensures that only valid JSON is written to stdout.
    /// 
    /// # Arguments
    /// 
    /// * `json_str` - The formatted JSON string to output
    /// * `config` - Configuration containing output destination
    /// 
    /// # Returns
    /// 
    /// Ok(()) on successful write, or an error if the write operation fails
    fn write_json_output(&self, json_str: &str, config: &Config) -> Result<()> {
        match &config.output {
            Some(output_path) => {
                // Write to file
                std::fs::write(output_path, json_str)
                    .map_err(|e| WowGlobalCheckError::file_processing(
                        output_path.clone(), 
                        Box::new(e)
                    ))
            },
            None => {
                // Write to stdout
                println!("{}", json_str);
                io::stdout().flush()
                    .map_err(|e| WowGlobalCheckError::JsonSerialization {
                        message: format!("Failed to flush stdout: {}", e),
                    })
            }
        }
    }

    /// Estimate the total number of files that were analyzed
    /// 
    /// This method provides an estimate of the total files analyzed based on
    /// the configuration. In a full implementation, this would be provided
    /// by the processing pipeline, but for now we provide a reasonable estimate.
    /// 
    /// # Arguments
    /// 
    /// * `config` - Configuration containing directory and ignore patterns
    /// 
    /// # Returns
    /// 
    /// An estimated count of files that were analyzed
    fn estimate_total_files(&self, config: &Config) -> Result<usize> {
        // For now, we'll use a simple approach and count Lua files in the directory
        // In a full implementation, this would be provided by the processing pipeline
        use crate::processor::find_lua_files;
        
        let dir_path = config.dir_path.to_string_lossy();
        let files = find_lua_files(&dir_path, &config.ignores)?;
        Ok(files.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::processor::{Occurrence, OperationType};
    use std::path::PathBuf;
    use std::sync::Arc;
    use tempfile::NamedTempFile;

    fn create_test_config() -> Config {
        Config::default()
    }

    fn create_test_result() -> ProcessResult {
        ProcessResult {
            file_path: PathBuf::from("test.lua"),
            global_name: Arc::from("TestGlobal"),
            occurrences: vec![
                Occurrence { line_number: 42, operation_type: OperationType::Get },
                Occurrence { line_number: 84, operation_type: OperationType::Set },
            ],
        }
    }

    #[test]
    fn test_json_formatter_creation() {
        let formatter = JsonFormatter::new(OutputMode::Json);
        assert_eq!(formatter.output_mode, OutputMode::Json);
    }

    #[test]
    fn test_format_results() {
        let formatter = JsonFormatter::new(OutputMode::Json);
        let config = create_test_config();
        let results = vec![create_test_result()];

        let json_output = formatter.format_results(&results, &config).unwrap();

        assert_eq!(json_output.version, "1.0.0");
        assert_eq!(json_output.tool.name, crate::NAME);
        assert_eq!(json_output.tool.version, crate::VERSION);
        assert_eq!(json_output.summary.total_issues, 1);
        assert_eq!(json_output.issues.len(), 1);

        let issue = &json_output.issues[0];
        assert_eq!(issue.rule_id, "global-variable-usage");
        assert_eq!(issue.severity, "warning");
        assert_eq!(issue.metadata.global_name, "TestGlobal");
        assert_eq!(issue.metadata.total_occurrences, 2);
        assert_eq!(issue.metadata.read_count, 1);
        assert_eq!(issue.metadata.write_count, 1);
    }

    #[test]
    fn test_serialize_json_output() {
        let formatter = JsonFormatter::new(OutputMode::Json);
        let config = create_test_config();
        let results = vec![create_test_result()];

        let json_output = formatter.format_results(&results, &config).unwrap();
        let json_string = formatter.serialize_json_output(&json_output).unwrap();

        // Verify it's valid JSON
        let parsed: serde_json::Value = serde_json::from_str(&json_string).unwrap();
        assert!(parsed.is_object());
        assert!(parsed["version"].is_string());
        assert!(parsed["tool"].is_object());
        assert!(parsed["summary"].is_object());
        assert!(parsed["issues"].is_array());
    }

    #[test]
    fn test_output_json_to_file() {
        let formatter = JsonFormatter::new(OutputMode::Json);
        let temp_file = NamedTempFile::new().unwrap();
        let temp_path = temp_file.path().to_path_buf();
        
        let mut config = create_test_config();
        config.output = Some(temp_path.clone());
        
        let results = vec![create_test_result()];
        let json_output = formatter.format_results(&results, &config).unwrap();

        // Test file output
        formatter.output_json(&json_output, &config).unwrap();

        // Verify file was written
        let file_content = std::fs::read_to_string(&temp_path).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&file_content).unwrap();
        assert!(parsed.is_object());
    }

    #[test]
    fn test_empty_results() {
        let formatter = JsonFormatter::new(OutputMode::Json);
        let config = create_test_config();
        let results = vec![];

        let json_output = formatter.format_results(&results, &config).unwrap();

        assert_eq!(json_output.summary.total_issues, 0);
        assert_eq!(json_output.summary.files_with_issues, 0);
        assert_eq!(json_output.issues.len(), 0);
    }

    #[test]
    fn test_multiple_results() {
        let formatter = JsonFormatter::new(OutputMode::Json);
        let config = create_test_config();
        
        let result1 = ProcessResult {
            file_path: PathBuf::from("file1.lua"),
            global_name: Arc::from("Global1"),
            occurrences: vec![
                Occurrence { line_number: 10, operation_type: OperationType::Get },
            ],
        };
        
        let result2 = ProcessResult {
            file_path: PathBuf::from("file2.lua"),
            global_name: Arc::from("Global2"),
            occurrences: vec![
                Occurrence { line_number: 20, operation_type: OperationType::Set },
                Occurrence { line_number: 30, operation_type: OperationType::Get },
            ],
        };

        let results = vec![result1, result2];
        let json_output = formatter.format_results(&results, &config).unwrap();

        assert_eq!(json_output.summary.total_issues, 2);
        assert_eq!(json_output.summary.files_with_issues, 2);
        assert_eq!(json_output.issues.len(), 2);
    }
}