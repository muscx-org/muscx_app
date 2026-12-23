pub use muscx_core::artwork::{ArtworkRequests, ImageFormat, cover_color, image_format};

pub fn gpui_image_format(bytes: &[u8]) -> Option<gpui::ImageFormat> {
    image_format(bytes).map(|format| match format {
        ImageFormat::Png => gpui::ImageFormat::Png,
        ImageFormat::Jpeg => gpui::ImageFormat::Jpeg,
        ImageFormat::Webp => gpui::ImageFormat::Webp,
        ImageFormat::Gif => gpui::ImageFormat::Gif,
        ImageFormat::Bmp => gpui::ImageFormat::Bmp,
        ImageFormat::Tiff => gpui::ImageFormat::Tiff,
    })
}
