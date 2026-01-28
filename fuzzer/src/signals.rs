use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

/// Whether to terminate (SIGINT or SIGTERM received)
pub static TERM: OnceLock<Arc<AtomicBool>> = OnceLock::new();
pub fn register_signal_hooks() -> color_eyre::Result<()> {
    TERM.set(Arc::new(AtomicBool::new(false))).unwrap();
    signal_hook::flag::register(signal_hook::consts::SIGTERM, TERM.get().unwrap().clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, TERM.get().unwrap().clone())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_signal_hooks() -> color_eyre::Result<()> {
        register_signal_hooks()?;
        Ok(())
    }
}
