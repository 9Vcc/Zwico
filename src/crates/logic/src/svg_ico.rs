//! SVG 转 ICO：用 resvg 光栅化 SVG 为多尺寸 PNG，再按 Vista+ 的「PNG 内嵌」形式打包。
//!
//! ICO 结构：`ICONDIR(6B) + ICONDIRENTRY×N(16B each) + PNG 数据`；
//! 宽高字段各 1 字节，256 用 0 表示。单尺寸上限 256。
//!
//! 相对 Tauri 版（前端 Canvas 光栅化）：改为 Rust 侧直接调用 GPUI 同款的 resvg，
//! 不再依赖 WebView 的 Canvas，预览与转换共用同一套解析结果。

use resvg::tiny_skia;
use resvg::usvg;

use crate::text::encoded;

/// 可选输出尺寸（像素）
pub const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// 解析 SVG 文本（空内容 / 非法 SVG 返回 i18n key）
fn parse_svg(svg: &str) -> Result<usvg::Tree, String> {
    if svg.trim().is_empty() {
        return Err("svg.err.empty".to_string());
    }
    let options = usvg::Options::default();
    usvg::Tree::from_str(svg, &options).map_err(|_| "svg.err.parse".to_string())
}

fn tree_size(tree: &usvg::Tree) -> Result<(f32, f32), String> {
    let width = tree.size().width();
    let height = tree.size().height();
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err("svg.err.parse".to_string());
    }
    Ok((width, height))
}

/// 光栅化 SVG 为指定尺寸的 PNG 字节（等比铺满方形，与旧 Canvas `drawImage(img,0,0,size,size)` 一致）
pub fn rasterize_svg(svg: &str, size: u32) -> Result<Vec<u8>, String> {
    let size = size.clamp(1, 256);
    let tree = parse_svg(svg)?;
    let (width, height) = tree_size(&tree)?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)
        .ok_or_else(|| encoded("svg.err.encode", &[]))?;
    let scale_x = size as f32 / width;
    let scale_y = size as f32 / height;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale_x, scale_y),
        &mut pixmap.as_mut(),
    );
    pixmap
        .encode_png()
        .map_err(|_| encoded("svg.err.encode", &[]))
}

/// 把若干尺寸的 PNG 打包成 ICO
pub fn pack_ico(entries: &[(u32, Vec<u8>)]) -> Result<Vec<u8>, String> {
    if entries.is_empty() {
        return Err("svg.err.size".to_string());
    }
    let header_size = 6 + entries.len() * 16;
    let payload_size: usize = entries.iter().map(|(_, png)| png.len()).sum();
    let mut out = Vec::with_capacity(header_size + payload_size);

    out.extend_from_slice(&0u16.to_le_bytes()); // 保留位
    out.extend_from_slice(&1u16.to_le_bytes()); // 类型：1 = 图标
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes()); // 图像数量

    let mut offset = header_size as u32;
    for (size, png) in entries {
        let dimension = if *size >= 256 { 0u8 } else { *size as u8 }; // 0 表示 256
        out.push(dimension);
        out.push(dimension);
        out.push(0); // 调色板颜色数（真彩为 0）
        out.push(0); // 保留位
        out.extend_from_slice(&1u16.to_le_bytes()); // 色彩平面
        out.extend_from_slice(&32u16.to_le_bytes()); // 位深
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in entries {
        out.extend_from_slice(png);
    }
    Ok(out)
}

/// 由所选尺寸生成完整 ICO 字节（尺寸去重并升序）
pub fn build_ico(svg: &str, sizes: &[u32]) -> Result<Vec<u8>, String> {
    let mut sorted: Vec<u32> = sizes.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.is_empty() {
        return Err("svg.err.size".to_string());
    }
    let mut entries: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sorted.len());
    for size in sorted {
        entries.push((size, rasterize_svg(svg, size)?));
    }
    pack_ico(&entries)
}

/// 对话框预览：把 SVG 渲染成最长边不超过 `max` 的 RGBA（非预乘）位图
///
/// 返回（宽、高、RGBA 像素）。按 CSS `<img max-width/max-height>` 语义：
/// 只缩小不放大（超出 max 才缩放）。
pub fn render_preview(svg: &str, max: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let tree = parse_svg(svg)?;
    let (width, height) = tree_size(&tree)?;
    let max = max.max(1) as f32;
    let scale = (max / width).min(max / height).min(1.0);
    let out_width = ((width * scale).round() as u32).max(1);
    let out_height = ((height * scale).round() as u32).max(1);
    let mut pixmap = tiny_skia::Pixmap::new(out_width, out_height)
        .ok_or_else(|| encoded("svg.err.encode", &[]))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia 是预乘 alpha；转成直通 alpha 供 GPUI 纹理使用
    let mut data = pixmap.take();
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((*channel as u32 * 255 + alpha as u32 / 2) / alpha as u32).min(255) as u8;
            }
        }
    }
    Ok((out_width, out_height, data))
}

/// 人类可读的字节数（B / KB / MB）
pub fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / 1024.0 / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#ff0000"/></svg>"##;

    #[test]
    fn builds_valid_ico_container() {
        let ico = build_ico(SAMPLE, &[16, 32]).unwrap();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(ico[6], 16);
        assert_eq!(ico[7], 16);
        // 第二项：32×32
        let second = 6 + 16;
        assert_eq!(ico[second], 32);
        assert_eq!(ico[second + 1], 32);
        // 第一项载荷是合法 PNG（魔数）
        let offset = u32::from_le_bytes(ico[18..22].try_into().unwrap()) as usize;
        assert_eq!(&ico[offset..offset + 8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(offset, 6 + 2 * 16);
    }

    #[test]
    fn ico_256_uses_zero_dimension() {
        let ico = build_ico(SAMPLE, &[256]).unwrap();
        assert_eq!(&ico[6..8], &[0, 0]);
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(build_ico("", &[16]).unwrap_err(), "svg.err.empty");
        assert_eq!(build_ico("not svg", &[16]).unwrap_err(), "svg.err.parse");
        assert_eq!(build_ico(SAMPLE, &[]).unwrap_err(), "svg.err.size");
        assert_eq!(pack_ico(&[]).unwrap_err(), "svg.err.size");
    }

    #[test]
    fn preview_scales_down_keeps_integer_colors() {
        let (width, height, data) = render_preview(SAMPLE, 100).unwrap();
        assert_eq!((width, height), (16, 16));
        assert_eq!(data.len(), 16 * 16 * 4);
        // 纯红矩形
        assert_eq!(&data[..4], &[255, 0, 0, 255]);
    }

    /// 端到端：本模块生成的 ICO 必须能被系统图标 API 读回
    #[test]
    fn generated_ico_is_readable_by_system() {
        let png = rasterize_svg(SAMPLE, 16).unwrap();
        let ico = pack_ico(&[(16, png)]).unwrap();
        let path = std::env::temp_dir().join("zwico-svg-ico-e2e.ico");
        std::fs::write(&path, &ico).expect("write temp ico");
        let value = format!("\"{}\",0", path.display());
        let rendered = crate::iconrender::render_icon(&value, 16);
        let _ = std::fs::remove_file(&path);
        assert!(rendered.is_some(), "system must read the generated ICO");
    }

    #[test]
    fn human_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(1536 * 1024), "1.50 MB");
    }
}
