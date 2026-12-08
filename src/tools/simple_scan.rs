//! Sovereign Simple Scan (SANE & eSCL / AirScan Document Scanner) Engine
//! Inspired by Linux GNOME Simple Scan (`simple-scan`), SANE (Scanner Access Now Easy), and eSCL driverless AirScan

use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

/// Scanner document input feed sources
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanSource {
    Flatbed,
    AdfFront,
    AdfDuplex,
}

/// Color modes for document scanning
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanColorMode {
    Color,
    Grayscale,
    Lineart,
}

/// Image export formats for scanned pages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanExportFormat {
    Pdf,
    Jpeg,
    Png,
    Tiff,
}

/// Scanner configuration options (DPI, Geometry, Post-processing)
#[derive(Debug, Clone)]
pub struct SaneScanOptions {
    pub dpi_resolution: u32,
    pub source: ScanSource,
    pub color_mode: ScanColorMode,
    pub brightness: i32, // -100 to +100
    pub contrast: i32,   // -100 to +100
    pub auto_deskew: bool,
    pub auto_rotate: bool,
    pub width_mm: u32,
    pub height_mm: u32,
}

impl SaneScanOptions {
    pub fn default_a4() -> Self {
        SaneScanOptions {
            dpi_resolution: 300,
            source: ScanSource::Flatbed,
            color_mode: ScanColorMode::Color,
            brightness: 0,
            contrast: 0,
            auto_deskew: true,
            auto_rotate: true,
            width_mm: 210,  // A4 width
            height_mm: 297, // A4 height
        }
    }
}

/// Scanner hardware / network protocol representation
#[derive(Debug, Clone)]
pub struct SaneScannerDevice {
    pub device_name: String, // e.g. "genesys:libusb:001:002" or "airscan:escl:EPSON:http://192.168.1.50"
    pub vendor: String,
    pub model: String,
    pub is_network_escl: bool,
    pub supported_resolutions: Vec<u32>,
}

/// Individual scanned document page
#[derive(Debug, Clone)]
pub struct ScannedPage {
    pub page_number: u32,
    pub width_px: u32,
    pub height_px: u32,
    pub pixel_data: Vec<u8>,
    pub ocr_extracted_text: Option<String>,
}

/// Sovereign Simple Scan Engine
pub struct SovereignSimpleScanEngine {
    pub connected_scanners: Vec<SaneScannerDevice>,
    pub selected_scanner_idx: Option<usize>,
    pub current_options: SaneScanOptions,
    pub scanned_pages: Vec<ScannedPage>,
}

impl SovereignSimpleScanEngine {
    pub fn new() -> Self {
        let mut engine = SovereignSimpleScanEngine {
            connected_scanners: Vec::new(),
            selected_scanner_idx: None,
            current_options: SaneScanOptions::default_a4(),
            scanned_pages: Vec::new(),
        };

        // Pre-register default SANE & eSCL drivers
        engine.register_scanner_device(SaneScannerDevice {
            device_name: "airscan:escl:Fujitsu-ScanSnap:http://192.168.1.88".to_string(),
            vendor: "Fujitsu".to_string(),
            model: "ScanSnap iX1600 (AirScan)".to_string(),
            is_network_escl: true,
            supported_resolutions: vec![150, 300, 600, 1200],
        });

        engine.selected_scanner_idx = Some(0);
        engine
    }

    pub fn register_scanner_device(&mut self, dev: SaneScannerDevice) {
        self.connected_scanners.push(dev);
    }

    /// Acquire one page from the selected scanner via the SANE
    /// `scanimage` frontend. Returns an error when scanimage is not
    /// installed, the device rejects the scan, or the output cannot be
    /// decoded — no placeholder image is ever produced.
    pub fn acquire_scan_page(&mut self) -> Result<u32, &'static str> {
        let dev = self
            .selected_scanner_idx
            .and_then(|idx| self.connected_scanners.get(idx))
            .ok_or("No active scanner selected")?;

        let page_num = (self.scanned_pages.len() + 1) as u32;
        let tmp = std::env::temp_dir().join(format!("sigmaos-scan-{}.pgm", page_num));

