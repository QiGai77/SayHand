//! A short-lived in-memory cache of encodings of the exact same immutable frame.
//! Weak ownership prevents pointer-address reuse and mutable access to a cached
//! frame. Different sizes, qualities, or red-cross overlays never share bytes.
use std::{collections::VecDeque, sync::{Arc, Mutex, OnceLock, Weak}, time::{Duration, Instant}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub size: (u32, u32),
    pub quality: u8,
    pub cross: Option<(i32, i32)>,
}

type Encoded = Arc<OnceLock<Result<Arc<str>, String>>>;
struct Entry<F> {
    owner: Weak<F>,
    key: Key,
    made: Instant,
    value: Encoded,
}

pub struct Cache<F>(Mutex<VecDeque<Entry<F>>>);
impl<F> Default for Cache<F> {
    fn default() -> Self { Self(Mutex::new(VecDeque::new())) }
}

impl<F> Cache<F> {
    pub fn clear(&self) { self.0.lock().unwrap().clear(); }

    // Encode once for simultaneous requests; independent frames are not blocked
    // by the mutex while their resizing and JPEG encoding runs.
    pub fn get(&self, frame: &Arc<F>, key: Key, encode: impl FnOnce() -> Result<String, String>) -> Result<(String, bool), String> {
        let value = {
            let mut entries = self.0.lock().unwrap();
            entries.retain(|e| e.owner.strong_count() > 0 && e.made.elapsed() < Duration::from_secs(4));
            let owner = Arc::downgrade(frame);
            if let Some(e) = entries.iter().find(|e| e.owner.ptr_eq(&owner) && e.key == key) {
                e.value.clone()
            } else {
                while entries.len() >= 3 { entries.pop_front(); }
                let value = Arc::new(OnceLock::new());
                entries.push_back(Entry { owner, key, made: Instant::now(), value: value.clone() });
                value
            }
        };
        let mut encoded = false;
        let result = value.get_or_init(|| { encoded = true; encode().map(Arc::from) });
        match result {
            Ok(s) => Ok((s.to_string(), !encoded)),
            Err(e) => {
                self.0.lock().unwrap().retain(|entry| !Arc::ptr_eq(&entry.value, &value));
                Err(e.clone())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key() -> Key { Key { size: (800, 600), quality: 85, cross: None } }
    #[test]
    fn exact_frame_and_settings_only() {
        let c = Cache::default();
        let a = Arc::new(1);
        assert_eq!(c.get(&a, key(), || Ok("one".into())).unwrap(), ("one".into(), false));
        assert_eq!(c.get(&a, key(), || panic!("encoded twice")).unwrap(), ("one".into(), true));
        for k in [Key { quality: 90, ..key() }, Key { cross: Some((1,2)), ..key() }, Key { size: (500,300), ..key() }] {
            assert!(!c.get(&a, k, || Ok("different".into())).unwrap().1);
        }
        let b = Arc::new(1);
        assert!(!c.get(&b, key(), || Ok("new frame".into())).unwrap().1);
        c.clear();
        assert!(!c.get(&b, key(), || Ok("cleared".into())).unwrap().1);
    }
    /// Optional local performance benchmark; no provider, screenshot or input.
    /// cargo test --release --bin sayhand benchmark_same_frame_encoding -- --ignored --nocapture
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn benchmark_same_frame_encoding() {
        let (w, h) = (1920usize, 1080usize);
        let mut pixels = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                pixels[i] = ((x / 7 + y / 11) % 256) as u8;
                pixels[i + 1] = ((x / 11 + y / 5) % 256) as u8;
                pixels[i + 2] = ((x + y / 3) % 256) as u8;
                pixels[i + 3] = 255;
            }
        }
        let frame = Arc::new(pixels);
        let encode = || crate::frame::encode(&frame, (w as u32, h as u32), 85)
            .map(|j| crate::vision::data_url(&j)).map_err(|e| e.to_string());
        let reference = encode().unwrap();
        let k = Key { size: (w as u32, h as u32), quality: 85, cross: None };
        let (mut baseline, mut cached) = (Vec::new(), Vec::new());
        for _ in 0..5 {
            let t = Instant::now();
            for _ in 0..8 { assert_eq!(encode().unwrap(), reference); }
            baseline.push(t.elapsed().as_secs_f64() * 1000.0);
            let c = Cache::default();
            let mut hits = 0;
            let t = Instant::now();
            for _ in 0..8 {
                let (v, hit) = c.get(&frame, k, encode).unwrap();
                assert_eq!(v, reference);
                hits += hit as usize;
            }
            cached.push(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(hits, 7);
        }
        baseline.sort_by(f64::total_cmp);
        cached.sort_by(f64::total_cmp);
        println!("8 identical encodings, median of 5: {:.2} ms -> {:.2} ms, {:.1}% saved; exact byte equality",
            baseline[2], cached[2], (1.0 - cached[2] / baseline[2]) * 100.0);
    }

    #[test]
    fn concurrent_requests_encode_once_and_errors_retry() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let c = Arc::new(Cache::default());
        let value = Arc::new(1);
        let count = Arc::new(AtomicUsize::new(0));
        std::thread::scope(|s| {
            for _ in 0..8 {
                let (c, value, count) = (c.clone(), value.clone(), count.clone());
                s.spawn(move || {
                    let r = c.get(&value, key(), || {
                        count.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(15));
                        Ok("image".into())
                    }).unwrap();
                    assert_eq!(r.0, "image");
                });
            }
        });
        assert_eq!(count.load(Ordering::SeqCst), 1);
        c.clear();
        assert!(c.get(&value, key(), || Err("failure".into())).is_err());
        assert_eq!(c.get(&value, key(), || Ok("retry".into())).unwrap(), ("retry".into(), false));
    }
}
