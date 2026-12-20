use super::*;

pub fn activation_safe_update(
    replay: &std::sync::atomic::AtomicBool,
    update: TreeUpdate,
    safe_host: &TreeUpdate,
) -> (TreeUpdate, bool) {
    if replay.swap(false, std::sync::atomic::Ordering::AcqRel) {
        (safe_host.clone(), true)
    } else {
        (update, false)
    }
}
