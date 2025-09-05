use crate::error::{Result, WowGlobalCheckError};
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Find all Lua files in the specified directory, respecting ignore patterns
/// 
/// This function recursively searches for `.lua` files in the specified directory,
/// applying ignore patterns from both the configuration and `.gcignore` files.
/// It handles cross-platform path differences and provides efficient filtering.
/// 
/// # Arguments
/// 
/// * `dir_path` - The root directory to search for Lua files
/// * `config_ignores` - Ignore patterns from the configuration
/// 
/// # Returns
/// 
/// A vector of `PathBuf` containing all discovered Lua files that don't match ignore patterns
/// 
/// # Ignore Pattern Sources
/// 
/// 1. **Configuration patterns**: Specified in the config file or CLI
/// 2. **`.gcignore` files**: Git-style ignore files in the target directory
/// 
/// # Pattern Format
/// 
/// Ignore patterns support standard glob syntax:
/// - `*.backup` - Ignore all backup files
/// - `Libraries/**` - Ignore entire Libraries directory
/// - `test_*.lua` - Ignore test files
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::find_lua_files;
/// 
/// let files = find_lua_files("./my-addon", &["*.backup".to_string()])?;
/// println!("Found {} Lua files", files.len());
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn find_lua_files(dir_path: &str, config_ignores: &[String]) -> Result<Vec<PathBuf>> {
    let base_dir = Path::new(dir_path);
    let ignore_manager = IgnoreManager::new(base_dir, config_ignores)?;

    let mut files = Vec::new();
    for entry in WalkDir::new(dir_path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !ignore_manager.should_ignore(e.path(), base_dir))
    {
        let entry = entry.map_err(|e| WowGlobalCheckError::file_processing(
            PathBuf::from(dir_path),
            Box::new(e)
        ))?;
        let path = entry.path();

        if entry.file_type().is_file() {
            if let Some(extension) = path.extension() {
                if extension.to_string_lossy().to_lowercase() == "lua" {
                    files.push(path.to_path_buf());
                }
            }
        }
    }

    Ok(files)
}

/// Manages ignore patterns from configuration and .gcignore files
struct IgnoreManager {
    globset: GlobSet,
}

impl IgnoreManager {
    fn new<P: AsRef<Path>>(base_dir: P, config_ignores: &[String]) -> Result<Self> {
        let mut builder = GlobSetBuilder::new();

        // Add config patterns
        for pattern in config_ignores {
            if let Ok(glob) = Glob::new(pattern) {
                builder.add(glob);
            }
        }

        // Load .gcignore file if it exists
        let gcignore_path = base_dir.as_ref().join(".gcignore");
        if gcignore_path.exists() {
            let content = fs::read_to_string(&gcignore_path)
                .map_err(|e| WowGlobalCheckError::file_processing(
                    gcignore_path.clone(),
                    Box::new(e)
                ))?;
            let gcignore_patterns = parse_gcignore_content(&content);

            for pattern in gcignore_patterns {
                if let Ok(glob) = Glob::new(&pattern) {
                    builder.add(glob);
                }
            }
        }

        let globset = builder.build()
            .map_err(|e| WowGlobalCheckError::config(format!("Failed to build ignore patterns: {}", e)))?;
        Ok(Self { globset })
    }

    /// Check if a path should be ignored based on the configured patterns
    /// 
    /// This method implements the core ignore logic:
    /// 1. Converts paths to relative Unix-style format for consistent matching
    /// 2. Tests the path against all compiled glob patterns
    /// 3. Returns true if any pattern matches (path should be ignored)
    fn should_ignore<P: AsRef<Path>>(&self, path: P, base_dir: P) -> bool {
        let path = path.as_ref();
        let base_dir = base_dir.as_ref();

        // Convert path to relative Unix-style format for pattern matching
        // This ensures consistent behavior across different platforms
        let unix_path = if path.is_absolute() {
            // For absolute paths, try to make them relative to base_dir
            if let Ok(relative) = path.strip_prefix(base_dir) {
                to_unix_style(relative)
            } else {
                // If path is not under base_dir, use the full path
                to_unix_style(path)
            }
        } else {
            // Relative paths can be used directly
            to_unix_style(path)
        };

        // Test the normalized path against all compiled glob patterns
        // Returns true if any pattern matches (indicating the path should be ignored)
        self.globset.is_match(&unix_path)
    }
}

