use std::{error::Error, path::Path};

use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::EnvFilter;

/// Журнал за 7 днів. Не пишіть сюди токени, ключі чи текст чату.
pub fn init(dir: &Path) -> Result<WorkerGuard, Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("stream-assistant")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir)?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("warn,sa_core=info,stream_assistant=info"))
        .with_writer(writer)
        .with_ansi(false)
        .init();
    std::panic::set_hook(Box::new(|info| tracing::error!("panic: {info}")));
    Ok(guard)
}
