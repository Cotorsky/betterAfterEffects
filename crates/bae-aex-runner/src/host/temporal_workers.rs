//! Reuse the iteration threads of the approved retimer. A single frame
//! asks for hundreds of barriers. Broadcast has a stable worker index and
//! returns only after every assigned callback finishes.
use super::Module;
use std::cell::{Cell, OnceCell};
use std::path::Path;

const ADAPTER: &str = "3f4172167ea522b69db9b0432c7fb286b3ad5b0d7b246f4da1048de4ad814967";
const VENDOR: &str = "569c636c3a1435b81239d3cbaa27eea688e1d5e36ddca31a74350a0517670fdd";

fn matches_file(path: &Path, expected: &str) -> bool {
    if path.is_symlink() || !path.is_file() {
        return false;
    }
    let mut h = blake3::Hasher::new();
    std::fs::File::open(path)
        .and_then(|f| h.update_reader(f))
        .is_ok_and(|hash| hash.finalize().to_hex().as_str() == expected)
}

pub(super) fn eligible(path: &Path, module: &Module) -> bool {
    module.descriptor.match_name.as_str() == "Twixtor 45"
        && path.file_name().is_some_and(|p| p == "TwixtorPro_64.aex")
        && !module.caps().output_is_watermarked
        && std::env::var_os("BAE_DISABLE_TWIXTOR_WORKERS").is_none()
        && matches_file(path, ADAPTER)
        && matches_file(&path.with_extension("aex.vendor"), VENDOR)
}

// This is the runner's command thread. Nested work called from pool
// threads always takes the original scoped-thread path.
thread_local! {
    static ACTIVE: Cell<bool> = const {Cell::new(false)};
    static WORKERS: OnceCell<Option<rayon::ThreadPool>> = const {OnceCell::new()};
}

pub(super) struct Scope(bool);
pub(super) fn enter(enabled: bool) -> Scope {
    Scope(ACTIVE.replace(enabled))
}
impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.set(self.0);
    }
}

pub(super) fn dispatch(threads: i32, used: i32, f: impl Fn(i32) + Sync) -> bool {
    if !ACTIVE.get() || !(2..=64).contains(&threads) || used < 1 || used > threads {
        return false;
    }
    WORKERS.with(|slot| {
        let pool = slot.get_or_init(|| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads as usize)
                .thread_name(|i| format!("bae-temporal-{i}"))
                .build()
                .ok()
        });
        let Some(pool) = pool else { return false };
        if pool.current_num_threads() != threads as usize {
            return false;
        }
        pool.broadcast(|worker| {
            let t = worker.index() as i32;
            if t < used {
                f(t);
            }
        });
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    #[test]
    fn repeated_barriers_keep_worker_identity_and_restore_scope() {
        std::thread::spawn(|| {
            let hits = [const { AtomicU32::new(0) }; 4];
            let names = [const { std::sync::OnceLock::new() }; 4];
            assert!(!dispatch(4, 4, |_| unreachable!()));
            {
                let _scope = enter(true);
                for n in [4, 2, 4, 3, 1] {
                    assert!(dispatch(4, n, |i| {
                        let id = std::thread::current().id();
                        assert_eq!(*names[i as usize].get_or_init(|| id), id);
                        assert!(!dispatch(4, 4, |_| unreachable!()));
                        hits[i as usize].fetch_add(1, Ordering::Relaxed);
                    }));
                }
                assert!(!dispatch(3, 2, |_| unreachable!()));
                {
                    let _off = enter(false);
                    assert!(!dispatch(4, 2, |_| unreachable!()));
                }
                assert!(ACTIVE.get());
            }
            assert!(!ACTIVE.get());
            assert_eq!(hits.map(|v| v.into_inner()), [5, 4, 3, 2]);
        })
        .join()
        .unwrap();
    }
    #[test]
    fn unknown_files_are_not_accepted() {
        assert!(!matches_file(Path::new("absent-vendor.aex"), VENDOR));
        assert!(!matches_file(Path::new("Cargo.toml"), ADAPTER));
    }
}