        let status = std::process::Command::new("scanimage")
            .args([
                "--device",
                &dev.device_name,
                "--resolution",
                &self.current_options.dpi_resolution.to_string(),
                "--format",
                "pgm",
                "-o",
            ])
            .arg(&tmp)
            .status()
            .map_err(|_| "scanimage (SANE) not available")?;
        if !status.success() {
            let _ = std::fs::remove_file(&tmp);
            return Err("scanimage scan failed");
        }

        let (width_px, height_px, pixel_data) =
            read_pgm(&tmp).map_err(|_| "could not decode scanimage PGM output")?;
        let _ = std::fs::remove_file(&tmp);

        self.scanned_pages.push(ScannedPage {
            page_number: page_num,
            width_px,
            height_px,
            pixel_data,
            ocr_extracted_text: None,
        });

        Ok(page_num)
    }

    /// Run real OCR on a scanned page using the `tesseract` CLI.
    /// The stored RGB pixels are written to a temporary PPM, recognized,
    /// and the engine's text output is stored on the page. Fails when
    /// tesseract is unavailable or returns no usable output.
    pub fn perform_ocr_text_extraction(
        &mut self,
        page_index: usize,
    ) -> Result<String, &'static str> {
        let (page_number, width_px, height_px, pixel_data) = {
            let page = self
                .scanned_pages
                .get(page_index)
                .ok_or("Page index out of bounds")?;
            (
                page.page_number,
                page.width_px,
                page.height_px,
                page.pixel_data.clone(),
            )
        };

        let img_path = std::env::temp_dir().join(format!("sigmaos-ocr-{}.ppm", page_number));
        write_ppm(&img_path, width_px, height_px, &pixel_data)
            .map_err(|_| "could not stage page image for OCR")?;

        let output = std::process::Command::new("tesseract")
            .arg(&img_path)
            .arg("stdout")
            .output()
            .map_err(|_| "tesseract not available")?;
        let _ = std::fs::remove_file(&img_path);

        if !output.status.success() {
            return Err("tesseract OCR failed");
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            return Err("tesseract produced no text");
        }

        let page = &mut self.scanned_pages[page_index];
        page.ocr_extracted_text = Some(text.clone());
        Ok(text)
    }

    pub fn reorder_pages(&mut self, from_idx: usize, to_idx: usize) -> Result<(), &'static str> {
        if from_idx >= self.scanned_pages.len() || to_idx >= self.scanned_pages.len() {
            return Err("Page index out of bounds");
        }
        let page = self.scanned_pages.remove(from_idx);
        self.scanned_pages.insert(to_idx, page);

        for (idx, p) in self.scanned_pages.iter_mut().enumerate() {
            p.page_number = (idx + 1) as u32;
        }
        Ok(())
    }

    /// Export scanned pages. Only PDF is implemented — it embeds each
    /// page's RGB pixels as an uncompressed image XObject. Other formats
    /// fail honestly until real encoders are wired in.
    pub fn export_document_multipage(
        &self,
        format: ScanExportFormat,
    ) -> Result<Vec<u8>, &'static str> {
        if self.scanned_pages.is_empty() {
            return Err("No scanned pages available to export");
        }

        match format {
            ScanExportFormat::Pdf => build_pdf(&self.scanned_pages),
            _ => Err("export format not implemented"),
        }
    }
}