/// Parse .gcignore file content into normalized ignore patterns
/// 
/// This function processes .gcignore files similar to .gitignore:
/// - Strips whitespace and empty lines
/// - Ignores comment lines starting with '#'
/// - Normalizes patterns for cross-platform compatibility
fn parse_gcignore_content(content: &str) -> Vec<String> {
    content
        .lines()                                                    // Split into individual lines
        .map(|line| line.trim())                                   // Remove leading/trailing whitespace
        .filter(|line| !line.is_empty() && !line.starts_with('#')) // Skip empty lines and comments
        .map(normalize_ignore_pattern)                // Normalize each pattern
        .collect()
}

/// Normalize ignore patterns for consistent glob matching
/// 
/// This function handles different pattern formats and converts them
/// to a standardized format that works reliably across platforms:
/// - Converts backslashes to forward slashes (Windows compatibility)
/// - Adds ** suffix to directory patterns ending with /
/// - Adds **/ prefix to filename-only patterns
fn normalize_ignore_pattern(pattern: &str) -> String {
    // Convert Windows-style backslashes to Unix-style forward slashes
    // This ensures patterns work consistently across platforms
    let pattern = pattern.trim().replace('\\', "/");

    if pattern.ends_with('/') {
        // Directory pattern: "dir/" becomes "dir/**"
        // This matches the directory and all its contents recursively
        format!("{}**", pattern)
    } else if pattern.contains('/') {
        // Path pattern: already contains path separators, use as-is
        // Examples: "src/test.lua", "*/backup"
        pattern
    } else {
        // Filename pattern: "*.lua" becomes "**/*.lua"
        // This matches the pattern in any directory at any depth
        format!("**/{}", pattern)
    }
}

/// Convert path to Unix-style string for consistent pattern matching
/// 
/// This function ensures that all paths use forward slashes for
/// pattern matching, regardless of the platform's native path separator.
/// This is necessary because glob patterns use Unix-style paths.
fn to_unix_style<P: AsRef<Path>>(path: P) -> String {
    path.as_ref().to_string_lossy().replace('\\', "/")
}

/// Create a sample .gcignore file in the specified directory
/// 
/// This function creates a sample `.gcignore` file with common ignore patterns
/// for World of Warcraft addons. The file includes patterns for libraries,
/// locales, test files, and temporary files.
/// 
/// If a `.gcignore` file already exists, this function will not overwrite it
/// and will inform the user that it already exists.
/// 
/// # Arguments
/// 
/// * `dir_path` - The directory where the `.gcignore` file should be created
/// 
/// # Returns
/// 
/// `Ok(())` if the file was created successfully or already exists
/// 
/// # Sample Content
/// 
/// The generated file includes patterns for:
/// - Common library directories (`Libraries/`, `Libs/`)
/// - Localization directories (`locales/`, `Locales/`)
/// - Test files (`*_test.lua`, `test_*.lua`)
/// - Backup and temporary files (`*.backup`, `*.tmp`)
/// - IDE configuration directories (`.vscode/`, `.idea/`)
/// 
/// # Examples
/// 
/// ```rust,no_run
/// use wow_global_check::create_sample_gcignore_file;
/// 
/// create_sample_gcignore_file("./my-addon")?;
/// println!("Created sample .gcignore file");
/// # Ok::<(), wow_global_check::WowGlobalCheckError>(())
/// ```
pub fn create_sample_gcignore_file<P: AsRef<Path>>(dir_path: P) -> Result<()> {
    let gcignore_path = dir_path.as_ref().join(".gcignore");

    if gcignore_path.exists() {
        println!("📄 .gcignore already exists at: {}", gcignore_path.display());
        return Ok(());
    }

    let sample_content = r#"# WoW Global Check - Ignore Patterns
# Ignore common library directories
Libraries/
Libs/
lib/

# Ignore common addon directories
locales/
Locales/

# Ignore test files
*_test.lua
*Test.lua
test_*.lua

# Ignore backup and temporary files
*.backup
*.tmp
*.bak
*~

# Ignore IDE files
.vscode/
.idea/
*.sublime-*
.kiro/
.claude/
"#;

    fs::write(&gcignore_path, sample_content)
        .map_err(|e| WowGlobalCheckError::file_processing(
            gcignore_path.clone(),
            Box::new(e)
        ))?;
    println!("✨ Created sample .gcignore at: {}", gcignore_path.display());
    Ok(())
}