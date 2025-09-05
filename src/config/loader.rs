use std::fs;
use std::path::Path;
use crate::error::{Result, WowGlobalCheckError};
use super::{Config, ConfigFile};

/// Load configuration from a YAML file path
/// 
/// This function attempts to load and parse a YAML configuration file.
/// If the file doesn't exist, it returns a default configuration without
/// error. If the file exists but cannot be parsed, it returns an error
/// with helpful context.
/// 
/// The function also prints informative messages about the loaded configuration
/// to help users understand what settings are being used.
/// 
/// # Arguments
/// 
/// * `path` - Path to the YAML configuration file
/// 
/// # Returns
/// 
/// A validated `Config` struct, or an error if the file exists but cannot be parsed
/// 
/// # Errors
/// 
/// Returns an error if:
/// - The file exists but cannot be read (permission issues)
/// - The file contains invalid YAML syntax
/// - The configuration values fail validation
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::config::load_config;
/// 
/// // Load from default config file
/// let config = load_config("config.yaml")?;
/// 
/// // Load from custom path
/// let config = load_config("/path/to/my-config.yaml")?;
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn load_config<P: AsRef<Path>>(path: P) -> Result<Config> {
    load_config_with_quiet(path, false)
}

/// Load configuration from a YAML file with optional quiet mode
/// 
/// This function loads configuration from a YAML file and merges it with
/// default values. If the file doesn't exist, it returns the default
/// configuration. In quiet mode, it suppresses the "not found" message.
/// 
/// # Arguments
/// 
/// * `path` - Path to the configuration file
/// * `quiet` - Whether to suppress informational messages
/// 
/// # Returns
/// 
/// A `Config` struct with the loaded configuration, or an error if
/// the file exists but cannot be parsed.
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::config::load_config_with_quiet;
/// 
/// // Load with messages
/// let config = load_config_with_quiet("config.yaml", false)?;
/// 
/// // Load quietly (for JSON mode)
/// let config = load_config_with_quiet("config.yaml", true)?;
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn load_config_with_quiet<P: AsRef<Path>>(path: P, quiet: bool) -> Result<Config> {
    let path = path.as_ref();
    
    if !path.exists() {
        if !quiet {
            println!("⚙️  Config file '{}' not found, using defaults", path.display());
        }
        return Ok(Config::default());
    }

    let content = fs::read_to_string(path)
        .map_err(|e| WowGlobalCheckError::FileProcessing {
            path: path.to_path_buf(),
            source: Box::new(e),
        })?;

    let config_file: ConfigFile = serde_yaml::from_str(&content)
        .map_err(|e| WowGlobalCheckError::Config {
            message: format!("Failed to parse config file '{}': {}", path.display(), e),
        })?;

    let config = Config::from_config_file(config_file)?;

    println!("📋 Loaded config from: {}", path.display());
    println!("📁 Directory: {}", config.dir_path.display());
    
    if let Some(output) = &config.output {
        println!("📄 Output: {}", output.display());
    }
    
    if let Some(lua_root) = &config.lua_root_dir {
        println!("🚀 Lua root: {}", lua_root.display());
    }
    
    println!("🧵 Concurrency: {}", config.concurrency);
    
    if !config.ignores.is_empty() {
        println!("🚫 Ignore patterns: {}", config.ignores.len());
    }

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_load_nonexistent_config() {
        let result = load_config("nonexistent.yaml");
        assert!(result.is_ok());
        let config = result.unwrap();
        assert_eq!(config.dir_path, Path::new("."));
    }

    #[test]
    fn test_load_valid_config() {
        use tempfile::TempDir;
        
        let temp_dir = TempDir::new().unwrap();
        let temp_dir_path = temp_dir.path().to_string_lossy().to_string();
        
        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "dir: {}", temp_dir_path).unwrap();
        writeln!(temp_file, "concurrency: 5").unwrap();
        writeln!(temp_file, "ignores:").unwrap();
        writeln!(temp_file, "  - '*.tmp'").unwrap();

        let result = load_config(temp_file.path());
        assert!(result.is_ok());
        let config = result.unwrap();
        // The path will be normalized, so we need to compare the normalized version
        assert_eq!(config.concurrency.get(), 5);
        assert_eq!(config.ignores, vec!["*.tmp"]);
        // Check that the directory path exists (it should since we created a temp dir)
        assert!(config.dir_path.exists());
    }

    #[test]
    fn test_load_invalid_yaml() {
        let mut temp_file = NamedTempFile::new().unwrap();
        writeln!(temp_file, "invalid: yaml: content:").unwrap();

        let result = load_config(temp_file.path());
        assert!(result.is_err());
    }
}