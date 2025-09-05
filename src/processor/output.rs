use crate::config::Config;
use crate::error::{Result, WowGlobalCheckError};
use crate::output::OutputFormatter;
use crate::processor::analyzer::{ProcessResult, OperationType};
use std::fs;

/// Output results to console or file based on configuration
/// 
/// This function handles the output of analysis results, automatically choosing
/// between console output and file output based on the configuration. It provides
/// formatted, user-friendly output with statistics and helpful information.
/// 
/// # Arguments
/// 
/// * `results` - The analysis results to output
/// * `config` - Configuration specifying output destination and format
/// 
/// # Output Formats
/// 
/// - **Console Output**: Formatted with colors, sections, and statistics
/// - **File Output**: Plain text format with timestamps and metadata
/// 
/// # Features
/// 
/// - **Automatic Format Selection**: Chooses format based on output destination
/// - **Rich Console Output**: Uses colors and formatting for better readability
/// - **Comprehensive Statistics**: Shows file counts, pattern counts, and totals
/// - **Helpful Tips**: Provides optimization suggestions based on results
/// - **Operation Breakdown**: Shows read vs write operation counts
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, output_results, ProcessResult};
/// 
/// let config = Config::default();
/// let results: Vec<ProcessResult> = vec![]; // Results from analysis
/// 
/// output_results(&results, &config)?;
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn output_results(results: &[ProcessResult], config: &Config) -> Result<()> {
    output_results_with_formatter(results, config, &mut OutputFormatter::new(true))
}

/// Output results with a custom formatter
/// 
/// This function provides more control over the output formatting by accepting
/// a custom `OutputFormatter`. This allows for different styling, colors, or
/// output destinations while maintaining the same structured output format.
/// 
/// # Arguments
/// 
/// * `results` - The analysis results to output
/// * `config` - Configuration specifying output destination
/// * `formatter` - Custom formatter for controlling output appearance
/// 
/// # Returns
/// 
/// `Ok(())` if output was successful, or an error if file writing fails
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, output_results_with_formatter, OutputFormatter, ProcessResult};
/// 
/// let config = Config::default();
/// let results: Vec<ProcessResult> = vec![];
/// let mut formatter = OutputFormatter::new(false); // No colors
/// 
/// output_results_with_formatter(&results, &config, &mut formatter)?;
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn output_results_with_formatter(
    results: &[ProcessResult], 
    config: &Config, 
    formatter: &mut OutputFormatter
) -> Result<()> {
    if results.is_empty() {
        formatter.success("No global variable issues found!")?;
        return Ok(());
    }

    if let Some(output_path) = &config.output {
        output_to_file(results, output_path)?;
        formatter.success(&format!("Results saved to: {}", output_path.display()))?;
    } else {
        output_to_console_formatted(results, formatter)?;
    }

    Ok(())
}

fn output_to_console_formatted(results: &[ProcessResult], formatter: &mut OutputFormatter) -> Result<()> {
    formatter.section("Global Variable Analysis Results")?;

    // Group results by file for better organization
    let mut results_by_file: std::collections::HashMap<String, Vec<&ProcessResult>> = 
        std::collections::HashMap::new();
    
    for result in results {
        results_by_file
            .entry(result.filename())
            .or_default()
            .push(result);
    }

    let mut file_count = 0;
    for (filename, file_results) in results_by_file.iter() {
        file_count += 1;
        
        formatter.file_path(filename)?;
        
        for result in file_results {
            // Show operation type breakdown
            let get_count = result.occurrences.iter()
                .filter(|o| o.operation_type == OperationType::Get)
                .count();
            let set_count = result.occurrences.iter()
                .filter(|o| o.operation_type == OperationType::Set)
                .count();

            formatter.global_variable(&result.global_name, result.count())?;

            // Show operation breakdown with better formatting
            let operation_info = if get_count > 0 && set_count > 0 {
                format!("{} reads, {} writes", get_count, set_count)
            } else if get_count > 0 {
                format!("{} reads", get_count)
            } else if set_count > 0 {
                format!("{} writes", set_count)
            } else {
                "unknown operations".to_string()
            };
            
            formatter.plain(&format!("     Operations: {}", operation_info))?;

            let line_numbers = result.line_numbers();
            if line_numbers.len() <= 10 {
                formatter.line_numbers(&line_numbers)?;
            } else {
                let display_lines = line_numbers[..10].to_vec();
                formatter.line_numbers(&display_lines)?;
                formatter.plain(&format!("     ... and {} more lines", line_numbers.len() - 10))?;
            }
        }

        if file_count < results_by_file.len() {
            formatter.separator()?;
        }
    }

    // Enhanced summary with statistics
    formatter.plain("")?;
    formatter.stats("Files analyzed", &file_count.to_string())?;
    formatter.stats("Global patterns found", &results.len().to_string())?;
    
    let total_occurrences: usize = results.iter().map(|r| r.count()).sum();
    formatter.stats("Total occurrences", &total_occurrences.to_string())?;

    // Provide helpful tips based on results
    if results.len() > 10 {
        formatter.tip("Consider reviewing the most frequently used globals for optimization opportunities")?;
    }
    
    if total_occurrences > 100 {
        formatter.tip("High global usage detected - consider localizing frequently accessed globals")?;
    }

    formatter.flush()?;
    Ok(())
}

fn output_to_file(results: &[ProcessResult], output_path: &std::path::Path) -> Result<()> {
    let timestamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC");
    let mut content = format!(
        "WoW Global Variable Analysis Results\n\
         Generated: {}\n\
         Tool: wow_global_check v{}\n\
         =========================================\n\n\
         SUMMARY: {} unique global patterns found\n\n",
        timestamp,
        env!("CARGO_PKG_VERSION"),
        results.len()
    );

    for result in results {
        // Calculate operation breakdown
        let get_count = result.occurrences.iter()
            .filter(|o| o.operation_type == OperationType::Get)
            .count();
        let set_count = result.occurrences.iter()
            .filter(|o| o.operation_type == OperationType::Set)
            .count();

        content.push_str(&format!(
            "File: {}\n\
             Global: {}\n\
             Count: {}\n\
             Operations: {} reads, {} writes\n\
             Lines: {:?}\n\
             ---\n\n",
            result.filename(),
            result.global_name,
            result.count(),
            get_count,
            set_count,
            result.line_numbers()
        ));
    }

    fs::write(output_path, content)
        .map_err(|e| WowGlobalCheckError::file_processing(output_path.to_path_buf(), Box::new(e)))?;
    Ok(())
}