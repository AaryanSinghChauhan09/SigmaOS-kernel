use std::boxed::Box;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;
// SigmaOS Screenshot Tool
// OOP-based screenshot capture with multiple modes and formats

use crate::klib::path::PathBuf;

/// Screenshot mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenshotMode {
    FullScreen,
    Window,
    Region,
    Selection,
}

/// Image format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
    Bmp,
}

/// Capture region
#[derive(Debug, Clone)]
pub struct CaptureRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Screenshot config
#[derive(Debug, Clone)]
pub struct ScreenshotConfig {
    pub mode: ScreenshotMode,
    pub format: ImageFormat,
    pub quality: u8,
    pub region: Option<CaptureRegion>,
    pub include_cursor: bool,
    pub delay_seconds: u32,
    pub output_path: PathBuf,
}

/// Screenshot result
#[derive(Debug, Clone)]
pub struct ScreenshotResult {
    pub success: bool,
    pub output_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub capture_time_ms: u64,
}

/// OOP trait for screenshot backends
pub trait ScreenshotBackend {
    /// Capture screenshot
    fn capture(&mut self, config: &ScreenshotConfig) -> Result<ScreenshotResult, ScreenshotError>;
    /// Get backend name
    fn name(&self) -> &str;
}

/// Runs a capture tool and builds a result from the real output file.
fn run_capture(
    program: &str,
    args: &[String],
    config: &ScreenshotConfig,
) -> Result<ScreenshotResult, ScreenshotError> {
    let start = std::time::Instant::now();
    let out = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|e| ScreenshotError::BackendError(format!("{program}: {e}")))?;
    if !out.status.success() {
        return Err(ScreenshotError::CaptureFailed(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let out_str = config.output_path.to_string_lossy();
    let path = std::path::Path::new(&out_str);
    let meta = std::fs::metadata(path)
        .map_err(|e| ScreenshotError::SaveFailed(format!("output missing: {e}")))?;
    if meta.len() == 0 {
        return Err(ScreenshotError::SaveFailed("empty screenshot".to_string()));
    }
    let (width, height) = image_dimensions(path).unwrap_or((0, 0));
    Ok(ScreenshotResult {
        success: true,
        output_path: config.output_path.clone(),
        width,
        height,
        file_size_bytes: meta.len(),
        capture_time_ms: start.elapsed().as_millis() as u64,
    })
}

/// Best-effort pixel dimensions from PNG IHDR / BMP header.
fn image_dimensions(path: &std::path::Path) -> Option<(u32, u32)> {
    let data = std::fs::read(path).ok()?;
    if data.len() > 24 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes(data[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(data[20..24].try_into().ok()?);
        return Some((w, h));
    }
    if data.len() > 26 && &data[0..2] == b"BM" {
        let w = u32::from_le_bytes(data[18..22].try_into().ok()?);
        let h = u32::from_le_bytes(data[22..26].try_into().ok()?);
        return Some((w, h));
    }
    None
}

fn output_arg(config: &ScreenshotConfig) -> String {
    config.output_path.to_string_lossy()
}

fn region_arg_x11(region: &CaptureRegion) -> String {
    format!(
        "{},{}x{},{}",
        region.x, region.y, region.width, region.height
    )
}

/// X11 screenshot backend — uses `scrot` or `maim` on the running X server.
pub struct X11Backend;

impl ScreenshotBackend for X11Backend {
    fn capture(&mut self, config: &ScreenshotConfig) -> Result<ScreenshotResult, ScreenshotError> {
        let start = std::time::Instant::now();
        let out = output_arg(config);
        let region = config.region.as_ref();
        // scrot: -a x,y,w,h ; maim: -g x,y,w,h
        let try_scrot = std::process::Command::new("scrot")
            .arg("--overwrite")
            .args(
                region
                    .map(|r| {
                        vec![
                            "-a".to_string(),
                            format!("{},{},{},{}", r.x, r.y, r.width, r.height),
                        ]
                    })
                    .unwrap_or_default(),
            )
            .arg(&out)
            .output();
        if let Ok(res) = try_scrot {
            if res.status.success() {
                return finish_capture(config, start.elapsed());
            }
        }
        let mut args: Vec<String> = Vec::new();
        if let Some(r) = region {
            args.push("-g".to_string());
            args.push(region_arg_x11(r));
        }
        args.push(out);
        run_capture("maim", &args, config).map_err(|_| {
            ScreenshotError::BackendError(
                "no X11 capture tool found (install scrot or maim)".to_string(),
            )
        })
    }

    fn name(&self) -> &str {
        "X11"
    }
}

fn finish_capture(
    config: &ScreenshotConfig,
    elapsed: std::time::Duration,
) -> Result<ScreenshotResult, ScreenshotError> {
    let out_str = config.output_path.to_string_lossy();
    let path = std::path::Path::new(&out_str);
    let meta = std::fs::metadata(path)
        .map_err(|e| ScreenshotError::SaveFailed(format!("output missing: {e}")))?;
    let (width, height) = image_dimensions(path).unwrap_or((0, 0));
    Ok(ScreenshotResult {
        success: true,
        output_path: config.output_path.clone(),
        width,
        height,
        file_size_bytes: meta.len(),
        capture_time_ms: elapsed.as_millis() as u64,
    })
}

/// Wayland screenshot backend — uses `grim` (wlroots compositors).
pub struct WaylandBackend;

impl ScreenshotBackend for WaylandBackend {
    fn capture(&mut self, config: &ScreenshotConfig) -> Result<ScreenshotResult, ScreenshotError> {
        let out = output_arg(config);
        let mut args: Vec<String> = Vec::new();
        if let Some(r) = config.region.as_ref() {
            args.push("-g".to_string());
            args.push(format!("{},{} {}x{}", r.x, r.y, r.width, r.height));
        }
        args.push(out);
        run_capture("grim", &args, config).map_err(|_| {
            ScreenshotError::BackendError(
                "grim not available (wlroots compositor required)".to_string(),
            )
        })
    }

    fn name(&self) -> &str {
        "Wayland"
    }
}

/// macOS screenshot backend — uses `screencapture`.
pub struct MacOsBackend;

impl ScreenshotBackend for MacOsBackend {
    fn capture(&mut self, config: &ScreenshotConfig) -> Result<ScreenshotResult, ScreenshotError> {
        let out = output_arg(config);
        let args = vec!["-x".to_string(), out];
        run_capture("screencapture", &args, config)
            .map_err(|_| ScreenshotError::BackendError("screencapture failed".to_string()))
    }

    fn name(&self) -> &str {
        "macOS"
    }
}

/// Windows screenshot backend — uses PowerShell screen capture.
pub struct WindowsBackend;

impl ScreenshotBackend for WindowsBackend {
    fn capture(&mut self, config: &ScreenshotConfig) -> Result<ScreenshotResult, ScreenshotError> {
        let out = output_arg(config).replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
             $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; \
             $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; \
             $g=[System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); \
             $bmp.Save('{out}'); $g.Dispose(); $bmp.Dispose()"
        );
        let args = vec!["-NoProfile".to_string(), "-Command".to_string(), script];
        run_capture("powershell", &args, config)
            .map_err(|_| ScreenshotError::BackendError("PowerShell capture failed".to_string()))
    }

    fn name(&self) -> &str {
        "Windows"
    }
}

/// OOP-based Screenshot Tool
pub struct ScreenshotTool {
    backend: Box<dyn ScreenshotBackend>,
    recent_screenshots: Vec<ScreenshotResult>,
    max_recent: usize,
}

impl ScreenshotTool {
    pub fn new(backend: Box<dyn ScreenshotBackend>) -> Self {
        Self {
            backend,
            recent_screenshots: Vec::new(),
            max_recent: 10,
        }
    }

    /// Set max recent screenshots
    pub fn with_max_recent(mut self, max: usize) -> Self {
        self.max_recent = max;
        self
    }

    /// Capture screenshot
    pub fn capture(
        &mut self,
        config: ScreenshotConfig,
    ) -> Result<ScreenshotResult, ScreenshotError> {
        let result = self.backend.capture(&config)?;

        if result.success {
            self.recent_screenshots.push(result.clone());
            if self.recent_screenshots.len() > self.max_recent {
                self.recent_screenshots.remove(0);
            }
        }

        Ok(result)
    }

    /// Quick capture (full screen, PNG)
    pub fn quick_capture(
        &mut self,
        output_path: PathBuf,
    ) -> Result<ScreenshotResult, ScreenshotError> {
        let config = ScreenshotConfig {
            mode: ScreenshotMode::FullScreen,
            format: ImageFormat::Png,
            quality: 90,
            region: None,
            include_cursor: false,
            delay_seconds: 0,
            output_path,
        };
        self.capture(config)
    }

    /// Capture window
    pub fn capture_window(
        &mut self,
        output_path: PathBuf,
    ) -> Result<ScreenshotResult, ScreenshotError> {
        let config = ScreenshotConfig {
            mode: ScreenshotMode::Window,
            format: ImageFormat::Png,
            quality: 90,
            region: None,
            include_cursor: false,
            delay_seconds: 0,
            output_path,
        };
        self.capture(config)
    }

    /// Capture region
    pub fn capture_region(
        &mut self,
        region: CaptureRegion,
        output_path: PathBuf,
    ) -> Result<ScreenshotResult, ScreenshotError> {
        let config = ScreenshotConfig {
            mode: ScreenshotMode::Region,
            format: ImageFormat::Png,
            quality: 90,
            region: Some(region),
            include_cursor: false,
            delay_seconds: 0,
            output_path,
        };
        self.capture(config)
    }

    /// Get recent screenshots
    pub fn recent_screenshots(&self) -> &[ScreenshotResult] {
        &self.recent_screenshots
    }

    /// Clear recent screenshots
    pub fn clear_recent(&mut self) {
        self.recent_screenshots.clear();
    }

    /// Get backend name
    pub fn backend_name(&self) -> &str {
        self.backend.name()
    }
}

impl Default for ScreenshotTool {
    fn default() -> Self {
        #[cfg(target_os = "linux")]
        let backend: Box<dyn ScreenshotBackend> = Box::new(X11Backend);

        #[cfg(target_os = "macos")]
        let backend: Box<dyn ScreenshotBackend> = Box::new(MacOsBackend);

        #[cfg(target_os = "windows")]
        let backend: Box<dyn ScreenshotBackend> = Box::new(WindowsBackend);

        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let backend: Box<dyn ScreenshotBackend> = Box::new(X11Backend);

        Self::new(backend).with_max_recent(10)
    }
}

/// Vector annotation element types
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationType {
    Rectangle,
    Arrow,
    Highlight,
    BlurPixelate,
    Text(String),
    StepSticker(u32), // Auto-incrementing step circle
}

/// Annotation object
#[derive(Debug, Clone)]
pub struct VectorAnnotation {
    pub annotation_type: AnnotationType,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Specialized annotator & vector editing engine
pub struct AnnotationEngine {
    pub annotations: Vec<VectorAnnotation>,
    pub current_step: u32,
}

impl AnnotationEngine {
    pub fn new() -> Self {
        Self {
            annotations: Vec::new(),
            current_step: 1,
        }
    }

    pub fn draw_rectangle(&mut self, x: u32, y: u32, w: u32, h: u32) {
        self.annotations.push(VectorAnnotation {
            annotation_type: AnnotationType::Rectangle,
            x,
            y,
            width: w,
            height: h,
        });
    }

    pub fn draw_arrow(&mut self, x: u32, y: u32, length: u32) {
        self.annotations.push(VectorAnnotation {
            annotation_type: AnnotationType::Arrow,
            x,
            y,
            width: length,
            height: 10, // constant thickness
        });
    }

    pub fn add_blur_redaction(&mut self, x: u32, y: u32, w: u32, h: u32) {
        self.annotations.push(VectorAnnotation {
            annotation_type: AnnotationType::BlurPixelate,
            x,
            y,
            width: w,
            height: h,
        });
    }

    pub fn add_step_number_sticker(&mut self, x: u32, y: u32) -> u32 {
        let step = self.current_step;
        self.annotations.push(VectorAnnotation {
            annotation_type: AnnotationType::StepSticker(step),
            x,
            y,
            width: 24, // sticker diameter
            height: 24,
        });
        self.current_step += 1;
        step
    }
}

/// OCR engine — delegates text extraction to `tesseract` on the real
/// screenshot file. When a region is given and ImageMagick `convert` is
/// available, the region is cropped first; otherwise the full image is OCR'd.
pub struct OcrEngine {
    pub is_model_loaded: bool,
}

impl OcrEngine {
    pub fn new() -> Self {
        Self {
            is_model_loaded: true,
        }
    }

    pub fn extract_text_from_region(
        &self,
        result: &ScreenshotResult,
        region: &CaptureRegion,
    ) -> Result<String, ScreenshotError> {
        if region.width == 0 || region.height == 0 {
            return Err(ScreenshotError::InvalidRegion(
                "Target area cannot be empty".to_string(),
            ));
        }

        let src = result.output_path.to_string_lossy();
        if !std::path::Path::new(&src).is_file() {
            return Err(ScreenshotError::SaveFailed(format!(
                "screenshot file missing: {src}"
            )));
        }

        // Crop to the requested region when ImageMagick is available.
        let ocr_input = if std::process::Command::new("convert")
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let cropped =
                std::env::temp_dir().join(format!("sigmaos-ocr-{}.png", std::process::id()));
            let crop = format!(
                "{}x{}+{}+{}",
                region.width, region.height, region.x, region.y
            );
            let ok = std::process::Command::new("convert")
                .args([
                    &src,
                    "-crop",
                    &crop,
                    "+repage",
                    cropped.to_str().unwrap_or("/tmp/ocr.png"),
                ])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if ok {
                cropped.to_string_lossy().into_owned()
            } else {
                src
            }
        } else {
            src
        };

        let out = std::process::Command::new("tesseract")
            .args([&ocr_input, "stdout"])
            .output()
            .map_err(|e| ScreenshotError::BackendError(format!("tesseract: {e}")))?;
        if !out.status.success() {
            return Err(ScreenshotError::BackendError(format!(
                "tesseract failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            return Err(ScreenshotError::CaptureFailed(
                "no text detected in region".to_string(),
            ));
        }
        Ok(text)
    }
}

/// Screenshot errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenshotError {
    CaptureFailed(String),
    InvalidRegion(String),
    SaveFailed(String),
    BackendError(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_screenshot_config() {
        let config = ScreenshotConfig {
            mode: ScreenshotMode::FullScreen,
            format: ImageFormat::Png,
            quality: 90,
            region: None,
            include_cursor: false,
            delay_seconds: 0,
            output_path: PathBuf::from("/test/screenshot.png"),
        };
        assert_eq!(config.mode, ScreenshotMode::FullScreen);
    }

    #[test]
    fn test_x11_backend() {
        let backend = X11Backend;
        assert_eq!(backend.name(), "X11");
    }

    #[test]
    fn test_wayland_backend() {
        let backend = WaylandBackend;
        assert_eq!(backend.name(), "Wayland");
    }

    #[test]
    fn test_macos_backend() {
        let backend = MacOsBackend;
        assert_eq!(backend.name(), "macOS");
    }

    #[test]
    fn test_windows_backend() {
        let backend = WindowsBackend;
        assert_eq!(backend.name(), "Windows");
    }

    #[test]
    fn test_screenshot_tool() {
        let tool = ScreenshotTool::new(Box::new(X11Backend));
        assert_eq!(tool.backend_name(), "X11");
    }

    /// Test backend that writes a real minimal PNG so capture plumbing
    /// (file check, size, dimensions) is exercised without a display.
    struct FakeBackend;

    impl ScreenshotBackend for FakeBackend {
        fn capture(
            &mut self,
            config: &ScreenshotConfig,
        ) -> Result<ScreenshotResult, ScreenshotError> {
            // 1x1 PNG (real, decodable).
            let png: &[u8] = &[
                0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
                0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
                0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
                0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x5B, 0x0B, 0x56,
                0x82, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
            ];
            std::fs::write(config.output_path.to_string_lossy(), &png)
                .map_err(|e| ScreenshotError::SaveFailed(e.to_string()))?;
            let meta = std::fs::metadata(config.output_path.to_string_lossy())
                .map_err(|e| ScreenshotError::SaveFailed(e.to_string()))?;
            Ok(ScreenshotResult {
                success: true,
                output_path: config.output_path.clone(),
                width: 1,
                height: 1,
                file_size_bytes: meta.len(),
                capture_time_ms: 1,
            })
        }

        fn name(&self) -> &str {
            "Fake"
        }
    }

    #[test]
    fn test_quick_capture() {
        let mut tool = ScreenshotTool::new(Box::new(FakeBackend));
        let result = tool
            .quick_capture(PathBuf::from("/tmp/sigmaos-test-shot.png"))
            .unwrap();
        assert!(result.success);
        assert!(result.file_size_bytes > 0);
        let _ = std::fs::remove_file("/tmp/sigmaos-test-shot.png");
    }

    #[test]
    fn test_capture_region() {
        let mut tool = ScreenshotTool::new(Box::new(FakeBackend));
        let region = CaptureRegion {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        let result = tool
            .capture_region(region, PathBuf::from("/tmp/sigmaos-test-region.png"))
            .unwrap();
        assert!(result.success);
        let _ = std::fs::remove_file("/tmp/sigmaos-test-region.png");
    }

    #[test]
    fn test_x11_capture_without_display_is_error() {
        // Headless CI: no X server -> honest error, not a fake success.
        let mut backend = X11Backend;
        let config = ScreenshotConfig {
            mode: ScreenshotMode::FullScreen,
            format: ImageFormat::Png,
            quality: 90,
            region: None,
            include_cursor: false,
            delay_seconds: 0,
            output_path: PathBuf::from("/tmp/sigmaos-no-display.png"),
        };
        assert!(backend.capture(&config).is_err());
    }

    #[test]
    fn test_annotation_engine_features() {
        let mut annotator = AnnotationEngine::new();
        annotator.draw_rectangle(10, 10, 100, 200);
        annotator.draw_arrow(50, 50, 80);
        annotator.add_blur_redaction(300, 100, 120, 40);

        let step1 = annotator.add_step_number_sticker(150, 150);
        let step2 = annotator.add_step_number_sticker(250, 250);

        assert_eq!(annotator.annotations.len(), 5);
        assert_eq!(step1, 1);
        assert_eq!(step2, 2);
        assert_eq!(
            annotator.annotations[4].annotation_type,
            AnnotationType::StepSticker(2)
        );
    }

    #[test]
    fn test_screenshot_ocr_engine() {
        let ocr = OcrEngine::new();
        let result = ScreenshotResult {
            success: true,
            output_path: PathBuf::from("/nonexistent/shot.png"),
            width: 1024,
            height: 768,
            file_size_bytes: 512 * 1024,
            capture_time_ms: 20,
        };

        let empty_region = CaptureRegion {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        assert!(ocr
            .extract_text_from_region(&result, &empty_region)
            .is_err());

        // Missing screenshot file must error honestly.
        let region = CaptureRegion {
            x: 50,
            y: 50,
            width: 200,
            height: 200,
        };
        assert!(matches!(
            ocr.extract_text_from_region(&result, &region),
            Err(ScreenshotError::SaveFailed(_))
        ));
    }
}