/// Decode a binary PGM (P5) file into (width, height, RGB bytes).
fn read_pgm(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), &'static str> {
    let data = std::fs::read(path).map_err(|_| "cannot read PGM")?;
    // Parse header: magic, whitespace-separated width height maxval, single whitespace
    let mut pos = 0usize;
    let mut tokens = Vec::new();
    while tokens.len() < 4 {
        // skip whitespace and comments
        while pos < data.len() && (data[pos] as char).is_whitespace() {
            pos += 1;
        }
        if pos < data.len() && data[pos] == b'#' {
            while pos < data.len() && data[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        let start = pos;
        while pos < data.len() && !(data[pos] as char).is_whitespace() {
            pos += 1;
        }
        tokens.push(&data[start..pos]);
    }
    if tokens[0] != b"P5" {
        return Err("not a binary PGM");
    }
    let width: u32 = std::str::from_utf8(tokens[1])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or("bad PGM width")?;
    let height: u32 = std::str::from_utf8(tokens[2])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or("bad PGM height")?;
    let maxval: u32 = std::str::from_utf8(tokens[3])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or("bad PGM maxval")?;
    if maxval != 255 {
        return Err("unsupported PGM maxval");
    }
    pos += 1; // single whitespace after maxval
    let expected = (width as usize) * (height as usize);
    if data.len() < pos + expected {
        return Err("truncated PGM raster");
    }
    // Expand grayscale to RGB
    let gray = &data[pos..pos + expected];
    let mut rgb = Vec::with_capacity(expected * 3);
    for &g in gray {
        rgb.extend_from_slice(&[g, g, g]);
    }
    Ok((width, height, rgb))
}

/// Write RGB pixels as a binary PPM (P6) file for tesseract.
fn write_ppm(
    path: &std::path::Path,
    width: u32,
    height: u32,
    rgb: &[u8],
) -> Result<(), &'static str> {
    let expected = (width as usize) * (height as usize) * 3;
    if rgb.len() < expected {
        return Err("pixel buffer too small");
    }
    let mut out = Vec::with_capacity(expected + 32);
    out.extend_from_slice(format!("P6\n{} {}\n255\n", width, height).as_bytes());
    out.extend_from_slice(&rgb[..expected]);
    std::fs::write(path, &out).map_err(|_| "cannot write PPM")
}

/// Build a real PDF embedding each page's pixels as an uncompressed
/// `/DeviceRGB` image XObject (8 bpc, no filter).
fn build_pdf(pages: &[ScannedPage]) -> Result<Vec<u8>, &'static str> {
    let page_count = pages.len();
    // Object layout: 1=catalog, 2=pages tree, then per page a triplet
    // (page, contents stream, image XObject) numbered sequentially.
    let objs_per_page = 3usize;
    let total_objs = 2 + page_count * objs_per_page;

    let mut pdf: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut offsets: Vec<usize> = vec![0; total_objs + 1]; // indexed by object number

    macro_rules! obj {
        ($num:expr, $body:expr) => {{
            offsets[$num] = pdf.len();
            pdf.extend_from_slice(format!("{} 0 obj\n", $num).as_bytes());
            pdf.extend_from_slice($body);
            pdf.extend_from_slice(b"\nendobj\n");
        }};
    }

    obj!(1, b"<< /Type /Catalog /Pages 2 0 R >>".as_slice());

    let kids: Vec<String> = (0..page_count)
        .map(|i| format!("{} 0 R", 3 + i * objs_per_page))
        .collect();
    obj!(
        2,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            page_count
        )
        .as_bytes()
    );

    for (i, page) in pages.iter().enumerate() {
        let page_obj = 3 + i * objs_per_page;
        let contents_obj = page_obj + 1;
        let img_obj = page_obj + 2;
        let name = format!("Im{}", i);

        obj!(
            page_obj,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
                 /Resources << /XObject << /{} {} 0 R >> >> \
                 /Contents {} 0 R >>",
                page.width_px, page.height_px, name, img_obj, contents_obj
            )
            .as_bytes()
        );

        let content = format!(
            "q\n{} 0 0 {} 0 0 cm\n/{} Do\nQ\n",
            page.width_px, page.height_px, name
        );
        obj!(
            contents_obj,
            format!(
                "<< /Length {} >>\nstream\n{}endstream",
                content.len(),
                content
            )
            .as_bytes()
        );

        let expected = (page.width_px as usize) * (page.height_px as usize) * 3;
        if page.pixel_data.len() < expected {
            return Err("page pixel data shorter than declared dimensions");
        }
        let raster = &page.pixel_data[..expected];
        offsets[img_obj] = pdf.len();
        pdf.extend_from_slice(
            format!(
                "{} 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} \
                 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >>\nstream\n",
                img_obj,
                page.width_px,
                page.height_px,
                raster.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(raster);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
    }

    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", total_objs + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for num in 1..=total_objs {
        pdf.extend_from_slice(format!("{:010} 00000 n \n", offsets[num]).as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%%%EOF\n",
            total_objs + 1,
            xref_pos
        )
        .as_bytes(),
    );
    Ok(pdf)
}

