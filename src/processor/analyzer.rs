use crate::config::Config;
use crate::error::{Result, WowGlobalCheckError};
use crate::processor::progress::ProgressReporter;
use memmap2::Mmap;
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

/// Enhanced result structure with PathBuf and occurrence tracking
/// 
/// This struct represents a single global variable pattern found in a Lua file.
/// It includes the file path, global variable name, and detailed information
/// about each occurrence including line numbers and operation types.
/// 
/// # Features
/// 
/// - **Memory Efficient**: Uses `Arc<str>` for global names to reduce memory usage
/// - **Detailed Tracking**: Records line numbers and operation types for each occurrence
/// - **Sortable**: Implements comparison traits for consistent ordering
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::{ProcessResult, Occurrence, OperationType};
/// use std::path::PathBuf;
/// use std::sync::Arc;
/// 
/// // Results are typically created by the analyzer, but can be constructed manually
/// let result = ProcessResult {
///     file_path: PathBuf::from("MyAddon.lua"),
///     global_name: Arc::from("SomeGlobalVar"),
///     occurrences: vec![
///         Occurrence { line_number: 42, operation_type: OperationType::Get },
///         Occurrence { line_number: 84, operation_type: OperationType::Set },
///     ],
/// };
/// 
/// println!("Found {} occurrences of {}", result.count(), result.global_name);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    pub file_path: PathBuf,
    pub global_name: Arc<str>,
    pub occurrences: Vec<Occurrence>,
}

/// Represents a single occurrence of a global variable usage
/// 
/// This struct captures detailed information about where and how a global
/// variable is accessed in the code. It includes the line number and the
/// type of operation (read or write).
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::{Occurrence, OperationType};
/// 
/// let read_occurrence = Occurrence {
///     line_number: 42,
///     operation_type: OperationType::Get,
/// };
/// 
/// let write_occurrence = Occurrence {
///     line_number: 84,
///     operation_type: OperationType::Set,
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub line_number: usize,
    pub operation_type: OperationType,
}

/// Type of global variable operation
/// 
/// This enum distinguishes between different types of global variable access:
/// - `Get`: Reading from a global variable (GETGLOBAL operation)
/// - `Set`: Writing to a global variable (SETGLOBAL operation)
/// 
/// Understanding the operation type helps identify performance patterns:
/// - Frequent `Get` operations may benefit from localization
/// - `Set` operations may indicate global state modification
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::OperationType;
/// 
/// match operation_type {
///     OperationType::Get => println!("Reading global variable"),
///     OperationType::Set => println!("Writing global variable"),
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationType {
    Get,
    Set,
}

impl ProcessResult {
    fn new(file_path: PathBuf, global_name: Arc<str>, line_number: usize, operation_type: OperationType) -> Self {
        Self {
            file_path,
            global_name,
            occurrences: vec![Occurrence { line_number, operation_type }],
        }
    }

    fn add_occurrence(&mut self, line_number: usize, operation_type: OperationType) {
        self.occurrences.push(Occurrence { line_number, operation_type });
    }

    /// Get total count of occurrences
    /// 
    /// Returns the total number of times this global variable was accessed
    /// in the file, including both read and write operations.
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// # use wow_global_check::{ProcessResult, Occurrence, OperationType};
    /// # use std::path::PathBuf;
    /// # use std::sync::Arc;
    /// # let result = ProcessResult {
    /// #     file_path: PathBuf::from("test.lua"),
    /// #     global_name: Arc::from("TestVar"),
    /// #     occurrences: vec![
    /// #         Occurrence { line_number: 1, operation_type: OperationType::Get },
    /// #         Occurrence { line_number: 2, operation_type: OperationType::Set },
    /// #     ],
    /// # };
    /// println!("Variable accessed {} times", result.count());
    /// ```
    pub fn count(&self) -> usize {
        self.occurrences.len()
    }

    /// Get line numbers for all occurrences
    /// 
    /// Returns a vector of line numbers where this global variable was accessed.
    /// The line numbers are in the order they were discovered during analysis.
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// # use wow_global_check::{ProcessResult, Occurrence, OperationType};
    /// # use std::path::PathBuf;
    /// # use std::sync::Arc;
    /// # let result = ProcessResult {
    /// #     file_path: PathBuf::from("test.lua"),
    /// #     global_name: Arc::from("TestVar"),
    /// #     occurrences: vec![
    /// #         Occurrence { line_number: 42, operation_type: OperationType::Get },
    /// #         Occurrence { line_number: 84, operation_type: OperationType::Set },
    /// #     ],
    /// # };
    /// let lines = result.line_numbers();
    /// println!("Found on lines: {:?}", lines); // [42, 84]
    /// ```
    pub fn line_numbers(&self) -> Vec<usize> {
        self.occurrences.iter().map(|o| o.line_number).collect()
    }

