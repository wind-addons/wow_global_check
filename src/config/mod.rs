use std::num::NonZeroUsize;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use crate::error::{Result, WowGlobalCheckError};

pub use loader::{load_config, load_config_with_quiet};
pub use validation::validate_config;

mod loader;
mod validation;

/// Configuration file format for YAML deserialization
/// 
/// This struct represents the structure of the YAML configuration file
/// that users can create to customize the behavior of the tool. All fields
/// are optional, allowing users to specify only the settings they want to override.
/// 
/// # YAML Format
/// 
/// ```yaml
/// # Directory to analyze (default: current directory)
/// dir: "./my-addon"
/// 
/// # Output file path (default: console output)
/// output: "results.txt"
/// 
/// # Lua installation directory for runtime analysis (optional)
/// lua_root_dir: "/usr/local/bin"
/// 
/// # Number of parallel processing threads (default: 10)
/// concurrency: 8
/// 
/// # File patterns to ignore (default: empty)
/// ignores:
///   - "Libraries/**"
///   - "*.backup"
///   - "test_*.lua"
/// ```
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::config::ConfigFile;
/// 
/// let yaml_content = r#"
/// dir: "./addon"
/// concurrency: 4
/// ignores:
///   - "*.tmp"
/// "#;
/// 
/// let config_file: ConfigFile = serde_yaml::from_str(yaml_content).unwrap();
/// assert_eq!(config_file.dir, Some("./addon".to_string()));
/// assert_eq!(config_file.concurrency, Some(4));
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigFile {
    #[serde(rename = "dir")]
    pub dir: Option<String>,
    pub output: Option<String>,
    pub lua_root_dir: Option<String>,
    pub concurrency: Option<usize>,
    pub ignores: Option<Vec<String>>,
}

/// Runtime configuration with validated and normalized values
/// 
/// This struct represents the validated, runtime configuration used throughout
/// the application. Unlike `ConfigFile`, all paths are normalized and validated,
/// and all values have been checked for correctness.
/// 
/// # Key Features
/// 
/// - **Path Normalization**: All paths are converted to absolute paths and normalized
/// - **Validation**: All values are validated for correctness and accessibility
/// - **Type Safety**: Uses `NonZeroUsize` for concurrency to prevent zero-thread configuration
/// - **Cross-Platform**: Handles path separators and formats correctly on all platforms
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::Config;
/// use std::path::PathBuf;
/// 
/// // Create default configuration
/// let config = Config::default();
/// assert_eq!(config.dir_path, PathBuf::from("."));
/// assert_eq!(config.concurrency_usize(), 10);
/// 
/// // Access paths as strings for backward compatibility
/// println!("Analyzing directory: {}", config.dir_path_str());
/// ```
#[derive(Debug, Clone)]
pub struct Config {
    pub dir_path: PathBuf,
    pub output: Option<PathBuf>,
    pub lua_root_dir: Option<PathBuf>,
    pub concurrency: NonZeroUsize,
    pub ignores: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dir_path: PathBuf::from("."),
            output: None,
            lua_root_dir: None,
            concurrency: NonZeroUsize::new(10).unwrap(),
            ignores: Vec::new(),
        }
    }
}

impl Config {
    /// Create a new Config from a ConfigFile with validation
    /// 
    /// This method converts a `ConfigFile` (loaded from YAML) into a validated
    /// `Config` struct. It performs path normalization, validation, and applies
    /// default values for any missing fields.
    /// 
    /// # Arguments
    /// 
    /// * `config_file` - The configuration loaded from a YAML file
    /// 
    /// # Returns
    /// 
    /// A validated `Config` struct ready for use, or an error if validation fails.
    /// 
    /// # Errors
    /// 
    /// Returns an error if:
    /// - Directory paths don't exist or aren't accessible
    /// - Concurrency is set to zero
    /// - Lua root directory is specified but doesn't contain Lua executables
    /// - Ignore patterns contain invalid glob syntax
    /// 
    /// # Examples
    /// 
    /// ```rust,no_run
    /// use wow_global_check::{Config, config::ConfigFile};
    /// 
    /// let config_file = ConfigFile {
    ///     dir: Some("./my-addon".to_string()),
    ///     concurrency: Some(8),
    ///     ..Default::default()
    /// };
    /// 
    /// let config = Config::from_config_file(config_file)?;
    /// assert_eq!(config.concurrency_usize(), 8);
    /// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
    /// ```
    pub fn from_config_file(config_file: ConfigFile) -> Result<Self> {
        let mut config = Config::default();
        
        if let Some(dir) = config_file.dir {
            config.dir_path = validation::normalize_path(&PathBuf::from(dir));
        }
        
        if let Some(output) = config_file.output {
            if !output.is_empty() {
                config.output = Some(validation::normalize_path(&PathBuf::from(output)));
            }
        }
        
        if let Some(lua_root_dir) = config_file.lua_root_dir {
            if !lua_root_dir.is_empty() {
                config.lua_root_dir = Some(validation::normalize_path(&PathBuf::from(lua_root_dir)));
            }
        }
        
        if let Some(concurrency) = config_file.concurrency {
            config.concurrency = NonZeroUsize::new(concurrency)
                .ok_or_else(|| WowGlobalCheckError::Config {
                    message: "Concurrency must be greater than 0".to_string(),
                })?;
        }
        
        if let Some(ignores) = config_file.ignores {
            config.ignores = ignores;
        }
        
        validation::validate_config(&config)?;
        Ok(config)
    }
    
