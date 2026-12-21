//! A decoded picture that can be shared between threads.
use image::RgbaImage;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

#[derive(Clone)]
pub struct Pic { pub key: usize, pub img: Arc<RgbaImage> }
impl Pic {
    pub fn read(data: &[u8]) -> Option<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let img = image::load_from_memory_with_format(data, image::ImageFormat::Png).ok()?.to_rgba8();
        Some(Self { key: NEXT.fetch_add(1, Ordering::Relaxed), img: Arc::new(img) })
    }
}
impl std::fmt::Debug for Pic { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Pic {}", self.key) } }
