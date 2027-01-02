use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lru::LruCache;
use merle_photo::MerleImage;

/// Decoded images, shared with the viewer so showing one never copies it.
pub(crate) struct MerleCache {
    loaded_items: LruCache<PathBuf, Arc<MerleImage>>,
}

impl MerleCache {
    pub(crate) fn new(capacity: NonZeroUsize) -> Self {
        Self { loaded_items: LruCache::new(capacity) }
    }

    /// Looks up `path` and marks it most recently used.
    pub(crate) fn get(&mut self, path: &Path) -> Option<Arc<MerleImage>> {
        self.loaded_items.get(path).cloned()
    }

    /// Checks for `path` without touching the LRU order.
    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.loaded_items.contains(path)
    }

    /// Marks `path` most recently used, if it is cached.
    pub(crate) fn promote(&mut self, path: &Path) {
        self.loaded_items.promote(path);
    }

    /// Stores `image` unless `path` is already cached (a duplicate decode),
    /// and returns the cached entry either way.
    pub(crate) fn insert(&mut self, path: PathBuf, image: MerleImage) -> Arc<MerleImage> {
        Arc::clone(self.loaded_items.get_or_insert(path, || Arc::new(image)))
    }

    /// Like [`insert`](Self::insert), but leaves `path` least recently used,
    /// so it is the next entry to be evicted.
    pub(crate) fn insert_demoted(&mut self, path: &Path, image: MerleImage) -> Arc<MerleImage> {
        let image = self.insert(path.to_owned(), image);
        self.loaded_items.demote(path);
        image
    }
}
