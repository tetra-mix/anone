//! Temporary: how much memory looking at windows leaves behind. `leak <windows|read> <plain|pool> <times> [app id]`
use anone_mind::model::Stop;
use anone_sense::{About, Observer, Permits, Reader, system};
use std::time::{Duration, Instant};

struct Counts(usize);
impl Reader for Counts {
    fn ready(&mut self) -> bool { true }
    fn read(&mut self, text: &str, _: &Stop) -> About {
        self.0 += text.chars().count();
        About::Nothing
    }
}

#[cfg(target_os = "macos")]
fn footprint() -> f64 {
    unsafe {
        let mut info: libc::rusage_info_v4 = std::mem::zeroed();
        libc::proc_pid_rusage(std::process::id() as i32, libc::RUSAGE_INFO_V4, (&raw mut info).cast());
        info.ri_phys_footprint as f64 / 1e6
    }
}
#[cfg(not(target_os = "macos"))]
fn footprint() -> f64 { 0.0 }

fn pooled(pool: bool, f: impl FnOnce()) {
    #[cfg(target_os = "macos")]
    if pool {
        return objc2::rc::autoreleasepool(|_| f());
    }
    let _ = pool;
    f()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mode, pool, times) = (args[1].clone(), args[2] == "pool", args[3].parse::<u32>().unwrap());
    let id = args.get(4).cloned();
    // As in the app, on a thread of its own.
    std::thread::spawn(move || {
        let mut eyes = system::eyes().unwrap();
        println!("windows: {:?}, may read: {}", eyes.windows().iter().map(|w| w.app.id.clone()).collect::<Vec<_>>(), system::may_read());
        let mut counts = Counts(0);
        let (mut good, mut bad) = (0, String::new());
        for i in 0..=times {
            if i == times / 10 || i % (times / 5) == 0 {
                println!("{mode} pool={pool} {i:6}: {:.2} MB", footprint());
            }
            pooled(pool, || {
                if mode == "windows" {
                    eyes.windows();
                    return;
                }
                let Some(window) = eyes.windows().into_iter().find(|w| Some(&w.app.id) == id.as_ref()) else { bad = "no window".into(); return };
                let permits = Permits::new(true, []);
                permits.allow(&window.app).unwrap();
                let mut observer = Observer::new(permits);
                let now = Instant::now();
                observer.begin(&window, now).unwrap();
                observer.arrived(now);
                let job = observer.job(now + Duration::from_secs(3)).unwrap();
                match observer.take(job.run(&mut *eyes, Some(&mut counts))) {
                    Some(Ok(_)) => good += 1,
                    Some(Err(why)) => bad = why.to_string(),
                    None => {}
                }
            });
        }
        println!("read {} letters, {good} good, last failure: {bad:?}", counts.0);
        if let Ok(out) = std::process::Command::new("sudo").args(["heap", "-s", &std::process::id().to_string()]).output() {
            String::from_utf8_lossy(&out.stdout).lines().skip_while(|l| !l.contains("COUNT")).take(14).for_each(|l| println!("  {l}"));
        }
    }).join().unwrap();
}
