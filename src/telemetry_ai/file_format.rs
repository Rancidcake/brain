/// File format detection and context extraction for smart file transfer
/// Supports: Images, CSV, Text, Video, and other formats
use std::path::Path;
use anyhow::Result;

/// Detected file format with metadata
#[derive(Debug, Clone)]
pub struct FileFormatInfo {
    pub format: DetectedFormat,
    pub mime_type: String,
    pub size_bytes: u64,
    pub is_compressible: bool,
    pub compression_ratio_estimate: f32, // Expected compression ratio (0.0-1.0)
    pub recommended_compression: CompressionAlgorithm,
    pub metadata: FileMetadata,
}

/// Detected file formats
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedFormat {
    Image(ImageFormat),
    Csv,
    Text,
    Video(VideoFormat),
    Audio,
    Archive,
    Binary,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    WebP,
    Gif,
    Bmp,
    Heic,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoFormat {
    Mp4,
    Avi,
    Mkv,
    WebM,
    Mov,
    Other,
}

/// Compression algorithm recommendation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionAlgorithm {
    None,        // Already compressed or not compressible
    Lz4,         // Fast, low latency (~60% compression for CSV)
    ZStd,        // Better compression (~300% for CSV) but 2ms more latency
    Custom,      // Format-specific compression
}

/// File metadata extracted from content
#[derive(Debug, Clone)]
pub struct FileMetadata {
    pub dimensions: Option<(u32, u32)>,  // For images/videos
    pub duration_sec: Option<f32>,         // For video/audio
    pub row_count: Option<usize>,         // For CSV
    pub column_count: Option<usize>,      // For CSV
    pub encoding: Option<String>,         // Text encoding
    pub has_alpha: bool,                  // For images
    pub bitrate: Option<u32>,            // For video/audio
    pub codec: Option<String>,            // For video/audio
}

impl FileFormatInfo {
    /// Detect file format from file path and content
    pub fn detect(path: &Path, content: &[u8]) -> Result<Self> {
        let size_bytes = content.len() as u64;
        
        // Detect from extension first
        let format = Self::detect_from_extension(path);
        
        // Verify with magic bytes
        let verified_format = Self::verify_with_magic_bytes(content, format);
        
        // Extract format-specific metadata
        let metadata = Self::extract_metadata(&verified_format, content)?;
        
        // Determine compression strategy
        let (is_compressible, compression_ratio, compression_alg) = 
            Self::determine_compression(&verified_format, content);
        
        // Determine MIME type
        let mime_type = Self::get_mime_type(&verified_format);
        
        Ok(Self {
            format: verified_format,
            mime_type,
            size_bytes,
            is_compressible,
            compression_ratio_estimate: compression_ratio,
            recommended_compression: compression_alg,
            metadata,
        })
    }
    
