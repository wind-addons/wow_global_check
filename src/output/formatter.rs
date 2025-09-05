use std::io::{self, Write};
use std::sync::{OnceLock, Mutex};
use termcolor::{Color, ColorChoice, ColorSpec, StandardStream, WriteColor};

/// Output formatter with color support
pub struct OutputFormatter {
    stdout: StandardStream,
    stderr: StandardStream,
    colors_enabled: bool,
}

impl OutputFormatter {
    /// Create a new output formatter with color support
    pub fn new(colors_enabled: bool) -> Self {
        let color_choice = if colors_enabled {
            ColorChoice::Auto
        } else {
            ColorChoice::Never
        };

        Self {
            stdout: StandardStream::stdout(color_choice),
            stderr: StandardStream::stderr(color_choice),
            colors_enabled,
        }
    }

    /// Print a success message with green color
    pub fn success(&mut self, message: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)).set_bold(true))?;
            write!(&mut self.stdout, "✅ ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)))?;
            writeln!(&mut self.stdout, "{}", message)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "✅ {}", message)?;
        }
        Ok(())
    }

    /// Print an error message with red color
    pub fn error(&mut self, message: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stderr.set_color(ColorSpec::new().set_fg(Some(Color::Red)).set_bold(true))?;
            write!(&mut self.stderr, "❌ ")?;
            self.stderr.reset()?;
            self.stderr.set_color(ColorSpec::new().set_fg(Some(Color::Red)))?;
            writeln!(&mut self.stderr, "{}", message)?;
            self.stderr.reset()?;
        } else {
            writeln!(&mut self.stderr, "❌ {}", message)?;
        }
        Ok(())
    }

    /// Print a warning message with yellow color
    pub fn warning(&mut self, message: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)).set_bold(true))?;
            write!(&mut self.stdout, "⚠️  ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)))?;
            writeln!(&mut self.stdout, "{}", message)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "⚠️  {}", message)?;
        }
        Ok(())
    }

    /// Print an info message with blue color
    pub fn info(&mut self, message: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Blue)).set_bold(true))?;
            write!(&mut self.stdout, "ℹ️  ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Blue)))?;
            writeln!(&mut self.stdout, "{}", message)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "ℹ️  {}", message)?;
        }
        Ok(())
    }

    /// Print a header message with cyan color and bold formatting
    pub fn header(&mut self, message: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Cyan)).set_bold(true))?;
            writeln!(&mut self.stdout, "🔍 {}", message)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "🔍 {}", message)?;
        }
        Ok(())
    }

    /// Print a section header with underline
    pub fn section(&mut self, title: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Magenta)).set_bold(true))?;
            writeln!(&mut self.stdout, "\n📋 {}", title)?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Magenta)))?;
            writeln!(&mut self.stdout, "{}", "─".repeat(title.len() + 4))?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "\n📋 {}", title)?;
            writeln!(&mut self.stdout, "{}", "─".repeat(title.len() + 4))?;
        }
        Ok(())
    }

    /// Print a file path with special formatting
    pub fn file_path(&mut self, path: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::White)).set_bold(true))?;
            write!(&mut self.stdout, "📁 ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Cyan)))?;
            writeln!(&mut self.stdout, "{}", path)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "📁 {}", path)?;
        }
        Ok(())
    }

    /// Print a global variable name with highlighting
    pub fn global_variable(&mut self, name: &str, count: usize) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)).set_bold(true))?;
            write!(&mut self.stdout, "  🔸 ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::White)).set_bold(true))?;
            write!(&mut self.stdout, "{}", name)?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)))?;
            writeln!(&mut self.stdout, " ({})", count)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "  🔸 {} ({})", name, count)?;
        }
        Ok(())
    }

    /// Print line numbers with special formatting
    pub fn line_numbers(&mut self, lines: &[usize]) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Black)).set_intense(true))?;
            write!(&mut self.stdout, "     Lines: ")?;
            self.stdout.reset()?;
            
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    write!(&mut self.stdout, ", ")?;
                }
                self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Blue)))?;
                write!(&mut self.stdout, "{}", line)?;
                self.stdout.reset()?;
            }
            writeln!(&mut self.stdout)?;
        } else {
            write!(&mut self.stdout, "     Lines: ")?;
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    write!(&mut self.stdout, ", ")?;
                }
                write!(&mut self.stdout, "{}", line)?;
            }
            writeln!(&mut self.stdout)?;
        }
        Ok(())
    }

    /// Print a statistics summary
    pub fn stats(&mut self, label: &str, value: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)).set_bold(true))?;
            write!(&mut self.stdout, "📊 ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::White)).set_bold(true))?;
            write!(&mut self.stdout, "{}: ", label)?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Cyan)).set_bold(true))?;
            writeln!(&mut self.stdout, "{}", value)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "📊 {}: {}", label, value)?;
        }
        Ok(())
    }

    /// Print a suggestion or tip
    pub fn tip(&mut self, message: &str) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)).set_bold(true))?;
            write!(&mut self.stdout, "💡 ")?;
            self.stdout.reset()?;
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)))?;
            writeln!(&mut self.stdout, "{}", message)?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "💡 {}", message)?;
        }
        Ok(())
    }

    /// Print a plain message without formatting
    pub fn plain(&mut self, message: &str) -> io::Result<()> {
        writeln!(&mut self.stdout, "{}", message)
    }

    /// Print a separator line
    pub fn separator(&mut self) -> io::Result<()> {
        if self.colors_enabled {
            self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Black)).set_intense(true))?;
            writeln!(&mut self.stdout, "{}", "─".repeat(60))?;
            self.stdout.reset()?;
        } else {
            writeln!(&mut self.stdout, "{}", "─".repeat(60))?;
        }
        Ok(())
    }

    /// Flush the output streams
    pub fn flush(&mut self) -> io::Result<()> {
        self.stdout.flush()?;
        self.stderr.flush()?;
        Ok(())
    }
}

