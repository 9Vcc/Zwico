//! 位图辅助：把像素缓冲转成 GPUI 的 `RenderImage` 纹理。
//!
//! GPUI 的纹理按 BGRA 字节序组织：GDI 取出的图标正好是 BGRA（直接上传），
//! resvg 渲染的 SVG 预览是 RGBA（交换通道后上传）。

use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, RgbaImage};

/// 由 BGRA 像素（straight alpha）构造纹理
pub fn image_from_bgra(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new([Frame::new(buffer)])))
}

/// 由 RGBA 像素（straight alpha）构造纹理（内部交换 R/B）
pub fn image_from_rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Option<Arc<RenderImage>> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    image_from_bgra(width, height, rgba)
}
