use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

#[derive(Clone, Debug)]
pub struct RateLimiter {
    capacity: u32,
    window: Duration,
    windows: Arc<Mutex<HashMap<IpAddr, RateLimitWindow>>>,
}

#[derive(Clone, Debug)]
struct RateLimitWindow {
    started_at: SystemTime,
    count: u32,
}

impl RateLimiter {
    pub fn new(capacity: u32, window: Duration) -> Self {
        Self {
            capacity,
            window,
            windows: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn check(&self, ip: IpAddr, now: SystemTime) -> bool {
        if self.capacity == 0 {
            return true;
        }

        let mut windows = self.windows.lock().expect("rate limiter lock poisoned");
        windows.retain(|_, window| !window.is_expired(now, self.window));

        let window = windows.entry(ip).or_insert(RateLimitWindow {
            started_at: now,
            count: 0,
        });

        if now
            .duration_since(window.started_at)
            .map_or(true, |elapsed| elapsed >= self.window)
        {
            window.started_at = now;
            window.count = 0;
        }

        if window.count >= self.capacity {
            return false;
        }

        window.count += 1;
        true
    }

    pub fn bucket_count(&self) -> usize {
        self.windows
            .lock()
            .expect("rate limiter lock poisoned")
            .len()
    }
}

impl RateLimitWindow {
    fn is_expired(&self, now: SystemTime, window: Duration) -> bool {
        now.duration_since(self.started_at)
            .map_or(true, |elapsed| elapsed >= window)
    }
}
