//! # WoW Global Check Library
//!
//! A high-performance tool for analyzing Lua files in World of Warcraft addons
//! to identify global variable usage patterns that can cause performance issues.
//!
//! This library provides both source code analysis and Lua runtime analysis capabilities
//! to detect global variable access patterns in World of Warcraft addon code. Global
//! variable access can be a significant performance bottleneck in WoW addons, and this
//! tool helps developers identify and optimize these patterns.
//!
//! ## Features
//!
//! - **Fast parallel processing** of Lua files using Rayon
//! - **Dual analysis modes**: Source code regex analysis and Lua runtime bytecode analysis
//! - **Flexible ignore patterns** via `.gcignore` files and configuration
//! - **Memory-mapped file processing** for efficient handling of large files
//! - **Comprehensive error handling** with actionable error messages
//! - **Progress reporting** with speed indicators and ETA
//! - **Cross-platform path handling** with proper normalization
//! - **Configurable concurrency** with automatic CPU detection
//!
//! ## Analysis Modes
//!
//! ### Source Code Analysis (Default)
//! Analyzes Lua source files using regex patterns to detect `GETGLOBAL` calls.
//! This is fast but may miss some dynamic global access patterns.
//!
//! ### Lua Runtime Analysis (Optional)
//! Uses the Lua compiler (`luac`) to generate bytecode and analyzes the bytecode
//! for global variable operations. This is more accurate but requires Lua to be installed.
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use wow_global_check::{Config, ProcessingPipeline};
//!
//! # fn main() -> wow_global_check::Result<()> {
//! // Load configuration from file or use defaults
//! let config = Config::default();
//!
//! // Create processing pipeline
//! let pipeline = ProcessingPipeline::new(config);
//!
//! // Run analysis
//! let results = pipeline.run()?;
//!
//! println!("Found {} global variable patterns", results.len());
//! for result in results.iter().take(5) {
//!     println!("  {} in {} ({} occurrences)", 
//!         result.global_name, 
//!         result.filename(), 
//!         result.count()
//!     );
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Configuration
//!
//! The library supports configuration via YAML files:
//!
//! ```yaml
//! # config.yaml
//! dir: "./my-addon"           # Directory to analyze
//! output: "results.txt"       # Optional output file
//! lua_root_dir: "/usr/bin"    # Optional Lua installation path
//! concurrency: 8              # Number of parallel threads
//! ignores:                    # Ignore patterns
//!   - "Libraries/**"
//!   - "*.backup"
//! ```
//!
//! ## Error Handling
//!
//! All functions return `Result<T, WowGlobalCheckError>` with detailed error messages
//! and suggestions for resolution. Errors include context about what went wrong and
//! how to fix it.
//!
//! ## Performance
//!
//! The library is optimized for performance with:
//! - Parallel file processing using work-stealing
//! - Memory-mapped file I/O for large files
//! - Compiled regex patterns with static initialization
//! - String interning to reduce memory allocation
//! - Efficient result aggregation and deduplication

pub mod config;
pub mod error;
pub mod output;
pub mod processor;

// Re-export commonly used types and functions
pub use config::{load_config, load_config_with_quiet, Config};
pub use error::{Result, WowGlobalCheckError};
pub use output::{OutputFormatter, JsonOutput, JsonFormatter, OutputMode};
pub use processor::{
    ProcessingPipeline, ProcessResult, Occurrence, OperationType,
    find_lua_files, output_results,
};
pub use processor::file_finder::create_sample_gcignore_file;

/// Library version information from Cargo.toml
/// 
/// This constant contains the current version of the library as specified
/// in the `Cargo.toml` file. Useful for version reporting and compatibility checks.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Library name from Cargo.toml
/// 
/// The package name as defined in `Cargo.toml`. Used for identification
/// and logging purposes.
pub const NAME: &str = env!("CARGO_PKG_NAME");

/// Library description from Cargo.toml
/// 
/// A brief description of what this library does, as specified in the
/// `Cargo.toml` file.
pub const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");