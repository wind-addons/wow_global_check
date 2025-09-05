use indicatif::{ProgressBar, ProgressStyle};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Trait for progress reporting with different implementations
/// 
/// This trait provides a unified interface for different progress reporting
/// strategies. Implementations can range from console-based progress bars
/// to quiet operation or custom reporting mechanisms.
/// 
/// The trait is designed to be thread-safe and efficient, allowing progress
/// updates from multiple threads during parallel processing.
/// 
/// # Implementations
/// 
/// - **ConsoleProgressReporter**: Visual progress bar with speed and ETA
/// - **QuietProgressReporter**: Silent operation with internal statistics
/// - **Custom implementations**: Can be created for specific needs
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::{ProgressReporter, ConsoleProgressReporter};
/// 
/// let reporter = ConsoleProgressReporter::new();
/// reporter.start(100);
/// 
/// for i in 0..100 {
///     // Do some work
///     reporter.increment();
/// }
/// 
/// reporter.finish("Processing complete!");
/// ```
pub trait ProgressReporter: Send + Sync {
    /// Start progress reporting with total number of items
    /// 
    /// Initializes the progress reporter with the total number of items
    /// to be processed. This allows for percentage calculation and ETA estimation.
    fn start(&self, total: usize);
    
    /// Increment progress by one item
    /// 
    /// Updates the progress by one unit. This is the most common way to
    /// update progress during processing loops.
    fn increment(&self);
    
    /// Increment progress by multiple items
    /// 
    /// Updates the progress by the specified number of units. Useful when
    /// processing items in batches.
    fn increment_by(&self, delta: usize);
    
    /// Set current progress to specific value
    /// 
    /// Sets the progress to an absolute position. Useful when progress
    /// can be calculated directly rather than incrementally.
    fn set_position(&self, position: usize);
    
    /// Finish progress reporting with a message
    /// 
    /// Completes the progress reporting and displays a final message.
    /// This should be called when processing is complete.
    fn finish(&self, message: &str);
    
    /// Update the message without finishing
    /// 
    /// Changes the current progress message without completing the progress.
    /// Useful for showing different phases of processing.
    fn set_message(&self, message: &str);
}

/// Console-based progress reporter using indicatif
/// 
/// This implementation provides a visual progress bar in the console with
/// advanced features including processing speed, estimated time remaining,
/// and customizable styling.
/// 
/// # Features
/// 
/// - **Visual Progress Bar**: Shows completion percentage and progress bar
/// - **Speed Calculation**: Displays items processed per second
/// - **ETA Estimation**: Shows estimated time to completion
/// - **Customizable Styling**: Supports custom progress bar templates
/// - **Thread Safety**: Can be safely used from multiple threads
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::ConsoleProgressReporter;
/// 
/// let reporter = ConsoleProgressReporter::new();
/// reporter.start(1000);
/// 
/// // Simulate processing
/// for i in 0..1000 {
///     std::thread::sleep(std::time::Duration::from_millis(1));
///     reporter.increment();
/// }
/// 
/// reporter.finish("All files processed!");
/// ```
pub struct ConsoleProgressReporter {
    progress_bar: Arc<ProgressBar>,
    start_time: Instant,
}

impl ConsoleProgressReporter {
    /// Create a new console progress reporter
    /// 
    /// Creates a progress reporter with default styling and behavior.
    /// The progress bar will show a spinner, elapsed time, progress bar,
    /// position/total, percentage, message, ETA, and processing speed.
    /// 
    /// # Examples
    /// 
    /// ```rust
    /// use wow_global_check::ConsoleProgressReporter;
    /// 
    /// let reporter = ConsoleProgressReporter::new();
    /// // Use the reporter for progress tracking
    /// ```
    pub fn new() -> Self {
        let pb = ProgressBar::new(0);
        Self {
            progress_bar: Arc::new(pb),
            start_time: Instant::now(),
        }
    }

