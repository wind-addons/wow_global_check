use std::path::Path;

/// Represents different output modes for the application
#[derive(Debug, Clone, PartialEq)]
pub enum OutputMode {
    /// Standard console output with colors and formatting
    Console,
    /// File output (text format)
    File,
    /// JSON output for CI/CD integration
    Json,
}

impl OutputMode {
    /// Determine output mode based on CLI arguments
    /// 
    /// # Arguments
    /// * `json` - Whether JSON output is requested
    /// * `output_file` - Optional output file path
    /// 
    /// # Returns
    /// The appropriate OutputMode based on the arguments
    pub fn from_cli(json: bool, output_file: Option<&Path>) -> Self {
        if json {
            Self::Json
        } else if output_file.is_some() {
            Self::File
        } else {
            Self::Console
        }
    }

    /// Check if this mode should suppress decorative output
    /// 
    /// JSON mode should suppress colors, progress bars, and other decorative elements
    pub fn should_suppress_decorative_output(&self) -> bool {
        matches!(self, OutputMode::Json)
    }

    /// Check if this mode should output to stdout
    /// 
    /// Both Console and Json modes output to stdout by default
    pub fn outputs_to_stdout(&self) -> bool {
        matches!(self, OutputMode::Console | OutputMode::Json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_from_cli_json_mode() {
        let mode = OutputMode::from_cli(true, None);
        assert_eq!(mode, OutputMode::Json);
        
        // JSON mode takes precedence over file output
        let output_path = PathBuf::from("output.txt");
        let mode = OutputMode::from_cli(true, Some(&output_path));
        assert_eq!(mode, OutputMode::Json);
    }

    #[test]
    fn test_from_cli_file_mode() {
        let output_path = PathBuf::from("output.txt");
        let mode = OutputMode::from_cli(false, Some(&output_path));
        assert_eq!(mode, OutputMode::File);
    }

    #[test]
    fn test_from_cli_console_mode() {
        let mode = OutputMode::from_cli(false, None);
        assert_eq!(mode, OutputMode::Console);
    }

    #[test]
    fn test_should_suppress_decorative_output() {
        assert!(OutputMode::Json.should_suppress_decorative_output());
        assert!(!OutputMode::Console.should_suppress_decorative_output());
        assert!(!OutputMode::File.should_suppress_decorative_output());
    }

    #[test]
    fn test_outputs_to_stdout() {
        assert!(OutputMode::Console.outputs_to_stdout());
        assert!(OutputMode::Json.outputs_to_stdout());
        assert!(!OutputMode::File.outputs_to_stdout());
    }
}