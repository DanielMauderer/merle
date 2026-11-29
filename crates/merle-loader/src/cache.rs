use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use lru::LruCache;
use merle_photo::MerleImage;

pub(crate) struct MerleCache {
    loaded_items: LruCache<PathBuf, MerleImage>,
}

impl MerleCache {
    pub(crate) fn new(cache_size: usize) -> Self {
        Self { loaded_items: LruCache::new(NonZeroUsize::new(cache_size).unwrap()) }
    }

    /// Looks up `path` and marks it most recently used.
    pub(crate) fn get(&mut self, path: &Path) -> Option<&MerleImage> {
        self.loaded_items.get(path)
    }

    /// Checks for `path` without touching the LRU order.
    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.loaded_items.contains(path)
    }

    /// Stores `image` unless `path` is already cached (a duplicate decode),
    /// and returns the cached entry either way.
    pub(crate) fn insert(&mut self, path: PathBuf, image: MerleImage) -> &MerleImage {
        self.loaded_items.get_or_insert(path, || image)
    }
}