    /// Get filename as string for backward compatibility
    /// 
    /// Returns the file path as a string. This method provides backward
    /// compatibility with code that expects string file paths.
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// # use wow_global_check::{ProcessResult, Occurrence, OperationType};
    /// # use std::path::PathBuf;
    /// # use std::sync::Arc;
    /// # let result = ProcessResult {
    /// #     file_path: PathBuf::from("MyAddon.lua"),
    /// #     global_name: Arc::from("TestVar"),
    /// #     occurrences: vec![],
    /// # };
    /// println!("Processing file: {}", result.filename());
    /// ```
    pub fn filename(&self) -> String {
        self.file_path.to_string_lossy().to_string()
    }
}

/// String interning system for memory optimization
struct StringInterner {
    strings: Mutex<HashSet<Arc<str>>>,
}

impl StringInterner {
    fn new() -> Self {
        Self {
            strings: Mutex::new(HashSet::new()),
        }
    }

    fn intern(&self, s: &str) -> Arc<str> {
        let mut strings = self.strings.lock().unwrap();
        if let Some(existing) = strings.get(s) {
            existing.clone()
        } else {
            let arc_str: Arc<str> = Arc::from(s);
            strings.insert(arc_str.clone());
            arc_str
        }
    }
}

/// Main file processing function with improved concurrency and progress reporting
/// 
/// This function processes a list of Lua files to detect global variable usage patterns.
/// It uses parallel processing for performance and provides progress reporting through
/// a console progress reporter.
/// 
/// # Arguments
/// 
/// * `files` - Vector of file paths to process
/// * `config` - Configuration containing analysis settings
/// 
/// # Returns
/// 
/// A vector of `ProcessResult` containing all discovered global variable patterns
/// 
/// # Analysis Methods
/// 
/// The function attempts two analysis methods in order:
/// 1. **Lua Runtime Analysis**: If `lua_root_dir` is configured, uses `luac` and `lua` for bytecode analysis
/// 2. **Source Code Analysis**: Falls back to regex-based source code analysis
/// 
/// # Performance Features
/// 
/// - **Parallel Processing**: Uses Rayon for multi-threaded file processing
/// - **Memory Mapping**: Uses memory-mapped files for efficient I/O
/// - **String Interning**: Reduces memory usage for repeated global names
/// - **Progress Reporting**: Shows processing speed and estimated completion time
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, process_files};
/// use std::path::PathBuf;
/// 
/// let config = Config::default();
/// let files = vec![PathBuf::from("addon.lua")];
/// let results = process_files(files, &config)?;
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn process_files(files: Vec<PathBuf>, config: &Config) -> Result<Vec<ProcessResult>> {
    use crate::processor::progress::ConsoleProgressReporter;
    let progress_reporter = ConsoleProgressReporter::new();
    process_files_with_progress(files, config, &progress_reporter)
}

/// Configuration for optimized parallel processing
/// 
/// This struct contains parameters for fine-tuning the parallel processing
/// performance based on system resources and workload characteristics.
#[derive(Debug, Clone)]
struct ProcessingConfig {
    /// Number of worker threads for parallel processing
    thread_count: usize,
    /// Maximum number of files to process in memory simultaneously (backpressure)
    max_concurrent_files: usize,
    /// Chunk size for work-stealing optimization
    chunk_size: usize,
    /// Memory threshold for switching processing strategies (in bytes)
    memory_threshold: u64,
}

impl ProcessingConfig {
    /// Create optimized processing configuration based on system resources
    /// 
    /// This method analyzes system resources and workload characteristics to
    /// determine optimal parallel processing parameters:
    /// - Thread count based on CPU cores and user configuration
    /// - Backpressure limits based on available memory
    /// - Chunk sizes optimized for work-stealing efficiency
    fn new(config: &Config, file_count: usize) -> Self {
        let cpu_count = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        
        // Use configured concurrency, but cap at 2x CPU cores for optimal performance
        let thread_count = config.concurrency_usize().min(cpu_count * 2);
        
        // Calculate backpressure limit based on available memory and file count
        // Aim to keep memory usage under control while maximizing throughput
        let max_concurrent_files = calculate_backpressure_limit(file_count, thread_count);
        
        // Optimize chunk size for work-stealing based on file count and thread count
        // Smaller chunks provide better load balancing but increase overhead
        let chunk_size = calculate_optimal_chunk_size(file_count, thread_count);
        
        // Set memory threshold for large file processing strategy selection
        // Files larger than this will use memory-mapped processing
        let memory_threshold = 1024 * 1024; // 1MB threshold
        
        Self {
            thread_count,
            max_concurrent_files,
            chunk_size,
            memory_threshold,
        }
    }
}

