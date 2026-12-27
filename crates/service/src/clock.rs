//! The clock of this computer, and waking up at the right moment without looking at it all the time.

use std::io;
use std::os::fd::OwnedFd;

use async_trait::async_trait;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create, timerfd_settime,
};

use crate::kernel;
use crate::world::Clock;

/// The clock of the system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

#[async_trait]
impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }

    fn zone(&self) -> TimeZone {
        TimeZone::system()
    }

    fn can_wake(&self) -> bool {
        timerfd_create(TimerfdClockId::RealtimeAlarm, TimerfdFlags::CLOEXEC).is_ok()
    }

    async fn wait_until(&self, then: Timestamp, wake: bool) {
        if let Err(error) = wait(then, wake).await {
            // Without timers of the kernel, look every now and then.
            tracing::warn!(%error, "cannot wait for the clock, so it is looked at every half minute");
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        }
        // The laptop may have travelled meanwhile.
        jiff::tz::reset_system_time_zone_cache();
    }
}

/// Waits with a timer of the kernel that goes by the clock on the wall. It fires at the right moment even if the
/// laptop has slept in between, and it is cancelled when the clock is set, which also happens when the laptop
/// wakes up. In between nothing runs at all.
async fn wait(then: Timestamp, wake: bool) -> io::Result<()> {
    let value = Timespec {
        tv_sec: then.as_second().max(0),
        tv_nsec: i64::from(then.subsec_nanosecond().max(0)).max(1),
    };
    let when = Itimerspec { it_interval: Timespec { tv_sec: 0, tv_nsec: 0 }, it_value: value };
    let timer = timer(wake)?;
    timerfd_settime(&timer, TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET, &when)?;
    let timer = kernel::waiting_for(timer)?;
    loop {
        let mut ready = timer.readable().await?;
        let read =
            ready.try_io(|timer| rustix::io::read(timer.get_ref(), &mut [0; 8]).map_err(io::Error::from));
        match read {
            Ok(Err(error)) if error.raw_os_error() == Some(Errno::CANCELED.raw_os_error()) => return Ok(()),
            Ok(result) => return result.map(drop),
            // It was not ready after all.
            Err(_) => {}
        }
    }
}

/// A timer that wakes the laptop needs the right `CAP_WAKE_ALARM`. systemd gives it to the services of a user since
/// version 254. Without it, the timer is an ordinary one.
fn timer(wake: bool) -> io::Result<OwnedFd> {
    let flags = TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK;
    if wake {
        match timerfd_create(TimerfdClockId::RealtimeAlarm, flags) {
            Ok(timer) => return Ok(timer),
            Err(error) => tracing::info!(%error, "this computer cannot be woken from sleep"),
        }
    }
    Ok(timerfd_create(TimerfdClockId::Realtime, flags)?)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::ToSpan as _;

    use super::*;

    #[tokio::test]
    async fn it_wakes_up_at_the_right_moment() {
        let begun = std::time::Instant::now();
        SystemClock.wait_until(Timestamp::now() + 80.milliseconds(), false).await;
        let took = begun.elapsed();
        assert!(took >= Duration::from_millis(75) && took < Duration::from_millis(500), "{took:?}");
        SystemClock.wait_until(Timestamp::now() - 1.hour(), true).await;
        let forever = SystemClock.wait_until(Timestamp::now() + 24.hours(), false);
        assert!(tokio::time::timeout(Duration::from_millis(50), forever).await.is_err());
    }
}
