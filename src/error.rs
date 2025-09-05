use std::path::PathBuf;
use thiserror::Error;

/// Comprehensive error types for the WoW Global Check tool
/// 
/// This enum provides detailed error information with user-friendly messages
/// and actionable suggestions for resolution. Each error variant includes
/// contextual information to help users understand what went wrong and how
/// to fix it.
/// 
/// All error messages follow a consistent format:
/// - ❌ Error description with context
/// - 💡 Helpful suggestion for resolution
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::{WowGlobalCheckError, Result};
/// use std::path::PathBuf;
/// 
/// // Create a configuration error
/// let error = WowGlobalCheckError::config("Invalid directory path");
/// println!("{}", error);
/// 
/// // Create a file processing error with context
/// let error = WowGlobalCheckError::file_processing(
///     PathBuf::from("addon.lua"),
///     std::io::Error::new(std::io::ErrorKind::NotFound, "File not found")
/// );
/// println!("{}", error);
/// ```
#[derive(Debug, Error)]
pub enum WowGlobalCheckError {
    /// Configuration-related errors
    #[error("❌ Configuration Error: {message}\n💡 Check your config.yaml file and ensure all paths are valid.")]
    Config { message: String },

    /// File processing errors with context
    #[error("❌ File Processing Error: {path}: {source}\n💡 Check file permissions and ensure the file is a valid Lua file.")]
    FileProcessing {
        path: PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    /// Lua runtime execution errors
    #[error("❌ Lua Runtime Error: {message}\n💡 Ensure Lua executables are properly installed and accessible.")]
    LuaRuntime { message: String },

    /// Path validation errors
    #[error("❌ Path Error: {path} - {message}\n💡 Verify the path exists and is accessible.")]
    Path { path: PathBuf, message: String },

    /// Regex compilation errors
    #[error("❌ Regex Error: {pattern} - {message}\n💡 Check the regex pattern syntax.")]
    Regex { pattern: String, message: String },

    /// Validation errors for user input
    #[error("❌ Validation Error: {field} - {message}\n💡 {suggestion}")]
    Validation {
        field: String,
        message: String,
        suggestion: String,
    },

    /// IO errors with additional context
    #[error("❌ IO Error: {0}\n💡 Check file permissions and disk space.")]
    Io(#[from] std::io::Error),

    /// YAML parsing errors
    #[error("❌ Configuration Parse Error: {0}\n💡 Check YAML syntax in your config file.")]
    Yaml(#[from] serde_yaml::Error),

    /// Walkdir errors for file traversal
    #[error("❌ Directory Traversal Error: {0}\n💡 Check directory permissions and structure.")]
    WalkDir(#[from] walkdir::Error),

    /// Globset errors for pattern matching
    #[error("❌ Pattern Matching Error: {0}\n💡 Check ignore pattern syntax.")]
    GlobSet(#[from] globset::Error),

    /// UTF-8 conversion errors
    #[error("❌ Text Encoding Error: {0}\n💡 Ensure files are valid UTF-8 encoded.")]
    Utf8(#[from] std::str::Utf8Error),

    /// Progress bar template errors
    #[error("❌ Progress Display Error: {0}\n💡 This is likely an internal error.")]
    ProgressTemplate(#[from] indicatif::style::TemplateError),

    /// JSON serialization errors
    #[error("❌ JSON Serialization Error: {message}\n💡 This is likely an internal error with data formatting.")]
    JsonSerialization { message: String },

    /// Anyhow errors for backward compatibility
    #[error("❌ Error: {0}")]
    Anyhow(#[from] anyhow::Error),
}

impl WowGlobalCheckError {
    /// Create a configuration error with a custom message
    /// 
    /// This is a convenience constructor for configuration-related errors.
    /// The error will include helpful suggestions about checking the config file.
    /// 
    /// # Arguments
    /// 
    /// * `message` - A descriptive error message
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::WowGlobalCheckError;
    /// 
    /// let error = WowGlobalCheckError::config("Directory does not exist");
    /// assert!(error.to_string().contains("Configuration Error"));
    /// ```
    pub fn config<S: Into<String>>(message: S) -> Self {
        Self::Config {
            message: message.into(),
        }
    }

    /// Create a file processing error with path and source error
    /// 
    /// This constructor creates an error that includes both the file path that
    /// caused the issue and the underlying error. This provides complete context
    /// for debugging file-related problems.
    /// 
    /// # Arguments
    /// 
    /// * `path` - The file path that caused the error
    /// * `source` - The underlying error that occurred
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::WowGlobalCheckError;
    /// use std::path::PathBuf;
    /// 
    /// let io_error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Access denied");
    /// let error = WowGlobalCheckError::file_processing(
    ///     PathBuf::from("/protected/file.lua"),
    ///     io_error
    /// );
    /// assert!(error.to_string().contains("File Processing Error"));
    /// ```
    pub fn file_processing<P: Into<PathBuf>, E: std::error::Error + Send + Sync + 'static>(
        path: P,
        source: E,
    ) -> Self {
        Self::FileProcessing {
            path: path.into(),
            source: Box::new(source),
        }
    }

    /// Create a Lua runtime error with a custom message
    pub fn lua_runtime<S: Into<String>>(message: S) -> Self {
        Self::LuaRuntime {
            message: message.into(),
        }
    }

    /// Create a path error with path and message
    pub fn path<P: Into<PathBuf>, S: Into<String>>(path: P, message: S) -> Self {
        Self::Path {
            path: path.into(),
            message: message.into(),
        }
    }

    /// Create a regex error with pattern and message
    pub fn regex<S1: Into<String>, S2: Into<String>>(pattern: S1, message: S2) -> Self {
        Self::Regex {
            pattern: pattern.into(),
            message: message.into(),
        }
    }

    /// Create a validation error with field, message, and suggestion
    pub fn validation<S1: Into<String>, S2: Into<String>, S3: Into<String>>(
        field: S1,
        message: S2,
        suggestion: S3,
    ) -> Self {
        Self::Validation {
            field: field.into(),
            message: message.into(),
            suggestion: suggestion.into(),
        }
    }
}

/// Result type alias for convenience throughout the library
/// 
/// This type alias simplifies function signatures by providing a default
/// error type. All public functions in this library return this Result type.
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::Result;
/// 
/// fn example_function() -> Result<String> {
///     Ok("Success".to_string())
/// }
/// ```
pub type Result<T> = std::result::Result<T, WowGlobalCheckError>;

/// Extension trait for converting anyhow::Error to WowGlobalCheckError
/// 
/// This trait provides convenient methods for converting anyhow errors
/// into our custom error types with additional context. This is particularly
/// useful when working with external libraries that return anyhow::Error.
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{AnyhowExt, Result};
/// use std::path::PathBuf;
/// 
/// fn process_file(path: &PathBuf) -> Result<String> {
///     // Some operation that returns anyhow::Result
///     let result: anyhow::Result<String> = Ok("content".to_string());
///     
///     // Convert to our error type with context
///     result.with_file_context(path)
/// }
/// ```
pub trait AnyhowExt<T> {
    /// Convert anyhow::Error to a configuration error with additional context
    /// 
    /// # Arguments
    /// 
    /// * `message` - Additional context message to prepend to the error
    fn with_config_context<S: Into<String>>(self, message: S) -> Result<T>;
    
    /// Convert anyhow::Error to a file processing error with file path context
    /// 
    /// # Arguments
    /// 
    /// * `path` - The file path that was being processed when the error occurred
    fn with_file_context<P: Into<PathBuf>>(self, path: P) -> Result<T>;
    
    /// Convert anyhow::Error to a Lua runtime error with additional context
    /// 
    /// # Arguments
    /// 
    /// * `message` - Additional context message to prepend to the error
    fn with_lua_context<S: Into<String>>(self, message: S) -> Result<T>;
}

impl<T> AnyhowExt<T> for anyhow::Result<T> {
    fn with_config_context<S: Into<String>>(self, message: S) -> Result<T> {
        self.map_err(|e| WowGlobalCheckError::config(format!("{}: {}", message.into(), e)))
    }
    
    fn with_file_context<P: Into<PathBuf>>(self, path: P) -> Result<T> {
        self.map_err(|e| {
            // Convert anyhow::Error to a boxed error that implements std::error::Error
            let boxed_error: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::other(
                e.to_string(),
            ));
            WowGlobalCheckError::FileProcessing {
                path: path.into(),
                source: boxed_error,
            }
        })
    }
    
    fn with_lua_context<S: Into<String>>(self, message: S) -> Result<T> {
        self.map_err(|e| WowGlobalCheckError::lua_runtime(format!("{}: {}", message.into(), e)))
    }
}