/// Calculate optimal backpressure limit to prevent memory exhaustion
/// 
/// This function determines how many files can be processed concurrently
/// without exhausting system memory. It considers:
/// - Total number of files to process
/// - Number of worker threads
/// - Estimated memory usage per file
fn calculate_backpressure_limit(file_count: usize, thread_count: usize) -> usize {
    // Base limit: 2x thread count to ensure threads stay busy
    let base_limit = thread_count * 2;
    
    // Scale with file count, but cap to prevent memory issues
    let scaled_limit = (file_count / 10).max(base_limit);
    
    // Cap at reasonable maximum to prevent memory exhaustion
    // This prevents processing thousands of files simultaneously
    scaled_limit.min(100)
}

/// Calculate optimal chunk size for work-stealing efficiency
/// 
/// This function determines the optimal chunk size for parallel iteration
/// to balance load balancing with overhead:
/// - Smaller chunks: Better load balancing, higher overhead
/// - Larger chunks: Lower overhead, potential load imbalance
fn calculate_optimal_chunk_size(file_count: usize, thread_count: usize) -> usize {
    if file_count < thread_count * 4 {
        // Few files: use small chunks for better distribution
        1
    } else if file_count < thread_count * 20 {
        // Medium workload: balance overhead and distribution
        file_count / (thread_count * 4)
    } else {
        // Large workload: use larger chunks to reduce overhead
        file_count / (thread_count * 2)
    }.max(1) // Ensure minimum chunk size of 1
}

