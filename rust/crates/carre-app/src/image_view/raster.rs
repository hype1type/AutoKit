//! `CarreApp` 里「raster」这一块（从 image_view.rs 拆出）。
//!
//! 只是搬家：逻辑一字未改，免得一个文件里堆几千行。

use super::*;

impl RasterCache {
    pub(crate) fn get(&mut self, key: &RasterKey) -> Option<Arc<RgbaImage>> {
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(pos);
        let image = entry.1.clone();
        self.entries.push(entry); // 挪到末尾 = 最近用过
        Some(image)
    }

    pub(crate) fn insert(&mut self, key: RasterKey, image: Arc<RgbaImage>) {
        let size = (image.width() as usize) * (image.height() as usize) * 4;
        self.entries.retain(|(k, _)| k != &key);
        self.entries.push((key, image));
        self.bytes += size;
        while self.bytes > RASTER_CACHE_BYTES && self.entries.len() > 1 {
            let (_, dropped) = self.entries.remove(0);
            self.bytes = self
                .bytes
                .saturating_sub((dropped.width() as usize) * (dropped.height() as usize) * 4);
        }
    }
}