    fn detect_from_extension(path: &Path) -> DetectedFormat {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext_lower = ext.to_lowercase();
            match ext_lower.as_str() {
                // Images
                "jpg" | "jpeg" => DetectedFormat::Image(ImageFormat::Jpeg),
                "png" => DetectedFormat::Image(ImageFormat::Png),
                "webp" => DetectedFormat::Image(ImageFormat::WebP),
                "gif" => DetectedFormat::Image(ImageFormat::Gif),
                "bmp" => DetectedFormat::Image(ImageFormat::Bmp),
                "heic" | "heif" => DetectedFormat::Image(ImageFormat::Heic),
                
                // Video
                "mp4" => DetectedFormat::Video(VideoFormat::Mp4),
                "avi" => DetectedFormat::Video(VideoFormat::Avi),
                "mkv" => DetectedFormat::Video(VideoFormat::Mkv),
                "webm" => DetectedFormat::Video(VideoFormat::WebM),
                "mov" => DetectedFormat::Video(VideoFormat::Mov),
                
                // Data formats
                "csv" => DetectedFormat::Csv,
                "txt" | "log" | "md" | "json" | "xml" | "yaml" => DetectedFormat::Text,
                
                // Archives (already compressed)
                "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" => DetectedFormat::Archive,
                
                // Audio
                "mp3" | "wav" | "flac" | "aac" | "ogg" => DetectedFormat::Audio,
                
                // Binary
                "exe" | "bin" | "so" | "dll" | "dylib" => DetectedFormat::Binary,
                
                _ => DetectedFormat::Unknown,
            }
        } else {
            DetectedFormat::Unknown
        }
    }
    
    fn verify_with_magic_bytes(content: &[u8], detected: DetectedFormat) -> DetectedFormat {
        if content.len() < 12 {
            return detected;
        }
        
        // Check magic bytes
        match &content[0..12] {
            // JPEG: FF D8 FF
            [0xFF, 0xD8, 0xFF, ..] => DetectedFormat::Image(ImageFormat::Jpeg),
            
            // PNG: 89 50 4E 47 0D 0A 1A 0A
            [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, ..] => 
                DetectedFormat::Image(ImageFormat::Png),
            
            // GIF: 47 49 46 38
            [0x47, 0x49, 0x46, 0x38, ..] => DetectedFormat::Image(ImageFormat::Gif),
            
            // WebP: RIFF...WEBP
            [0x52, 0x49, 0x46, 0x46, _, _, _, _, 0x57, 0x45, 0x42, 0x50] => 
                DetectedFormat::Image(ImageFormat::WebP),
            
            // MP4: ftyp box
            [0x00, 0x00, 0x00, _, 0x66, 0x74, 0x79, 0x70, ..] => 
                DetectedFormat::Video(VideoFormat::Mp4),
            
            // AVI: RIFF...AVI
            [0x52, 0x49, 0x46, 0x46, _, _, _, _, 0x41, 0x56, 0x49, 0x20] => 
                DetectedFormat::Video(VideoFormat::Avi),
            
            // ZIP: PK (ZIP, JAR, etc.)
            [0x50, 0x4B, 0x03, 0x04, ..] | [0x50, 0x4B, 0x05, 0x06, ..] | 
            [0x50, 0x4B, 0x07, 0x08, ..] => DetectedFormat::Archive,
            
            // CSV: Check if starts with text and has commas
            _ if content.iter().take(100).any(|&b| b == b',') && 
                 content.iter().take(100).all(|&b| b.is_ascii() || b == b'\n' || b == b'\r') => 
                DetectedFormat::Csv,
            
            // Text: Check if mostly ASCII
            _ if content.iter().take(1000).all(|&b| b.is_ascii() || b == b'\n' || b == b'\r' || b == b'\t') => 
                DetectedFormat::Text,
            
            _ => detected, // Fall back to extension-based detection
        }
    }
    
    fn extract_metadata(format: &DetectedFormat, content: &[u8]) -> Result<FileMetadata> {
        let mut metadata = FileMetadata {
            dimensions: None,
            duration_sec: None,
            row_count: None,
            column_count: None,
            encoding: None,
            has_alpha: false,
            bitrate: None,
            codec: None,
        };
        
        match format {
            DetectedFormat::Image(img_fmt) => {
                metadata = Self::extract_image_metadata(img_fmt, content)?;
            }
            DetectedFormat::Video(vid_fmt) => {
                metadata = Self::extract_video_metadata(vid_fmt, content)?;
            }
            DetectedFormat::Csv => {
                metadata = Self::extract_csv_metadata(content)?;
            }
            DetectedFormat::Text => {
                metadata.encoding = Some("UTF-8".to_string());
                // Try to detect encoding
                if content.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    metadata.encoding = Some("UTF-8-BOM".to_string());
                }
            }
            _ => {}
        }
        
        Ok(metadata)
    }
    
    fn extract_image_metadata(format: &ImageFormat, content: &[u8]) -> Result<FileMetadata> {
        let mut metadata = FileMetadata {
            dimensions: None,
            duration_sec: None,
            row_count: None,
            column_count: None,
            encoding: None,
            has_alpha: false,
            bitrate: None,
            codec: None,
        };
        
        match format {
            ImageFormat::Png => {
                // PNG: Width and height are at bytes 16-23
                if content.len() >= 24 {
                    let width = u32::from_be_bytes([content[16], content[17], content[18], content[19]]);
                    let height = u32::from_be_bytes([content[20], content[21], content[22], content[23]]);
                    metadata.dimensions = Some((width, height));
                    
                    // Check for alpha channel (color type 4 or 6)
                    if content.len() >= 25 {
                        let color_type = content[25];
                        metadata.has_alpha = color_type == 4 || color_type == 6;
                    }
                }
            }
            ImageFormat::Jpeg => {
                // JPEG: Parse SOF markers
                let mut i = 2; // Skip FF D8
                while i < content.len().saturating_sub(8) {
                    if content[i] == 0xFF && content[i+1] >= 0xC0 && content[i+1] <= 0xC3 {
                        let height = u16::from_be_bytes([content[i+5], content[i+6]]) as u32;
                        let width = u16::from_be_bytes([content[i+7], content[i+8]]) as u32;
                        metadata.dimensions = Some((width, height));
                        break;
                    }
                    i += 1;
                }
            }
            ImageFormat::Gif => {
                // GIF: Dimensions at bytes 6-9
                if content.len() >= 10 {
                    let width = u16::from_le_bytes([content[6], content[7]]) as u32;
                    let height = u16::from_le_bytes([content[8], content[9]]) as u32;
                    metadata.dimensions = Some((width, height));
                }
            }
            _ => {}
        }
        
        Ok(metadata)
    }
    
    fn extract_video_metadata(_format: &VideoFormat, content: &[u8]) -> Result<FileMetadata> {
        // Basic video metadata extraction
        // In production, use ffprobe or similar
        let mut metadata = FileMetadata {
            dimensions: None,
            duration_sec: None,
            row_count: None,
            column_count: None,
            encoding: None,
            has_alpha: false,
            bitrate: None,
            codec: None,
        };
        
        // Estimate from file size (rough heuristic)
        if content.len() > 1_000_000 {
            // Large file, likely HD video
            metadata.dimensions = Some((1920, 1080));
        }
        
        Ok(metadata)
    }
    
    fn extract_csv_metadata(content: &[u8]) -> Result<FileMetadata> {
        let mut metadata = FileMetadata {
            dimensions: None,
            duration_sec: None,
            row_count: None,
            column_count: None,
            encoding: Some("UTF-8".to_string()),
            has_alpha: false,
            bitrate: None,
            codec: None,
        };
        
        // Count rows and columns from first few lines
        let text = String::from_utf8_lossy(&content[..content.len().min(10000)]);
        let lines: Vec<&str> = text.lines().take(100).collect();
        
        if !lines.is_empty() {
            // Count columns from header or first line
            let first_line = lines[0];
            let column_count = first_line.split(',').count();
            metadata.column_count = Some(column_count);
            
            // Count rows
            metadata.row_count = Some(lines.len());
        }
        
        Ok(metadata)
    }
    
    fn determine_compression(format: &DetectedFormat, _content: &[u8]) -> (bool, f32, CompressionAlgorithm) {
        match format {
            DetectedFormat::Archive => {
                // Already compressed, don't compress again
                (false, 1.0, CompressionAlgorithm::None)
            }
            DetectedFormat::Image(img_fmt) => {
                match img_fmt {
                    ImageFormat::Jpeg | ImageFormat::Heic => {
                        // Already compressed
                        (false, 1.0, CompressionAlgorithm::None)
                    }
                    ImageFormat::Png => {
                        // PNG can be compressed further, but usually not worth it
                        (true, 0.85, CompressionAlgorithm::Lz4)
                    }
                    ImageFormat::WebP => {
                        // Already compressed
                        (false, 1.0, CompressionAlgorithm::None)
                    }
                    _ => {
                        // Other formats: moderate compression
                        (true, 0.70, CompressionAlgorithm::Lz4)
                    }
                }
            }
            DetectedFormat::Video(_) => {
                // Video is already compressed, but can use LZ4 for container overhead
                (true, 0.95, CompressionAlgorithm::Lz4)
            }
            DetectedFormat::Csv => {
                // CSV compresses very well: LZ4 gives ~60%, ZStd gives ~300% (3x better)
                // But ZStd adds 2ms latency
                (true, 0.40, CompressionAlgorithm::ZStd) // Default to ZStd for CSV
            }
            DetectedFormat::Text => {
                // Text compresses well
                (true, 0.50, CompressionAlgorithm::Lz4)
            }
            DetectedFormat::Audio => {
                // Audio is usually compressed, but can compress metadata
                (true, 0.90, CompressionAlgorithm::Lz4)
            }
            DetectedFormat::Binary => {
                // Binary files: compress but may not help much
                (true, 0.85, CompressionAlgorithm::Lz4)
            }
            DetectedFormat::Unknown => {
                // Unknown: try compression
                (true, 0.75, CompressionAlgorithm::Lz4)
            }
        }
    }
    
    fn get_mime_type(format: &DetectedFormat) -> String {
        match format {
            DetectedFormat::Image(ImageFormat::Jpeg) => "image/jpeg".to_string(),
            DetectedFormat::Image(ImageFormat::Png) => "image/png".to_string(),
            DetectedFormat::Image(ImageFormat::WebP) => "image/webp".to_string(),
            DetectedFormat::Image(ImageFormat::Gif) => "image/gif".to_string(),
            DetectedFormat::Image(ImageFormat::Bmp) => "image/bmp".to_string(),
            DetectedFormat::Image(ImageFormat::Heic) => "image/heic".to_string(),
            DetectedFormat::Image(ImageFormat::Other) => "image/*".to_string(),
            
            DetectedFormat::Video(VideoFormat::Mp4) => "video/mp4".to_string(),
            DetectedFormat::Video(VideoFormat::Avi) => "video/x-msvideo".to_string(),
            DetectedFormat::Video(VideoFormat::Mkv) => "video/x-matroska".to_string(),
            DetectedFormat::Video(VideoFormat::WebM) => "video/webm".to_string(),
            DetectedFormat::Video(VideoFormat::Mov) => "video/quicktime".to_string(),
            DetectedFormat::Video(VideoFormat::Other) => "video/*".to_string(),
            
            DetectedFormat::Csv => "text/csv".to_string(),
            DetectedFormat::Text => "text/plain".to_string(),
            DetectedFormat::Audio => "audio/*".to_string(),
            DetectedFormat::Archive => "application/zip".to_string(),
            DetectedFormat::Binary => "application/octet-stream".to_string(),
            DetectedFormat::Unknown => "application/octet-stream".to_string(),
        }
    }
}

impl DetectedFormat {
    pub fn to_file_type(&self) -> super::FileType {
        match self {
            DetectedFormat::Image(_) | DetectedFormat::Video(_) | DetectedFormat::Audio => {
                super::FileType::Media
            }
            DetectedFormat::Csv | DetectedFormat::Text => {
                super::FileType::Data
            }
            DetectedFormat::Archive => {
                super::FileType::Archive
            }
            DetectedFormat::Binary => {
                super::FileType::Binary
            }
            DetectedFormat::Unknown => {
                super::FileType::Unknown
            }
        }
    }
}