/// Main file processing function with custom progress reporter
/// 
/// This is the core processing function that analyzes Lua files for global variable
/// usage patterns. It supports custom progress reporting and provides detailed
/// error handling and performance optimization.
/// 
/// # Arguments
/// 
/// * `files` - Vector of file paths to process
/// * `config` - Configuration containing analysis settings and paths
/// * `progress_reporter` - Custom progress reporter for tracking analysis progress
/// 
/// # Returns
/// 
/// A vector of `ProcessResult` sorted by file path and global name for consistent output
/// 
/// # Processing Pipeline
/// 
/// 1. **Configuration**: Optimizes processing parameters based on system resources
/// 2. **Thread Pool Setup**: Configures Rayon thread pool for optimal performance
/// 3. **Backpressure Control**: Implements memory-aware processing limits
/// 4. **Work-Stealing**: Uses optimized chunk sizes for load balancing
/// 5. **Result Aggregation**: Collects results in a thread-safe manner
/// 6. **Error Collection**: Gathers non-fatal errors as warnings
/// 7. **Sorting**: Orders results consistently for output
/// 
/// # Performance Optimizations
/// 
/// - **Adaptive Thread Pool**: Configures thread count based on CPU cores and workload
/// - **Backpressure Control**: Prevents memory exhaustion with concurrent file limits
/// - **Work-Stealing**: Optimizes chunk sizes for better load balancing
/// - **Memory-Mapped I/O**: Uses efficient file processing for large files
/// - **String Interning**: Reduces memory usage for repeated global names
/// 
/// # Error Handling
/// 
/// The function uses a resilient error handling strategy:
/// - Individual file errors don't stop the entire process
/// - Errors are collected and reported as warnings
/// - Processing continues with remaining files
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, process_files_with_progress, ConsoleProgressReporter};
/// use std::path::PathBuf;
/// 
/// let config = Config::default();
/// let files = vec![PathBuf::from("addon.lua")];
/// let progress_reporter = ConsoleProgressReporter::new();
/// 
/// let results = process_files_with_progress(files, &config, &progress_reporter)?;
/// println!("Processed {} files, found {} patterns", files.len(), results.len());
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn process_files_with_progress(
    files: Vec<PathBuf>, 
    config: &Config, 
    progress_reporter: &dyn ProgressReporter
) -> Result<Vec<ProcessResult>> {
    let total_files = files.len();
    
    // Return early if no files to process
    if total_files == 0 {
        return Ok(Vec::new());
    }
    
    // Create optimized processing configuration based on system resources
    let processing_config = ProcessingConfig::new(config, total_files);
    
    // Configure Rayon thread pool for optimal performance
    // This ensures we use the right number of threads for the workload
    let thread_pool = rayon::ThreadPoolBuilder::new()
        .num_threads(processing_config.thread_count)
        .thread_name(|index| format!("lua-analyzer-{}", index))
        .build()
        .map_err(|e| WowGlobalCheckError::Config {
            message: format!("Failed to create thread pool: {}", e),
        })?;
    
    // Start progress reporting only when we have files to process
    progress_reporter.start(total_files);
    
    // Thread-safe data structures for parallel processing
    // Using Arc<Mutex<T>> pattern for shared mutable state across threads
    
    // Results map: stores aggregated results keyed by "file::global_name"
    // This allows efficient deduplication and aggregation of multiple occurrences
    let results_map: Arc<Mutex<HashMap<String, ProcessResult>>> = Arc::new(Mutex::new(HashMap::new()));
    
    // Error collection: stores non-fatal errors as warnings without stopping processing
    // This implements a resilient error handling strategy
    let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    
    // String interner: reduces memory usage by sharing identical global variable names
    // Multiple files often reference the same globals, so interning saves significant memory
    let interner = Arc::new(StringInterner::new());
    
    // Progress counter: thread-safe atomic counter for tracking completed files
    // Used to update progress reporting from multiple worker threads without mutex overhead
    let progress_counter = Arc::new(AtomicUsize::new(0));
    
    // Backpressure control: limit concurrent file processing to prevent memory exhaustion
    // This semaphore-like mechanism ensures we don't process too many large files simultaneously
    let active_files = Arc::new(AtomicUsize::new(0));
    let max_concurrent = processing_config.max_concurrent_files;
    
    // Performance monitoring for adaptive optimization
    let processed_bytes = Arc::new(AtomicUsize::new(0));
    
    // Execute parallel processing in the configured thread pool
    thread_pool.install(|| {
        // Parallel processing using optimized work-stealing with custom chunk size
        // The chunk size is calculated to balance load distribution with overhead
        files.par_chunks(processing_config.chunk_size).for_each(|chunk| {
            // Process each chunk of files
            for file_path in chunk {
                // Implement backpressure: wait if too many files are being processed
                loop {
                    let current_active = active_files.load(Ordering::Acquire);
                    if current_active < max_concurrent {
                        // Try to increment the active counter
                        if active_files.compare_exchange_weak(
                            current_active,
                            current_active + 1,
                            Ordering::AcqRel,
                            Ordering::Acquire
                        ).is_ok() {
                            break; // Successfully acquired slot
                        }
                    } else {
                        // Too many active files, wait briefly before retrying
                        thread::sleep(Duration::from_millis(1));
                    }
                }
                // Process individual file and handle results/errors
                let file_size = std::fs::metadata(file_path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                
                match process_single_file_optimized(file_path, config, &processing_config) {
                    Ok(file_results) => {
                        // Track processed bytes for performance monitoring
                        processed_bytes.fetch_add(file_size as usize, Ordering::Relaxed);
                        
                        // Only process non-empty results to avoid unnecessary locking
                        if !file_results.is_empty() {
                            // Critical section: merge results into shared map
                            // Lock is held for minimal time to reduce contention between threads
                            let mut map = results_map.lock().unwrap();
                            
                            // Process each global variable found in this file
                            for (global_name, line_number, operation_type) in file_results {
                                // Intern the global name to reduce memory usage
                                // Multiple files often reference the same globals
                                let interned_name = interner.intern(&global_name);
                                
                                // Create unique key combining file path and global name
                                // This allows tracking the same global across different files
                                let key = format!("{}::{}", file_path.display(), global_name);
                                
                                // Aggregate multiple occurrences of the same global in the same file
                                if let Some(existing) = map.get_mut(&key) {
                                    // Add this occurrence to existing result
                                    existing.add_occurrence(line_number, operation_type);
                                } else {
                                    // Create new result entry for this file-global combination
                                    map.insert(key, ProcessResult::new(
                                        file_path.clone(), 
                                        interned_name, 
                                        line_number, 
                                        operation_type
                                    ));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        // Non-fatal error handling: collect errors as warnings
                        // Individual file failures don't stop the entire processing pipeline
                        let mut errors_vec = errors.lock().unwrap();
                        errors_vec.push(format!("Error processing {}: {}", file_path.display(), e));
                    }
                }
                
                // Release backpressure slot
                active_files.fetch_sub(1, Ordering::AcqRel);
                
                // Update progress reporting with atomic counter (no mutex needed)
                // This provides real-time feedback to the user about processing status
                let completed = progress_counter.fetch_add(1, Ordering::Relaxed) + 1;
                progress_reporter.set_position(completed);
            }
        });
    });
    
    // Check for errors
    let errors_vec = errors.lock().unwrap();
    if !errors_vec.is_empty() {
        eprintln!("⚠️  Warnings during processing:");
        for error in errors_vec.iter() {
            eprintln!("  ❌ {}", error);
        }
    }
    
    // Finish progress reporting
    progress_reporter.finish("✅ Analysis complete!");
    
    // Extract results from the thread-safe map and sort for consistent output
    let map = results_map.lock().unwrap();
    let mut results: Vec<ProcessResult> = map.values().cloned().collect();
    results.sort_by(|a, b| {
        a.file_path.cmp(&b.file_path)
            .then_with(|| a.global_name.cmp(&b.global_name))
    });
    
    Ok(results)
}



/// Optimized single file processing with adaptive strategy selection
/// 
/// This function selects the optimal processing strategy based on file size
/// and system resources. It implements adaptive processing to handle both
/// small and large files efficiently.
fn process_single_file_optimized(
    file_path: &PathBuf,
    config: &Config,
    processing_config: &ProcessingConfig,
) -> Result<Vec<(String, usize, OperationType)>> {
    // Get file size for strategy selection
    let file_size = std::fs::metadata(file_path)
        .map(|m| m.len())
        .unwrap_or(0);
    
    // Try Lua runtime analysis first if configured
    if let Some(lua_root_dir) = &config.lua_root_dir {
        if let Ok(results) = process_with_lua_runtime(file_path, lua_root_dir) {
            return Ok(results);
        }
    }

    // Select processing strategy based on file size
    if file_size > processing_config.memory_threshold {
        // Large file: use memory-mapped processing
        process_source_file_fast(file_path)
    } else {
        // Small file: use in-memory processing for better performance
        process_source_file_in_memory(file_path)
    }
}



/// Process a Lua file using Lua runtime analysis (luac + globals.lua)
/// 
/// This function implements the two-stage Lua runtime analysis pipeline:
/// 1. Use luac to compile the Lua file and generate bytecode listing
/// 2. Pipe the bytecode through globals.lua script to extract global operations
/// 
/// This method is more accurate than source code analysis as it captures
/// the actual bytecode operations, including dynamically generated globals.
fn process_with_lua_runtime(
    file_path: &Path,
    lua_root_dir: &Path,
) -> Result<Vec<(String, usize, OperationType)>> {
    // Construct paths to Lua executables (Windows-specific .exe extension)
    let luac_path = lua_root_dir.join("luac.exe");
    let lua_path = lua_root_dir.join("lua.exe");
    let globals_lua_path = PathBuf::from("globals.lua");

    // Stage 1: Execute luac -l to generate bytecode listing
    // The -l flag produces a human-readable listing of the compiled bytecode
    // This includes all GETGLOBAL and SETGLOBAL operations with line numbers
    let luac_output = Command::new(&luac_path)
        .args(["-l"])  // List bytecode operations
        .arg(file_path)
        .output()
        .map_err(|e| WowGlobalCheckError::lua_runtime(format!("luac execution failed: {}", e)))?;

    // Check if luac compilation was successful
    if !luac_output.status.success() {
        let error_msg = String::from_utf8_lossy(&luac_output.stderr);
        return Err(WowGlobalCheckError::lua_runtime(format!("luac failed: {}", error_msg)));
    }

    // Stage 2: Pipe luac output through globals.lua script
    // The globals.lua script parses the bytecode listing and extracts global operations
    // It filters and formats the output to show only global variable access patterns
    let mut lua_cmd = Command::new(&lua_path);
    lua_cmd.arg(&globals_lua_path);  // Script to process bytecode
    lua_cmd.arg(file_path);          // Original file path for context
    lua_cmd.stdin(std::process::Stdio::piped());   // Accept luac output as input
    lua_cmd.stdout(std::process::Stdio::piped());  // Capture processed output
    lua_cmd.stderr(std::process::Stdio::piped());  // Capture any errors

    let mut child = lua_cmd.spawn()
        .map_err(|e| WowGlobalCheckError::lua_runtime(format!("lua execution failed: {}", e)))?;

    // Pipe the luac bytecode output to the globals.lua script
    // This creates a pipeline: luac -l file.lua | lua globals.lua file.lua
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin
            .write_all(&luac_output.stdout)
            .map_err(|e| WowGlobalCheckError::lua_runtime(format!("Failed to write to lua stdin: {}", e)))?;
    }

    // Wait for the globals.lua script to complete and capture its output
    let output = child
        .wait_with_output()
        .map_err(|e| WowGlobalCheckError::lua_runtime(format!("Failed to read lua output: {}", e)))?;

    if !output.status.success() {
        let error_msg = String::from_utf8_lossy(&output.stderr);
        return Err(WowGlobalCheckError::lua_runtime(format!("lua globals.lua failed: {}", error_msg)));
    }

    // Stage 3: Parse the globals.lua output to extract global variable information
    let mut results = Vec::new();
    let globals_output_str = String::from_utf8_lossy(&output.stdout);

    // Process each line of output from globals.lua
    // The script outputs lines containing GETGLOBAL or SETGLOBAL operations
    for line in globals_output_str.lines() {
        // Quick filter: only process lines that contain global operations
        if line.contains("GETGLOBAL") || line.contains("SETGLOBAL") {
            let trimmed_line = line.trim();
            
            // Extract the global variable name using regex patterns
            if let Some(global_name) = extract_global_name_from_globals_output(trimmed_line) {
                // Extract line number information for source code mapping
                let line_number = extract_line_number_from_globals_output(trimmed_line);
                
                // Determine operation type based on the bytecode instruction
                let operation_type = if line.contains("GETGLOBAL") {
                    OperationType::Get  // Reading from global variable
                } else {
                    OperationType::Set  // Writing to global variable
                };
                
                results.push((global_name, line_number, operation_type));
            }
        }
    }

    Ok(results)
}

// Thread-safe regex patterns using OnceLock for efficient compilation and reuse
// These patterns are compiled once and reused across all threads for optimal performance
static GLOBAL_REGEX: OnceLock<Regex> = OnceLock::new();
static ALT_REGEX: OnceLock<Regex> = OnceLock::new();
static FLEXIBLE_REGEX: OnceLock<Regex> = OnceLock::new();
static LINE_REGEX: OnceLock<Regex> = OnceLock::new();

/// Primary regex pattern for parsing Lua bytecode output from globals.lua
/// Matches format: [line_number] GETGLOBAL/SETGLOBAL operand1 operand2 ; global_name
/// Example: "[492] GETGLOBAL 4 -23 ; GetUnitInfo"
fn get_global_regex() -> &'static Regex {
    GLOBAL_REGEX.get_or_init(|| {
        Regex::new(r"\[\d+\]\s+(GET|SET)GLOBAL\s+\d+\s+-?\d+\s*;\s*(.+?)(?:\s*$)")
            .expect("Failed to compile global regex")
    })
}

/// Alternative regex pattern for bytecode without line number brackets
/// Matches format: GETGLOBAL/SETGLOBAL operand1 operand2 ; global_name
/// Example: "GETGLOBAL 4 -23 ; SomeGlobal"
fn get_alt_regex() -> &'static Regex {
    ALT_REGEX.get_or_init(|| {
        Regex::new(r"(GET|SET)GLOBAL\s+\d+\s+-?\d+\s*;\s*(.+?)(?:\s*$)")
            .expect("Failed to compile alt regex")
    })
}

/// Flexible fallback regex for malformed or variant bytecode formats
/// Matches any GETGLOBAL/SETGLOBAL followed by semicolon and global name
/// This catches edge cases where operand format varies
fn get_flexible_regex() -> &'static Regex {
    FLEXIBLE_REGEX.get_or_init(|| {
        Regex::new(r"(GET|SET)GLOBAL.*?;\s*(.+?)(?:\s*$)")
            .expect("Failed to compile flexible regex")
    })
}