/// Global output formatter instance using safe static initialization
static OUTPUT_FORMATTER: OnceLock<Mutex<OutputFormatter>> = OnceLock::new();

/// Initialize the global output formatter
pub fn init_output_formatter(colors_enabled: bool) {
    OUTPUT_FORMATTER.get_or_init(|| {
        Mutex::new(OutputFormatter::new(colors_enabled))
    });
}

/// Execute a function with the global output formatter
pub fn with_output_formatter<F, R>(f: F) -> R 
where 
    F: FnOnce(&mut OutputFormatter) -> R,
{
    let formatter = OUTPUT_FORMATTER.get()
        .expect("Output formatter not initialized. Call init_output_formatter() first.");
    let mut formatter = formatter.lock()
        .expect("Failed to acquire output formatter lock");
    f(&mut formatter)
}

/// Convenience macros for formatted output
#[macro_export]
macro_rules! print_success {
    ($($arg:tt)*) => {
        $crate::output::formatter::with_output_formatter(|formatter| {
            if let Err(e) = formatter.success(&format!($($arg)*)) {
                eprintln!("Output error: {}", e);
            }
        });
    };
}

#[macro_export]
macro_rules! print_error {
    ($($arg:tt)*) => {
        $crate::output::formatter::with_output_formatter(|formatter| {
            if let Err(e) = formatter.error(&format!($($arg)*)) {
                eprintln!("Output error: {}", e);
            }
        });
    };
}

#[macro_export]
macro_rules! print_warning {
    ($($arg:tt)*) => {
        $crate::output::formatter::with_output_formatter(|formatter| {
            if let Err(e) = formatter.warning(&format!($($arg)*)) {
                eprintln!("Output error: {}", e);
            }
        });
    };
}

#[macro_export]
macro_rules! print_info {
    ($($arg:tt)*) => {
        $crate::output::formatter::with_output_formatter(|formatter| {
            if let Err(e) = formatter.info(&format!($($arg)*)) {
                eprintln!("Output error: {}", e);
            }
        });
    };
}

#[macro_export]
macro_rules! print_header {
    ($($arg:tt)*) => {
        $crate::output::formatter::with_output_formatter(|formatter| {
            if let Err(e) = formatter.header(&format!($($arg)*)) {
                eprintln!("Output error: {}", e);
            }
        });
    };
}

#[macro_export]
macro_rules! print_tip {
    ($($arg:tt)*) => {
        $crate::output::formatter::with_output_formatter(|formatter| {
            if let Err(e) = formatter.tip(&format!($($arg)*)) {
                eprintln!("Output error: {}", e);
            }
        });
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_formatter_creation() {
        let mut formatter = OutputFormatter::new(false);
        
        // Test that all methods can be called without panicking
        assert!(formatter.success("Test success").is_ok());
        assert!(formatter.error("Test error").is_ok());
        assert!(formatter.warning("Test warning").is_ok());
        assert!(formatter.info("Test info").is_ok());
        assert!(formatter.header("Test header").is_ok());
        assert!(formatter.section("Test section").is_ok());
        assert!(formatter.file_path("/test/path").is_ok());
        assert!(formatter.global_variable("TestGlobal", 5).is_ok());
        assert!(formatter.line_numbers(&[1, 2, 3]).is_ok());
        assert!(formatter.stats("Files", "10").is_ok());
        assert!(formatter.tip("Test tip").is_ok());
        assert!(formatter.plain("Test plain").is_ok());
        assert!(formatter.separator().is_ok());
        assert!(formatter.flush().is_ok());
    }

    #[test]
    fn test_colored_output_formatter() {
        let mut formatter = OutputFormatter::new(true);
        
        // Test that colored output doesn't panic
        assert!(formatter.success("Colored success").is_ok());
        assert!(formatter.error("Colored error").is_ok());
        assert!(formatter.flush().is_ok());
    }
}