    /// Create a new console progress reporter with custom style
    pub fn with_style(style_template: &str) -> Result<Self, indicatif::style::TemplateError> {
        let pb = ProgressBar::new(0);
        let style = ProgressStyle::with_template(style_template)?
            .progress_chars("█▉▊▋▌▍▎▏ ");
        pb.set_style(style);
        
        Ok(Self {
            progress_bar: Arc::new(pb),
            start_time: Instant::now(),
        })
    }

    /// Calculate processing speed in items per second
    /// 
    /// This method computes the average processing rate since the start of the operation.
    /// It's used to provide real-time feedback about processing performance.
    fn get_processing_speed(&self, current_position: u64) -> f64 {
        let elapsed = self.start_time.elapsed().as_secs_f64();
        if elapsed > 0.0 {
            // Calculate items processed per second
            current_position as f64 / elapsed
        } else {
            // Avoid division by zero for very fast operations
            0.0
        }
    }


}

impl Default for ConsoleProgressReporter {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressReporter for ConsoleProgressReporter {
    fn start(&self, total: usize) {
        self.progress_bar.set_length(total as u64);
        self.progress_bar.set_position(0);
        
        // Set up the progress bar style with speed and ETA indicators
        let style = ProgressStyle::with_template(
            "🔄 {spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {pos}/{len} ({percent}%) {msg} [{eta_precise}] {per_sec}"
        ).unwrap_or_else(|_| ProgressStyle::default_bar())
        .progress_chars("█▉▊▋▌▍▎▏ ");
        
        self.progress_bar.set_style(style);
        self.progress_bar.set_message("Processing files...");
    }

    fn increment(&self) {
        self.progress_bar.inc(1);
        
        // Update processing speed information
        let current_pos = self.progress_bar.position();
        let speed = self.get_processing_speed(current_pos);
        
        if speed > 0.0 {
            self.progress_bar.set_message(format!("Processing files... ({:.1} files/sec)", speed));
        }
    }

    fn increment_by(&self, delta: usize) {
        self.progress_bar.inc(delta as u64);
        
        // Update processing speed information
        let current_pos = self.progress_bar.position();
        let speed = self.get_processing_speed(current_pos);
        
        if speed > 0.0 {
            self.progress_bar.set_message(format!("Processing files... ({:.1} files/sec)", speed));
        }
    }

    fn set_position(&self, position: usize) {
        self.progress_bar.set_position(position as u64);
    }

    fn finish(&self, message: &str) {
        let elapsed = self.start_time.elapsed();
        let total_files = self.progress_bar.length().unwrap_or(0);
        let avg_speed = if elapsed.as_secs_f64() > 0.0 {
            total_files as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        let final_message = if avg_speed > 0.0 {
            format!("{} (avg: {:.1} files/sec)", message, avg_speed)
        } else {
            message.to_string()
        };

        self.progress_bar.finish_and_clear();
        println!("{}", final_message);
    }

    fn set_message(&self, message: &str) {
        self.progress_bar.set_message(message.to_string());
    }
}

/// Quiet progress reporter that doesn't display any progress
/// 
/// This implementation tracks progress internally without displaying anything
/// to the user. It's useful for automated scripts, testing, or when progress
/// output is not desired.
/// 
/// Despite being "quiet", it still maintains internal statistics that can
/// be queried for monitoring or logging purposes.
/// 
/// # Features
/// 
/// - **Silent Operation**: No console output or visual feedback
/// - **Internal Statistics**: Tracks progress, speed, and timing internally
/// - **Thread Safety**: Safe for use from multiple threads
/// - **Statistics Access**: Provides `get_stats()` method for monitoring
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::QuietProgressReporter;
/// 
/// let reporter = QuietProgressReporter::new();
/// reporter.start(100);
/// 
/// for i in 0..100 {
///     // Do some work
///     reporter.increment();
/// }
/// 
/// let stats = reporter.get_stats();
/// println!("Processed {} items in {:.2}s", stats.current, stats.elapsed.as_secs_f64());
/// ```
pub struct QuietProgressReporter {
    total: std::sync::atomic::AtomicUsize,
    current: std::sync::atomic::AtomicUsize,
    start_time: Instant,
}

impl QuietProgressReporter {
    /// Create a new quiet progress reporter
    pub fn new() -> Self {
        Self {
            total: std::sync::atomic::AtomicUsize::new(0),
            current: std::sync::atomic::AtomicUsize::new(0),
            start_time: Instant::now(),
        }
    }

