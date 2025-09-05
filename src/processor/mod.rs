use crate::config::Config;
use crate::error::Result;
use std::path::PathBuf;
use std::sync::Arc;

pub mod file_finder;
pub mod analyzer;
pub mod output;
pub mod progress;

pub use file_finder::find_lua_files;
pub use analyzer::{ProcessResult, Occurrence, OperationType};
pub use output::output_results;
pub use progress::{ProgressReporter, ConsoleProgressReporter, QuietProgressReporter, create_progress_reporter};

/// Main processing pipeline for analyzing Lua files
/// 
/// The `ProcessingPipeline` orchestrates the complete analysis workflow:
/// 1. **File Discovery**: Find all Lua files in the target directory
/// 2. **Analysis**: Process files using either source code or runtime analysis
/// 3. **Aggregation**: Collect and deduplicate results
/// 
/// The pipeline supports different progress reporting modes and handles
/// errors gracefully, collecting warnings without stopping the entire process.
/// 
/// # Architecture
/// 
/// The pipeline uses a three-stage architecture:
/// - **Discovery Stage**: Uses `file_finder` to locate Lua files
/// - **Analysis Stage**: Uses `analyzer` to process files in parallel
/// - **Aggregation Stage**: Collects and organizes results
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, ProcessingPipeline};
/// 
/// # fn main() -> wow_global_check::Result<()> {
/// let config = Config::default();
/// let pipeline = ProcessingPipeline::new(config);
/// 
/// let results = pipeline.run()?;
/// println!("Found {} global patterns", results.len());
/// # Ok(())
/// # }
/// ```
pub struct ProcessingPipeline {
    config: Arc<Config>,
    progress_reporter: Box<dyn ProgressReporter>,
    quiet: bool,
}

impl ProcessingPipeline {
    /// Create a new processing pipeline with the given configuration
    /// 
    /// Creates a pipeline with default console progress reporting.
    /// The pipeline will display progress information to the user
    /// during processing.
    /// 
    /// # Arguments
    /// 
    /// * `config` - Validated configuration for the analysis
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::{Config, ProcessingPipeline};
    /// 
    /// let config = Config::default();
    /// let pipeline = ProcessingPipeline::new(config);
    /// ```
    pub fn new(config: Config) -> Self {
        let progress_reporter = create_progress_reporter(false); // Default to console reporter
        Self {
            config: Arc::new(config),
            progress_reporter,
            quiet: false,
        }
    }

    /// Create a new processing pipeline with custom progress reporter
    /// 
    /// Creates a pipeline with a custom progress reporter implementation.
    /// This allows for different progress reporting strategies (console, quiet, custom).
    /// 
    /// # Arguments
    /// 
    /// * `config` - Validated configuration for the analysis
    /// * `progress_reporter` - Custom progress reporter implementation
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::{Config, ProcessingPipeline, QuietProgressReporter};
    /// 
    /// let config = Config::default();
    /// let quiet_reporter = Box::new(QuietProgressReporter::new());
    /// let pipeline = ProcessingPipeline::with_progress_reporter(config, quiet_reporter);
    /// ```
    pub fn with_progress_reporter(config: Config, progress_reporter: Box<dyn ProgressReporter>) -> Self {
        Self {
            config: Arc::new(config),
            progress_reporter,
            quiet: false,
        }
    }

    /// Create a new processing pipeline with quiet progress reporting
    /// 
    /// Creates a pipeline that doesn't display progress information.
    /// Useful for automated scripts or when progress output is not desired.
    /// 
    /// # Arguments
    /// 
    /// * `config` - Validated configuration for the analysis
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::{Config, ProcessingPipeline};
    /// 
    /// let config = Config::default();
    /// let pipeline = ProcessingPipeline::with_quiet_progress(config);
    /// ```
    pub fn with_quiet_progress(config: Config) -> Self {
        let progress_reporter = create_progress_reporter(true);
        Self {
            config: Arc::new(config),
            progress_reporter,
            quiet: true,
        }
    }

    /// Run the complete processing pipeline
    /// 
    /// Executes all three stages of the pipeline:
    /// 1. Discovers Lua files in the target directory
    /// 2. Analyzes files for global variable usage patterns
    /// 3. Aggregates and deduplicates results
    /// 
    /// The method provides progress feedback and handles errors gracefully,
    /// collecting warnings without stopping the entire process.
    /// 
    /// # Returns
    /// 
    /// A vector of `ProcessResult` containing all discovered global variable patterns,
    /// sorted by file path and global name for consistent output.
    /// 
    /// # Errors
    /// 
    /// Returns an error if:
    /// - The target directory cannot be accessed
    /// - Critical file system errors occur
    /// - Configuration validation fails during processing
    /// 
    /// # Examples
    /// 
    /// ```rust,no_run
    /// use wow_global_check::{Config, ProcessingPipeline};
    /// 
    /// # fn main() -> wow_global_check::Result<()> {
    /// let config = Config::default();
    /// let pipeline = ProcessingPipeline::new(config);
    /// 
    /// let results = pipeline.run()?;
    /// 
    /// for result in &results {
    ///     println!("Found '{}' in {} ({} times)", 
    ///         result.global_name, 
    ///         result.filename(), 
    ///         result.count()
    ///     );
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn run(&self) -> Result<Vec<ProcessResult>> {
        // Stage 1: Discover files
        let files = self.discover_files()?;
        
        if files.is_empty() {
            if !self.quiet {
                println!("🔍 No Lua files found to process");
            }
            return Ok(Vec::new());
        }

        if !self.quiet {
            println!("📁 Found {} Lua files to analyze", files.len());
        }

        // Stage 2: Analyze files with progress reporting
        let results = self.analyze_files(files)?;

        // Stage 3: Aggregate and deduplicate results
        let aggregated_results = self.aggregate_results(results);

        Ok(aggregated_results)
    }

    /// Stage 1: Discover Lua files in the target directory
    fn discover_files(&self) -> Result<Vec<PathBuf>> {
        let dir_path = self.config.dir_path.to_string_lossy();
        file_finder::find_lua_files(&dir_path, &self.config.ignores)
    }

    /// Stage 2: Analyze discovered files for global variable usage
    fn analyze_files(&self, files: Vec<PathBuf>) -> Result<Vec<ProcessResult>> {
        analyzer::process_files_with_progress(files, &self.config, &*self.progress_reporter)
    }

    /// Stage 3: Aggregate and deduplicate results
    fn aggregate_results(&self, results: Vec<ProcessResult>) -> Vec<ProcessResult> {
        // For now, return results as-is since the analyzer already handles aggregation
        // This method provides a hook for future aggregation logic
        results
    }
}