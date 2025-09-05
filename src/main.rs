use clap::Parser;
use std::path::Path;
use wow_global_check::{
    create_sample_gcignore_file, load_config, ProcessingPipeline,
    Config, Result, WowGlobalCheckError, OutputFormatter,
};
use wow_global_check::output::init_output_formatter;

#[derive(Parser)]
#[command(name = "wow_global_check")]
#[command(about = "🔍 A high-performance tool for analyzing Lua files in World of Warcraft addons to identify global variable usage patterns")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(long_about = "WoW Global Check analyzes Lua files in World of Warcraft addon directories to identify global variable usage patterns that can cause performance issues. It supports both fast source code analysis and comprehensive Lua runtime analysis.

EXAMPLES:
    wow_global_check                           # Scan current directory with default config
    wow_global_check -d ./MyAddon             # Scan specific addon directory
    wow_global_check -c custom.yaml           # Use custom configuration file
    wow_global_check -d ./MyAddon -o results.txt  # Save results to file
    wow_global_check --create-gcignore         # Create sample ignore file

For more information, visit: https://github.com/your-username/wow_global_check")]
struct Cli {
    /// Path to configuration file
    /// 
    /// Specifies the YAML configuration file to use. The file should contain
    /// settings for directory path, output options, Lua runtime path, concurrency,
    /// and ignore patterns.
    #[arg(
        short, 
        long, 
        default_value = "config.yaml",
        value_name = "FILE",
        help = "Configuration file path"
    )]
    config: String,

    /// Directory to scan for Lua files (overrides config file setting)
    /// 
    /// Specifies the root directory to scan for Lua files. This will override
    /// any directory setting in the configuration file.
    #[arg(
        short, 
        long,
        value_name = "DIR",
        help = "Target directory to scan",
        long_help = "Directory to scan for Lua files (overrides config file setting)\n\nExample: -d \"C:\\Program Files (x86)\\World of Warcraft\\_retail_\\Interface\\AddOns\\MyAddon\""
    )]
    dir: Option<String>,

    /// Output file path (overrides config file setting)
    /// 
    /// Specifies where to save the analysis results. If not provided, results
    /// will be displayed in the console. This overrides any output setting
    /// in the configuration file.
    #[arg(
        short, 
        long,
        value_name = "FILE",
        help = "Output file for results",
        long_help = "Output file path (overrides config file setting)\n\nExample: -o results.txt"
    )]
    output: Option<String>,

    /// Create a sample .gcignore file in the target directory
    /// 
    /// Creates a sample .gcignore file with common ignore patterns for WoW addons.
    /// This file can be customized to exclude specific files or patterns from analysis.
    #[arg(
        long,
        help = "Create sample .gcignore file",
        long_help = "Create a sample .gcignore file in the target directory\n\nThe .gcignore file uses glob patterns to exclude files from analysis.\nCommon patterns include: *.bak, *.tmp, Libs/*, .git/*"
    )]
    create_gcignore: bool,

    /// Enable verbose output for debugging
    #[arg(
        short,
        long,
        help = "Enable verbose output"
    )]
    verbose: bool,

    /// Disable colored output
    #[arg(
        long,
        help = "Disable colored console output"
    )]
    no_color: bool,

    /// Suppress progress reporting and minimize output
    #[arg(
        short,
        long,
        help = "Quiet mode - suppress progress reporting",
        conflicts_with = "verbose"
    )]
    quiet: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize output formatter with color support
    init_output_formatter(!cli.no_color);
    let mut formatter = OutputFormatter::new(!cli.no_color);

    // Validate CLI arguments before proceeding
    validate_cli_args(&cli)?;

    // Display header with appropriate formatting
    if !cli.quiet {
        formatter.header(&format!("WoW Global Variable Checker v{}", env!("CARGO_PKG_VERSION")))
            .unwrap_or_else(|_| println!("🔍 WoW Global Variable Checker v{}", env!("CARGO_PKG_VERSION")));
    }

    if cli.verbose && !cli.quiet {
        formatter.info(&format!("Loading configuration from: {}", cli.config))
            .unwrap_or_else(|_| println!("📋 Loading configuration from: {}", cli.config));
    }

    // Load and validate configuration with proper error handling
    let config = match load_config(&cli.config) {
        Ok(config) => config,
        Err(e) => {
            // If default config file doesn't exist, create a default config
            if cli.config == "config.yaml" && !Path::new(&cli.config).exists() {
                if cli.verbose && !cli.quiet {
                    formatter.info("No config.yaml found, using default configuration")
                        .unwrap_or_else(|_| println!("📋 No config.yaml found, using default configuration"));
                }
                Config::default()
            } else {
                return Err(e);
            }
        }
    };
    
    let config = config.merge_cli_overrides(cli.dir.clone(), cli.output.clone());

    if cli.create_gcignore {
        let target_dir = cli.dir.as_deref().unwrap_or(config.dir_path_str());
        create_sample_gcignore_file(target_dir)?;
        formatter.success(&format!("Sample .gcignore file created in '{}'. You can now customize it for your project.", target_dir))
            .unwrap_or_else(|_| println!("✅ Sample .gcignore file created in '{}'. You can now customize it for your project.", target_dir));
        return Ok(());
    }

    run(config, cli.verbose, cli.quiet, !cli.no_color)
}