    /// Get current progress statistics without displaying them
    pub fn get_stats(&self) -> ProgressStats {
        let current = self.current.load(std::sync::atomic::Ordering::Relaxed);
        let total = self.total.load(std::sync::atomic::Ordering::Relaxed);
        let elapsed = self.start_time.elapsed();
        
        let speed = if elapsed.as_secs_f64() > 0.0 {
            current as f64 / elapsed.as_secs_f64()
        } else {
            0.0
        };

        ProgressStats {
            current,
            total,
            elapsed,
            speed,
        }
    }
}

impl Default for QuietProgressReporter {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressReporter for QuietProgressReporter {
    fn start(&self, total: usize) {
        self.total.store(total, std::sync::atomic::Ordering::Relaxed);
        self.current.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    fn increment(&self) {
        self.current.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn increment_by(&self, delta: usize) {
        self.current.fetch_add(delta, std::sync::atomic::Ordering::Relaxed);
    }

    fn set_position(&self, position: usize) {
        self.current.store(position, std::sync::atomic::Ordering::Relaxed);
    }

    fn finish(&self, _message: &str) {
        // Quiet reporter doesn't display anything
    }

    fn set_message(&self, _message: &str) {
        // Quiet reporter doesn't display anything
    }
}

/// Progress statistics for quiet reporter
#[derive(Debug, Clone)]
pub struct ProgressStats {
    pub current: usize,
    pub total: usize,
    pub elapsed: Duration,
    pub speed: f64,
}

/// Factory function to create appropriate progress reporter based on configuration
/// 
/// This convenience function creates the appropriate progress reporter based
/// on whether quiet mode is requested. It returns a boxed trait object that
/// can be used polymorphically.
/// 
/// # Arguments
/// 
/// * `quiet` - If true, creates a QuietProgressReporter; otherwise ConsoleProgressReporter
/// 
/// # Returns
/// 
/// A boxed progress reporter ready for use
/// 
/// # Examples
/// 
/// ```rust
/// use wow_global_check::create_progress_reporter;
/// 
/// // Create console reporter
/// let console_reporter = create_progress_reporter(false);
/// 
/// // Create quiet reporter
/// let quiet_reporter = create_progress_reporter(true);
/// ```
pub fn create_progress_reporter(quiet: bool) -> Box<dyn ProgressReporter> {
    if quiet {
        Box::new(QuietProgressReporter::new())
    } else {
        Box::new(ConsoleProgressReporter::new())
    }
}

/// Factory function to create console progress reporter with custom style
pub fn create_styled_progress_reporter(
    style_template: &str,
) -> Result<Box<dyn ProgressReporter>, indicatif::style::TemplateError> {
    Ok(Box::new(ConsoleProgressReporter::with_style(style_template)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_quiet_progress_reporter() {
        let reporter = QuietProgressReporter::new();
        
        reporter.start(100);
        assert_eq!(reporter.get_stats().total, 100);
        assert_eq!(reporter.get_stats().current, 0);
        
        reporter.increment();
        assert_eq!(reporter.get_stats().current, 1);
        
        reporter.increment_by(5);
        assert_eq!(reporter.get_stats().current, 6);
        
        reporter.set_position(50);
        assert_eq!(reporter.get_stats().current, 50);
    }

    #[test]
    fn test_console_progress_reporter_creation() {
        let reporter = ConsoleProgressReporter::new();
        // Just test that it can be created without panicking
        reporter.start(10);
        reporter.increment();
        reporter.finish("Test complete");
    }

    #[test]
    fn test_progress_reporter_factory() {
        let quiet_reporter = create_progress_reporter(true);
        let console_reporter = create_progress_reporter(false);
        
        // Test that both can be used through the trait
        quiet_reporter.start(10);
        quiet_reporter.increment();
        quiet_reporter.finish("Done");
        
        console_reporter.start(10);
        console_reporter.increment();
        console_reporter.finish("Done");
    }
}