    /// Merge CLI overrides into the configuration
    /// 
    /// This method allows command-line arguments to override configuration file
    /// settings. CLI arguments take precedence over file-based configuration.
    /// 
    /// # Arguments
    /// 
    /// * `cli_dir` - Optional directory override from command line
    /// * `cli_output` - Optional output file override from command line
    /// 
    /// # Returns
    /// 
    /// A new `Config` with CLI overrides applied
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::Config;
    /// 
    /// let config = Config::default()
    ///     .merge_cli_overrides(
    ///         Some("./different-addon".to_string()),
    ///         Some("cli-output.txt".to_string())
    ///     );
    /// 
    /// assert_eq!(config.dir_path_str(), "./different-addon");
    /// assert!(config.output_str().is_some());
    /// ```
    pub fn merge_cli_overrides(mut self, cli_dir: Option<String>, cli_output: Option<String>) -> Self {
        if let Some(dir) = cli_dir {
            self.dir_path = validation::normalize_path(&PathBuf::from(dir));
        }
        
        if let Some(output) = cli_output {
            self.output = Some(validation::normalize_path(&PathBuf::from(output)));
        }
        
        self
    }
    
    /// Get the directory path as a string for backward compatibility
    /// 
    /// Returns the target directory path as a string slice. This method
    /// provides backward compatibility with code that expects string paths.
    /// 
    /// # Returns
    /// 
    /// The directory path as a string, or "." if the path cannot be converted to UTF-8
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::Config;
    /// 
    /// let config = Config::default();
    /// println!("Analyzing: {}", config.dir_path_str());
    /// ```
    pub fn dir_path_str(&self) -> &str {
        self.dir_path.to_str().unwrap_or(".")
    }
    
    /// Get the output path as a string if set
    /// 
    /// Returns the output file path as a string slice if an output file
    /// has been configured. Returns `None` if output should go to console.
    /// 
    /// # Returns
    /// 
    /// The output file path as a string, or `None` if not configured
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::Config;
    /// 
    /// let config = Config::default();
    /// match config.output_str() {
    ///     Some(path) => println!("Output file: {}", path),
    ///     None => println!("Output to console"),
    /// }
    /// ```
    pub fn output_str(&self) -> Option<&str> {
        self.output.as_ref().and_then(|p| p.to_str())
    }
    
    /// Get the Lua root directory path as a string if set
    /// 
    /// Returns the Lua installation directory path as a string slice if
    /// Lua runtime analysis has been configured. Returns `None` if only
    /// source code analysis should be used.
    /// 
    /// # Returns
    /// 
    /// The Lua root directory path as a string, or `None` if not configured
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::Config;
    /// 
    /// let config = Config::default();
    /// match config.lua_root_dir_str() {
    ///     Some(path) => println!("Using Lua at: {}", path),
    ///     None => println!("Using source code analysis only"),
    /// }
    /// ```
    pub fn lua_root_dir_str(&self) -> Option<&str> {
        self.lua_root_dir.as_ref().and_then(|p| p.to_str())
    }
    
    /// Get concurrency as usize for backward compatibility
    /// 
    /// Returns the number of parallel processing threads as a `usize`.
    /// This method provides backward compatibility with code that expects
    /// a plain `usize` value.
    /// 
    /// # Returns
    /// 
    /// The number of parallel threads to use for processing
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::Config;
    /// 
    /// let config = Config::default();
    /// println!("Using {} threads", config.concurrency_usize());
    /// ```
    pub fn concurrency_usize(&self) -> usize {
        self.concurrency.get()
    }
    
    /// Validate the configuration
    /// 
    /// Performs comprehensive validation of all configuration values,
    /// checking that paths exist and are accessible, values are within
    /// reasonable ranges, and patterns are valid.
    /// 
    /// # Returns
    /// 
    /// `Ok(())` if validation passes, or a detailed error if validation fails
    /// 
    /// # Examples
    /// 
    /// ```rust,no_run
    /// use wow_global_check::Config;
    /// 
    /// let config = Config::default();
    /// config.validate()?;
    /// println!("Configuration is valid!");
    /// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
    /// ```
    pub fn validate(&self) -> Result<()> {
        validation::validate_config(self)
    }
}