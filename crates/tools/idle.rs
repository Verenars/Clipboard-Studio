//! macOS process counters sampled externally. Build separately from the app.
//! cargo run --locked -p clipboard-tools --bin cs-idle -- PID seconds > samples.csv
use std::{
    env, io, thread,
    time::{Duration, Instant},
};

// Darwin <sys/resource.h> rusage_info_v2, including its unused child counters.
#[repr(C)]
#[derive(Default)]
struct Usage {
    uuid: [u8; 16],
    user: u64,
    system: u64,
    package_wakeups: u64,
    interrupt_wakeups: u64,
    pageins: u64,
    wired: u64,
    resident: u64,
    footprint: u64,
    start: u64,
    exit: u64,
    children: [u64; 6],
    read: u64,
    written: u64,
}

impl Usage {
    /// Darwin can still return counters for a terminated child until it
    /// is reaped. Its zero footprint must never count as a memory saving.
    fn validate(&self, first: &Self) -> io::Result<()> {
        if self.start != first.start || self.uuid != first.uuid {
            return Err(io::Error::other("Ölçülen işlem değişti."));
        }
        if self.exit != 0 || self.footprint == 0 {
            return Err(io::Error::other(
                "İşlem sonlandı veya bellek ölçümü geçersiz.",
            ));
        }
        if self.user < first.user
            || self.system < first.system
            || self.interrupt_wakeups < first.interrupt_wakeups
            || self.package_wakeups < first.package_wakeups
            || self.read < first.read
            || self.written < first.written
        {
            return Err(io::Error::other("İşlem sayaçları sıfırlandı."));
        }
        Ok(())
    }
}

fn median(values: &mut [u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some(values[(values.len() - 1) / 2].midpoint(values[values.len() / 2]))
}

#[repr(C)]
#[derive(Default)]
struct Timebase {
    numer: u32,
    denom: u32,
}

// SAFETY: libproc.h and mach/mach_time.h, arm64 Darwin ABI. The opaque
// rusage buffer for flavor 2 must point to a complete rusage_info_v2.
unsafe extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut Usage) -> i32;
    fn mach_timebase_info(base: *mut Timebase) -> i32;
}

fn measure(pid: i32) -> io::Result<Usage> {
    let mut sample = Usage::default();
    // SAFETY: exclusive pointer to the full flavor 2 buffer for this call.
    if unsafe { proc_pid_rusage(pid, 2, &mut sample) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(sample)
}

impl Timebase {
    fn now() -> io::Result<Self> {
        let mut base = Self::default();
        // SAFETY: writable buffer with the two u32 fields in mach_timebase_info_data_t.
        if unsafe { mach_timebase_info(&mut base) } != 0 || base.denom == 0 {
            return Err(io::Error::other("Mach saat birimi alınamadı"));
        }
        Ok(base)
    }

    fn ns(&self, ticks: u64) -> u128 {
        u128::from(ticks) * u128::from(self.numer) / u128::from(self.denom)
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [pid, duration] = args.as_slice() else {
        return Err(io::Error::other("idle-meter PID seconds"));
    };
    let pid: i32 = pid.parse().map_err(io::Error::other)?;
    let seconds: u64 = duration.parse().map_err(io::Error::other)?;
    let base = Timebase::now()?;
    let first = measure(pid)?;
    first.validate(&first)?;
    let start = Instant::now();
    println!(
        "elapsed_ns,cpu_ns,footprint_bytes,resident_bytes,interrupt_wakeups,package_wakeups,read_bytes,written_bytes"
    );
    let mut footprints = Vec::new();
    let mut residents = Vec::new();
    for second in 0..=seconds {
        thread::sleep(Duration::from_secs(second).saturating_sub(start.elapsed()));
        let sample = measure(pid)?;
        let elapsed = start.elapsed();
        sample.validate(&first)?;
        let cpu = base.ns(sample.user - first.user + (sample.system - first.system));
        let interrupts = sample.interrupt_wakeups - first.interrupt_wakeups;
        let packages = sample.package_wakeups - first.package_wakeups;
        footprints.push(sample.footprint);
        residents.push(sample.resident);
        println!(
            "{},{cpu},{},{},{interrupts},{packages},{},{}",
            elapsed.as_nanos(),
            sample.footprint,
            sample.resident,
            sample.read - first.read,
            sample.written - first.written
        );
        if second == seconds && seconds != 0 {
            let footprint =
                median(&mut footprints).ok_or_else(|| io::Error::other("Ölçüm yok."))?;
            let resident =
                median(&mut residents).ok_or_else(|| io::Error::other("RSS ölçümü yok."))?;
            eprintln!(
                "{pid} {seconds}s  CPU {:.5}% ({:.3} ms)  footprint {:.3} MiB  RSS {:.3} MiB  interrupts {interrupts}  package {packages}  writes {} B",
                cpu as f64 / elapsed.as_secs_f64() / 1e7,
                cpu as f64 / 1e6,
                footprint as f64 / 1048576.,
                resident as f64 / 1048576.,
                sample.written - first.written
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_sessions_are_not_reported_as_savings() {
        let first = Usage {
            start: 42,
            footprint: 4096,
            user: 7,
            ..Usage::default()
        };
        let mut later = Usage {
            start: 42,
            footprint: 8192,
            user: 11,
            ..Usage::default()
        };
        assert!(later.validate(&first).is_ok());
        later.exit = 100;
        assert!(later.validate(&first).is_err());
        later.exit = 0;
        later.footprint = 0;
        assert!(later.validate(&first).is_err());
        later.footprint = 4096;
        later.start = 43;
        assert!(later.validate(&first).is_err());
        later.start = 42;
        later.user = 0;
        assert!(later.validate(&first).is_err());
    }

    #[test]
    fn median_handles_even_sample_counts_and_wide_counters() {
        assert_eq!(median(&mut []), None);
        assert_eq!(median(&mut [15, 9, 1]), Some(9));
        assert_eq!(median(&mut [15, 9, 1, 5]), Some(7));
        assert_eq!(median(&mut [u64::MAX, u64::MAX - 2]), Some(u64::MAX - 1));
    }
    #[test]
    fn layout_and_conversion() {
        assert_eq!(size_of::<Usage>(), 160);
        assert_eq!(std::mem::offset_of!(Usage, footprint), 72);
        assert_eq!(
            Timebase {
                numer: 125,
                denom: 3
            }
            .ns(24_000_000),
            1_000_000_000
        );
    }
    #[test]
    fn samples_own_process() -> io::Result<()> {
        let sample = measure(std::process::id() as i32)?;
        assert!(sample.footprint > 0 && sample.start > 0);
        assert!(Timebase::now()?.ns(sample.user + sample.system) > 0);
        Ok(())
    }
}
