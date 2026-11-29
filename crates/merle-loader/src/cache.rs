use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use lru::LruCache;
use merle_photo::MerleImage;

use crate::LoaderError;

pub(crate) struct MerleCache {
    loaded_items: LruCache<PathBuf, MerleImage>,
}

impl MerleCache {
    pub(crate) fn new(cache_size: usize) -> Result<Self, LoaderError> {
        if let Some(cs) = NonZeroUsize::new(cache_size) {
            return Ok(Self { loaded_items: LruCache::new(cs) });
        }
        Err(LoaderError::CacheInit)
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
