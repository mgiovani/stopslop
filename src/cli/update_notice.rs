use std::io::IsTerminal;
use update_informer::Check;

// update check must never change the exit code
pub(super) fn update_notice() {
    let opted_out = ["CI", "STOPSLOP_NO_UPDATE_CHECK", "NO_UPDATE_NOTIFIER"]
        .iter()
        .any(|k| std::env::var_os(k).is_some());
    if opted_out || !std::io::stderr().is_terminal() {
        return;
    }
    let current = env!("CARGO_PKG_VERSION");
    let informer = update_informer::new(update_informer::registry::Crates, "stopslop", current)
        .timeout(std::time::Duration::from_secs(2));
    if let Ok(Some(latest)) = informer.check_version() {
        let latest = latest.semver();
        if latest.pre.is_empty() {
            eprintln!(
                "stopslop: {current} is installed, {latest} is available. \
                 Run `cargo install stopslop` to update."
            );
        }
    }
}