/// Regex for extracting line numbers from bracketed format
/// Matches format: [line_number]
/// Example: "[492]" -> captures "492"
fn get_line_regex() -> &'static Regex {
    LINE_REGEX.get_or_init(|| {
        Regex::new(r"\[(\d+)\]")
            .expect("Failed to compile line regex")
    })
}

/// Extract global variable name from Lua bytecode output
/// 
/// This function implements a multi-stage parsing strategy to handle different
/// formats of Lua bytecode output from the globals.lua script. It tries patterns
/// in order of specificity, from most specific to most flexible.
fn extract_global_name_from_globals_output(line: &str) -> Option<String> {
    // Stage 1: Try primary pattern with line numbers and full operand format
    // Pattern: [492] GETGLOBAL 4 -23 ; GetUnitInfo
    // This is the most common and reliable format from luac -l output
    if let Some(captures) = get_global_regex().captures(line) {
        if let Some(global_name) = captures.get(2) {
            let name = global_name.as_str().trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }

    // Stage 2: Try alternative pattern without line number brackets
    // Pattern: GETGLOBAL 4 -23 ; SomeGlobal
    // Some Lua versions or processing may strip the line number brackets
    if let Some(captures) = get_alt_regex().captures(line) {
        if let Some(global_name) = captures.get(2) {
            let name = global_name.as_str().trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }

    // Stage 3: Flexible fallback pattern for edge cases
    // Pattern: GETGLOBAL<anything>; global_name
    // This catches malformed output or different Lua versions with variant operand formats
    if let Some(captures) = get_flexible_regex().captures(line) {
        if let Some(global_name) = captures.get(2) {
            let name = global_name.as_str().trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    
    // No pattern matched - this line doesn't contain a recognizable global operation
    None
}

/// Extract line number from Lua bytecode output
/// 
/// Parses the line number from bracketed format in bytecode output.
/// Returns 0 if no line number is found, which serves as a fallback
/// for cases where line information is not available.
fn extract_line_number_from_globals_output(line: &str) -> usize {
    // Look for pattern [line_number] at the beginning of the line
    if let Some(captures) = get_line_regex().captures(line) {
        if let Some(line_match) = captures.get(1) {
            // Parse the captured line number, defaulting to 0 on parse failure
            return line_match.as_str().parse().unwrap_or(0);
        }
    }
    // Return 0 as fallback when no line number is found
    // This allows processing to continue even with incomplete line information
    0
}

/// Process a small Lua file using in-memory analysis
/// 
/// This function loads the entire file into memory for processing small files.
/// It's more efficient than memory mapping for files under the threshold
/// as it avoids the overhead of memory mapping setup.
fn process_source_file_in_memory(file_path: &PathBuf) -> Result<Vec<(String, usize, OperationType)>> {
    // Read entire file into memory for small files
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| WowGlobalCheckError::file_processing(file_path.clone(), Box::new(e)))?;

    // Pre-allocate result vector with estimated capacity
    let estimated_capacity = content.lines().count() / 10;
    let mut results = Vec::with_capacity(estimated_capacity);

    // Process each line of the source file
    for (line_number, line) in content.lines().enumerate() {
        if let Some(global_name) = extract_global_from_source(line) {
            results.push((global_name, line_number + 1, OperationType::Get));
        }
    }

    Ok(results)
}

/// Enhanced memory-mapped file processing with adaptive strategies
/// 
/// This function implements optimized memory-mapped file processing with:
/// - Adaptive processing strategies based on file size
/// - Enhanced error handling for memory mapping failures
/// - Optimized memory usage patterns
/// - Fallback mechanisms for problematic files
fn process_source_file_fast(file_path: &PathBuf) -> Result<Vec<(String, usize, OperationType)>> {
    // Get file metadata for processing strategy selection
    let metadata = std::fs::metadata(file_path)
        .map_err(|e| WowGlobalCheckError::file_processing(file_path.clone(), Box::new(e)))?;
    
    let file_size = metadata.len();
    
    // Strategy selection based on file size and characteristics
    if file_size == 0 {
        // Empty file - return immediately
        return Ok(Vec::new());
    } else if file_size > 100 * 1024 * 1024 { // > 100MB
        // Very large file - use streaming processing to avoid memory issues
        return process_large_file_streaming(file_path);
    }
    
    // Open file for memory mapping
    let file = File::open(file_path)
        .map_err(|e| WowGlobalCheckError::file_processing(file_path.clone(), Box::new(e)))?;
    
    // Attempt memory mapping with enhanced error handling
    let mmap = match unsafe { Mmap::map(&file) } {
        Ok(mmap) => mmap,
        Err(e) => {
            // Memory mapping failed - fall back to regular file reading
            eprintln!("⚠️  Memory mapping failed for {}, falling back to regular I/O: {}", 
                file_path.display(), e);
            return process_source_file_in_memory(file_path);
        }
    };
    
    // Validate UTF-8 encoding with enhanced error handling
    let content = match std::str::from_utf8(&mmap) {
        Ok(content) => content,
        Err(_e) => {
            // Invalid UTF-8 - try to recover by replacing invalid sequences
            match String::from_utf8_lossy(&mmap) {
                std::borrow::Cow::Borrowed(s) => s, // No invalid sequences found
                std::borrow::Cow::Owned(_) => {
                    // Contains invalid UTF-8 sequences - log warning and continue
                    eprintln!("⚠️  File {} contains invalid UTF-8 sequences, some content may be skipped", 
                        file_path.display());
                    return process_with_encoding_recovery(file_path, &mmap);
                }
            }
        }
    };

    // Optimize processing based on file characteristics
    process_content_optimized(content, file_size)
}

/// Process very large files using streaming to avoid memory exhaustion
/// 
/// This function processes files larger than 100MB using a streaming approach
/// that reads the file in chunks to avoid loading the entire file into memory.
fn process_large_file_streaming(file_path: &PathBuf) -> Result<Vec<(String, usize, OperationType)>> {
    use std::io::{BufRead, BufReader};
    
    let file = File::open(file_path)
        .map_err(|e| WowGlobalCheckError::file_processing(file_path.clone(), Box::new(e)))?;
    
    let reader = BufReader::with_capacity(64 * 1024, file); // 64KB buffer
    let mut results = Vec::new();
    
    for (line_number, line_result) in reader.lines().enumerate() {
        match line_result {
            Ok(line) => {
                if let Some(global_name) = extract_global_from_source(&line) {
                    results.push((global_name, line_number + 1, OperationType::Get));
                }
            }
            Err(e) => {
                eprintln!("⚠️  Error reading line {} from {}: {}", 
                    line_number + 1, file_path.display(), e);
                // Continue processing remaining lines
            }
        }
    }
    
    Ok(results)
}

/// Process file content with encoding recovery for files with invalid UTF-8
/// 
/// This function handles files that contain invalid UTF-8 sequences by
/// attempting to recover as much valid content as possible.
fn process_with_encoding_recovery(_file_path: &Path, mmap: &Mmap) -> Result<Vec<(String, usize, OperationType)>> {
    // Convert with lossy replacement of invalid sequences
    let content = String::from_utf8_lossy(mmap);
    let mut results = Vec::new();
    
    // Process line by line, skipping lines with replacement characters
    for (line_number, line) in content.lines().enumerate() {
        // Skip lines that contain the UTF-8 replacement character
        if line.contains('\u{FFFD}') {
            continue;
        }
        
        if let Some(global_name) = extract_global_from_source(line) {
            results.push((global_name, line_number + 1, OperationType::Get));
        }
    }
    
    Ok(results)
}

/// Optimized content processing based on file characteristics
/// 
/// This function applies different optimization strategies based on file size
/// and content characteristics to maximize processing efficiency.
fn process_content_optimized(content: &str, file_size: u64) -> Result<Vec<(String, usize, OperationType)>> {
    // Estimate result capacity based on file size and content characteristics
    let estimated_capacity = if file_size < 10 * 1024 { // < 10KB
        // Small files: conservative estimate
        content.lines().count() / 20
    } else if file_size < 1024 * 1024 { // < 1MB
        // Medium files: balanced estimate
        content.lines().count() / 15
    } else {
        // Large files: optimistic estimate for better memory allocation
        content.lines().count() / 10
    }.max(16); // Minimum capacity to avoid frequent reallocations
    
    let mut results = Vec::with_capacity(estimated_capacity);

    // Optimize line processing based on file size
    if file_size < 50 * 1024 { // < 50KB - process all lines
        for (line_number, line) in content.lines().enumerate() {
            if let Some(global_name) = extract_global_from_source(line) {
                results.push((global_name, line_number + 1, OperationType::Get));
            }
        }
    } else {
        // Larger files: use iterator optimizations
        results.extend(
            content
                .lines()
                .enumerate()
                .filter_map(|(line_number, line)| {
                    extract_global_from_source(line)
                        .map(|global_name| (global_name, line_number + 1, OperationType::Get))
                })
        );
    }

    Ok(results)
}

// Thread-safe regex for source file processing
// Compiled once and reused across all threads for optimal performance
static SOURCE_GETGLOBAL_REGEX: OnceLock<Regex> = OnceLock::new();

/// Regex pattern for detecting quoted GETGLOBAL calls in source code
/// Matches format: GETGLOBAL "global_name"
/// Example: GETGLOBAL "SomeAddonVariable"
fn get_source_getglobal_regex() -> &'static Regex {
    SOURCE_GETGLOBAL_REGEX.get_or_init(|| {
        Regex::new(r#"GETGLOBAL\s*"([^"]+)""#)
            .expect("Failed to compile source GETGLOBAL regex")
    })
}

/// Extract global variable name from Lua source code line
/// 
/// This function implements a two-stage approach to handle different
/// formats of GETGLOBAL calls in Lua source code:
/// 1. Regex-based extraction for quoted global names (most reliable)
/// 2. String parsing fallback for unquoted or malformed patterns
fn extract_global_from_source(line: &str) -> Option<String> {
    // Stage 1: Try regex pattern for quoted globals (most common and reliable)
    // Pattern: GETGLOBAL "global_name"
    // This handles the standard format used by most Lua code generators
    if let Some(captures) = get_source_getglobal_regex().captures(line) {
        if let Some(global_name) = captures.get(1) {
            return Some(global_name.as_str().to_string());
        }
    }
    
    // Stage 2: Fallback to manual string parsing for edge cases
    // This handles unquoted globals and malformed patterns that regex might miss
    if let Some(start) = line.find("GETGLOBAL") {
        // Extract everything after "GETGLOBAL" (9 characters)
        let after_getglobal = &line[start + 9..];

        // Try to find quoted string within the remainder
        if let Some(quote_start) = after_getglobal.find('"') {
            if let Some(quote_end) = after_getglobal[quote_start + 1..].find('"') {
                // Extract the content between quotes
                return Some(
                    after_getglobal[quote_start + 1..quote_start + 1 + quote_end].to_string(),
                );
            }
        }

        // Fallback: try to extract unquoted global name
        // This handles cases like: GETGLOBAL SomeGlobal
        let trimmed = after_getglobal.trim();
        if let Some(space_pos) = trimmed.find(' ') {
            // Take everything up to the first space
            return Some(trimmed[..space_pos].to_string());
        } else if !trimmed.is_empty() {
            // Take the entire remaining string if no spaces
            return Some(trimmed.to_string());
        }
    }
    
    // No GETGLOBAL pattern found in this line
    None
}