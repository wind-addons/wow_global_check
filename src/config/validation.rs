use std::path::{Path, PathBuf};
use crate::error::{Result, WowGlobalCheckError};
use super::Config;

/// Validate a configuration and normalize paths
/// 
/// This function performs comprehensive validation of a configuration,
/// checking that all paths exist and are accessible, that values are
/// within reasonable ranges, and that all patterns are valid.
/// 
/// # Arguments
/// 
/// * `config` - The configuration to validate
/// 
/// # Returns
/// 
/// `Ok(())` if validation passes, or a detailed error if validation fails
/// 
/// # Validation Checks
/// 
/// - **Directory paths**: Must exist and be readable
/// - **Output paths**: Parent directory must exist and be writable
/// - **Lua executables**: Must exist if Lua root directory is specified
/// - **Concurrency**: Must be reasonable (1-1000)
/// - **Ignore patterns**: Must be valid glob patterns
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::{Config, config::validate_config};
/// 
/// let config = Config::default();
/// validate_config(&config)?;
/// println!("Configuration is valid!");
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn validate_config(config: &Config) -> Result<()> {
    // Validate directory path exists and is accessible
    validate_directory_path(&config.dir_path, "Target")?;

    // Validate output path parent directory exists if output is specified
    if let Some(output_path) = &config.output {
        validate_output_path(output_path)?;
    }

    // Validate Lua root directory if specified
    if let Some(lua_root) = &config.lua_root_dir {
        validate_directory_path(lua_root, "Lua root")?;
        validate_lua_executables(lua_root)?;
    }

    // Validate concurrency is reasonable
    validate_concurrency(config.concurrency.get())?;

    // Validate ignore patterns are not empty strings
    validate_ignore_patterns(&config.ignores)?;

    Ok(())
}

/// Validate that a directory path exists and is accessible
/// 
/// This function checks that a directory path exists, is actually a directory,
/// and can be read by the current process. It provides detailed error messages
/// with suggestions for resolution.
/// 
/// # Arguments
/// 
/// * `path` - The directory path to validate
/// * `field_name` - A descriptive name for the field being validated (for error messages)
/// 
/// # Returns
/// 
/// `Ok(())` if the directory is valid and accessible
/// 
/// # Errors
/// 
/// Returns an error if:
/// - The path doesn't exist
/// - The path exists but is not a directory
/// - The directory cannot be read (permission issues)
pub fn validate_directory_path(path: &Path, field_name: &str) -> Result<()> {
    if !path.exists() {
        return Err(WowGlobalCheckError::Config {
            message: format!(
                "{} directory '{}' does not exist. Please ensure the path is correct.",
                field_name,
                path.display()
            ),
        });
    }

    if !path.is_dir() {
        return Err(WowGlobalCheckError::Config {
            message: format!(
                "{} path '{}' is not a directory. Please provide a valid directory path.",
                field_name,
                path.display()
            ),
        });
    }

    // Check if directory is readable
    match std::fs::read_dir(path) {
        Ok(_) => Ok(()),
        Err(e) => Err(WowGlobalCheckError::Config {
            message: format!(
                "{} directory '{}' is not accessible: {}. Please check permissions.",
                field_name,
                path.display(),
                e
            ),
        }),
    }
}

/// Validate that a file path's parent directory exists
pub fn validate_output_path(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.exists() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Output directory '{}' does not exist. Please create the directory first or choose a different output path.",
                    parent.display()
                ),
            });
        }
        
        // Check if parent directory is writable by trying to create a temporary file
        let temp_file = parent.join(".wow_global_check_write_test");
        match std::fs::write(&temp_file, b"test") {
            Ok(_) => {
                let _ = std::fs::remove_file(&temp_file); // Clean up
                Ok(())
            }
            Err(e) => Err(WowGlobalCheckError::Config {
                message: format!(
                    "Output directory '{}' is not writable: {}. Please check permissions.",
                    parent.display(),
                    e
                ),
            }),
        }
    } else {
        Ok(()) // No parent directory to validate
    }
}

/// Validate concurrency value is within reasonable bounds
pub fn validate_concurrency(concurrency: usize) -> Result<()> {
    if concurrency == 0 {
        return Err(WowGlobalCheckError::Config {
            message: "Concurrency must be greater than 0. Please provide a positive integer.".to_string(),
        });
    }
    
    if concurrency > 1000 {
        return Err(WowGlobalCheckError::Config {
            message: format!(
                "Concurrency value {} is too high (maximum: 1000). High concurrency may cause system instability.",
                concurrency
            ),
        });
    }
    
    // Warn if concurrency is higher than CPU count
    if let Ok(cpu_count) = std::thread::available_parallelism() {
        let cpu_count = cpu_count.get();
        if concurrency > cpu_count * 4 {
            println!(
                "⚠️  Warning: Concurrency {} is much higher than CPU count ({}). Consider using a lower value for better performance.",
                concurrency, cpu_count
            );
        }
    }
    
    Ok(())
}