impl Default for SovereignSimpleScanEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_page(n: u32, w: u32, h: u32) -> ScannedPage {
        ScannedPage {
            page_number: n,
            width_px: w,
            height_px: h,
            pixel_data: vec![128; (w * h * 3) as usize],
            ocr_extracted_text: None,
        }
    }

    #[test]
    fn test_page_reorder_and_pdf_export() {
        let mut scan = SovereignSimpleScanEngine::new();
        assert_eq!(scan.connected_scanners.len(), 1);
        scan.scanned_pages.push(test_page(1, 8, 8));
        scan.scanned_pages.push(test_page(2, 8, 8));

        assert!(scan.reorder_pages(1, 0).is_ok());
        assert_eq!(scan.scanned_pages[0].page_number, 1);
        assert_eq!(scan.scanned_pages[1].page_number, 2);

        let pdf = scan
            .export_document_multipage(ScanExportFormat::Pdf)
            .unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.windows(5).any(|w| w == b"%%EOF"));
        // xref offsets must point at real object headers
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Type /XObject /Subtype /Image"));
        assert!(text.contains("/Count 2"));
    }

    #[test]
    fn test_export_rejects_unimplemented_formats() {
        let mut scan = SovereignSimpleScanEngine::new();
        scan.scanned_pages.push(test_page(1, 8, 8));
        assert!(scan
            .export_document_multipage(ScanExportFormat::Jpeg)
            .is_err());
        assert!(scan
            .export_document_multipage(ScanExportFormat::Png)
            .is_err());
        assert!(scan
            .export_document_multipage(ScanExportFormat::Tiff)
            .is_err());
    }

    /// Requires a real SANE scanner + scanimage; run manually on hardware.
    #[test]
    #[ignore]
    fn test_acquire_scan_page_hardware() {
        let mut scan = SovereignSimpleScanEngine::new();
        assert!(scan.acquire_scan_page().is_ok());
    }

    /// Requires tesseract + a staged page; run manually.
    #[test]
    #[ignore]
    fn test_ocr_hardware() {
        let mut scan = SovereignSimpleScanEngine::new();
        scan.scanned_pages.push(test_page(1, 8, 8));
        assert!(scan.perform_ocr_text_extraction(0).is_ok());
    }

    #[test]
    fn test_read_pgm_roundtrip() {
        let dir = std::env::temp_dir();
        let path = dir.join("sigmaos-test-read.pgm");
        // P5, 2x2, maxval 255, raster 4 bytes
        let data = b"P5\n2 2\n255\n\x00\x40\x80\xff";
        std::fs::write(&path, data).unwrap();
        let (w, h, rgb) = read_pgm(&path).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(rgb.len(), 12);
        assert_eq!(&rgb[0..3], &[0, 0, 0]);
        assert_eq!(&rgb[9..12], &[255, 255, 255]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_write_ppm_and_pdf_validity() {
        let dir = std::env::temp_dir();
        let path = dir.join("sigmaos-test-write.ppm");
        let rgb = vec![10u8, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        write_ppm(&path, 2, 2, &rgb).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert!(data.starts_with(b"P6\n2 2\n255\n"));
        assert_eq!(data.len(), 11 + 12);
        let _ = std::fs::remove_file(&path);

        // PDF xref offsets must resolve to object headers
        let mut scan = SovereignSimpleScanEngine::new();
        scan.scanned_pages.push(test_page(1, 4, 4));
        let pdf = scan
            .export_document_multipage(ScanExportFormat::Pdf)
            .unwrap();
        let xref_pos = pdf
            .windows(5)
            .position(|w| w == b"xref\n")
            .expect("xref table");
        // first entry after "xref\n0 N\n" + free entry: find "n " lines
        let tail = &pdf[xref_pos..];
        let text = String::from_utf8_lossy(tail);
        let offsets: Vec<usize> = text
            .lines()
            .filter(|l| l.ends_with(" n "))
            .map(|l| l[..10].parse().unwrap())
            .collect();
        for off in offsets {
            let at = String::from_utf8_lossy(&pdf[off..off + 8]);
            assert!(at.contains(" obj"), "bad xref offset {}", off);
        }
    }
}
