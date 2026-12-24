use std::time::Duration;

/// Time since some fixed point, counting the time the PC sleeps. `std::time::Instant` stops while a Mac or a Linux PC
/// sleeps, and a lease must not live longer because of that.
pub fn now() -> Duration {
    #[cfg(unix)]
    {
        #[cfg(target_vendor = "apple")]
        const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
        #[cfg(not(target_vendor = "apple"))]
        const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;

        let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: `time` is valid for the write, and the clock exists on every system this is built for.
        let result = unsafe { libc::clock_gettime(CLOCK, &mut time) };
        assert_eq!(result, 0, "the system has no monotonic clock");
        Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
    }
    #[cfg(not(unix))]
    {
        use std::{sync::LazyLock, time::Instant};
        // On Windows this counts sleep.
        static START: LazyLock<Instant> = LazyLock::new(Instant::now);
        START.elapsed()
    }
}