/// Validate Lua executables exist in the specified directory
fn validate_lua_executables(lua_root: &Path) -> Result<()> {
    // Check for Lua executables on Windows
    #[cfg(windows)]
    {
        let lua_exe = lua_root.join("lua.exe");
        let luac_exe = lua_root.join("luac.exe");

        if !lua_exe.exists() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Lua executable not found at '{}'. Please ensure Lua is properly installed.",
                    lua_exe.display()
                ),
            });
        }

        if !luac_exe.exists() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Luac executable not found at '{}'. Please ensure Lua is properly installed.",
                    luac_exe.display()
                ),
            });
        }
    }

    // Check for Lua executables on Unix-like systems
    #[cfg(not(windows))]
    {
        let lua_exe = lua_root.join("lua");
        let luac_exe = lua_root.join("luac");

        if !lua_exe.exists() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Lua executable not found at '{}'. Please ensure Lua is properly installed.",
                    lua_exe.display()
                ),
            });
        }

        if !luac_exe.exists() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Luac executable not found at '{}'. Please ensure Lua is properly installed.",
                    luac_exe.display()
                ),
            });
        }
    }

    Ok(())
}

/// Validate ignore patterns are not empty strings
fn validate_ignore_patterns(ignores: &[String]) -> Result<()> {
    for (index, pattern) in ignores.iter().enumerate() {
        if pattern.trim().is_empty() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Ignore pattern at index {} is empty. Please provide valid glob patterns.",
                    index
                ),
            });
        }
        
        // Try to compile the pattern to ensure it's valid
        if let Err(e) = globset::Glob::new(pattern) {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Invalid ignore pattern '{}' at index {}: {}. Please provide a valid glob pattern.",
                    pattern, index, e
                ),
            });
        }
    }
    
    Ok(())
}

/// Normalize a path for cross-platform compatibility
/// 
/// This function converts relative paths to absolute paths and resolves
/// `.` and `..` components. It ensures consistent path handling across
/// different operating systems.
/// 
/// # Arguments
/// 
/// * `path` - The path to normalize
/// 
/// # Returns
/// 
/// A normalized `PathBuf` with resolved components
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::config::validation::normalize_path;
/// use std::path::Path;
/// 
/// let path = Path::new("./some/../path");
/// let normalized = normalize_path(path);
/// // Result will be an absolute path with resolved components
/// ```
pub fn normalize_path(path: &Path) -> PathBuf {
    // Stage 1: Convert relative paths to absolute paths
    // This ensures all paths have a consistent base for comparison and validation
    let path = if path.is_relative() {
        // Get current working directory, with fallback to "." if unavailable
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    } else {
        // Absolute paths can be used as-is
        path.to_path_buf()
    };
    
    // Stage 2: Normalize path components and resolve . and .. references
    // This creates a canonical path without redundant or relative components
    let mut components = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                // ".." component: go up one directory level
                // Only pop if we have components to remove (prevents going above root)
                if !components.is_empty() {
                    components.pop();
                }
                // Note: We ignore ".." at the root level to prevent invalid paths
            }
            std::path::Component::CurDir => {
                // "." component: current directory reference
                // Skip these as they don't change the path meaning
            }
            _ => {
                // Normal path components (root, prefix, normal directories/files)
                // Keep all other components as they represent actual path elements
                components.push(component);
            }
        }
    }
    
    // Stage 3: Reconstruct the normalized path from components
    // This creates a clean path without redundant elements
    components.iter().collect()
}



#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroUsize;
    use tempfile::TempDir;

    #[test]
    fn test_validate_valid_config() {
        let temp_dir = TempDir::new().unwrap();
        let config = Config {
            dir_path: temp_dir.path().to_path_buf(),
            output: None,
            lua_root_dir: None,
            concurrency: NonZeroUsize::new(10).unwrap(),
            ignores: vec!["*.tmp".to_string()],
        };

        assert!(validate_config(&config).is_ok());
    }

    #[test]
    fn test_validate_nonexistent_directory() {
        let config = Config {
            dir_path: "/nonexistent/path".into(),
            output: None,
            lua_root_dir: None,
            concurrency: NonZeroUsize::new(10).unwrap(),
            ignores: vec![],
        };

        assert!(validate_config(&config).is_err());
    }

    #[test]
    fn test_validate_high_concurrency() {
        let temp_dir = TempDir::new().unwrap();
        let config = Config {
            dir_path: temp_dir.path().to_path_buf(),
            output: None,
            lua_root_dir: None,
            concurrency: NonZeroUsize::new(2000).unwrap(),
            ignores: vec![],
        };

        assert!(validate_config(&config).is_err());
    }

    #[test]
    fn test_validate_empty_ignore_pattern() {
        let temp_dir = TempDir::new().unwrap();
        let config = Config {
            dir_path: temp_dir.path().to_path_buf(),
            output: None,
            lua_root_dir: None,
            concurrency: NonZeroUsize::new(10).unwrap(),
            ignores: vec!["".to_string(), "*.tmp".to_string()],
        };

        assert!(validate_config(&config).is_err());
    }
}