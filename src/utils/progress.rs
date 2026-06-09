use indicatif::{ProgressBar, ProgressStyle};

/// Create a styled progress bar for screenshot processing
pub fn create_progress_bar(total: u64, message: &str) -> ProgressBar {
    let pb = ProgressBar::new(total);

    let style = ProgressStyle::default_bar()
        .template(
            "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({percent}%)\n\
             {msg:.yellow}\n\
             ETA: {eta}",
        )
        .expect("Failed to create progress bar style")
        .progress_chars("█▓▒░ ");

    pb.set_style(style);
    pb.set_message(message.to_string());

    pb
}

/// Create a spinner for indeterminate progress
pub fn create_spinner(message: &str) -> ProgressBar {
    let spinner = ProgressBar::new_spinner();

    let style = ProgressStyle::default_spinner()
        .template("{spinner:.green} {msg}")
        .expect("Failed to create spinner style");

    spinner.set_style(style);
    spinner.set_message(message.to_string());

    spinner
}

/// Update the progress bar message with current URL being processed
pub fn update_progress(pb: &ProgressBar, current_url: &str, index: usize, total: usize) {
    pb.set_position(index as u64);
    pb.set_message(format!("[{}/{}] {}", index, total, current_url));
}

/// Mark progress as finished successfully
pub fn finish_progress(pb: ProgressBar, message: &str) {
    pb.finish_with_message(message.to_string());
}