/// Validate CLI arguments for consistency and correctness
fn validate_cli_args(cli: &Cli) -> Result<()> {
    // Validate config file exists if specified and not default
    if cli.config != "config.yaml" && !Path::new(&cli.config).exists() {
        return Err(WowGlobalCheckError::Config {
            message: format!(
                "Configuration file '{}' does not exist. Use --create-gcignore to create a sample configuration, or omit -c to use default config.",
                cli.config
            ),
        });
    }

    // Validate directory exists if specified
    if let Some(dir) = &cli.dir {
        let dir_path = Path::new(dir);
        if !dir_path.exists() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Directory '{}' does not exist. Please provide a valid directory path.",
                    dir
                ),
            });
        }
        if !dir_path.is_dir() {
            return Err(WowGlobalCheckError::Config {
                message: format!(
                    "Path '{}' is not a directory. Please provide a directory path, not a file.",
                    dir
                ),
            });
        }
    }

    // Validate output file parent directory exists if specified
    if let Some(output) = &cli.output {
        let output_path = Path::new(output);
        if let Some(parent) = output_path.parent() {
            if !parent.exists() {
                return Err(WowGlobalCheckError::Config {
                    message: format!(
                        "Output directory '{}' does not exist. Please create the directory first or choose a different output path.",
                        parent.display()
                    ),
                });
            }
        }
    }

    Ok(())
}

fn run(config: Config, verbose: bool, quiet: bool, colors_enabled: bool) -> Result<()> {
    let mut formatter = OutputFormatter::new(colors_enabled);
    
    // Validate configuration before processing
    config.validate().map_err(|e| WowGlobalCheckError::Config {
        message: format!("Configuration validation failed: {}", e),
    })?;
    
    if !quiet {
        display_configuration_info(&config, verbose, &mut formatter)?;
        formatter.info(&format!("Searching for Lua files in '{}'...", config.dir_path.display()))
            .unwrap_or_else(|_| println!("🔎 Searching for Lua files in '{}'...", config.dir_path.display()));
    }
    
    // Create and run the processing pipeline with appropriate progress reporting
    let pipeline = if quiet {
        ProcessingPipeline::with_quiet_progress(config.clone())
    } else {
        ProcessingPipeline::new(config.clone())
    };
    
    let results = match pipeline.run() {
        Ok(results) => results,
        Err(e) => {
            if !quiet {
                formatter.error(&format!("Analysis failed: {}", e))
                    .unwrap_or_else(|_| eprintln!("❌ Analysis failed: {}", e));
            }
            return Err(e);
        }
    };

    // Output results using the appropriate method
    output_analysis_results(&results, &config, &mut formatter, quiet)?;
    
    if !quiet {
        display_completion_summary(&results, verbose, &mut formatter)?;
    }
    
    Ok(())
}

/// Display configuration information to the user
fn display_configuration_info(config: &Config, verbose: bool, formatter: &mut OutputFormatter) -> Result<()> {
    if let Some(lua_root_dir) = &config.lua_root_dir {
        formatter.info(&format!("Using Lua runtime: {}", lua_root_dir.display()))
            .unwrap_or_else(|_| println!("🚀 Using Lua runtime: {}", lua_root_dir.display()));
        if verbose {
            formatter.plain(&format!("   Lua executable: {}", lua_root_dir.join("lua.exe").display()))?;
            formatter.plain(&format!("   Luac executable: {}", lua_root_dir.join("luac.exe").display()))?;
        }
    } else {
        formatter.info("Using fast source scanning mode")
            .unwrap_or_else(|_| println!("⚡ Using fast source scanning mode"));
    }

    if verbose {
        formatter.info(&format!("Concurrency: {} threads", config.concurrency))
            .unwrap_or_else(|_| println!("🧵 Concurrency: {} threads", config.concurrency));
        if !config.ignores.is_empty() {
            formatter.info(&format!("Ignore patterns: {:?}", config.ignores))
                .unwrap_or_else(|_| println!("🚫 Ignore patterns: {:?}", config.ignores));
        }
    }
    
    Ok(())
}

/// Output analysis results using the appropriate method
fn output_analysis_results(
    results: &[wow_global_check::ProcessResult], 
    config: &Config, 
    formatter: &mut OutputFormatter,
    _quiet: bool
) -> Result<()> {
    // Use the enhanced formatter for both console and file output
    use wow_global_check::processor::output::output_results_with_formatter;
    output_results_with_formatter(results, config, formatter)?;
    
    Ok(())
}

/// Display completion summary to the user
fn display_completion_summary(
    results: &[wow_global_check::ProcessResult], 
    verbose: bool, 
    formatter: &mut OutputFormatter
) -> Result<()> {
    formatter.stats("Analysis complete! Found", &format!("{} unique global variable patterns", results.len()))
        .unwrap_or_else(|_| println!("📊 Analysis complete! Found {} unique global variable patterns", results.len()));
    
    if results.is_empty() {
        formatter.success("No global variable usage detected - your addon looks clean!")
            .unwrap_or_else(|_| println!("🎉 No global variable usage detected - your addon looks clean!"));
    } else if verbose {
        formatter.tip("Consider reviewing these globals for potential performance optimizations")
            .unwrap_or_else(|_| println!("💡 Consider reviewing these globals for potential performance optimizations"));
    }
    
    Ok(())
}
