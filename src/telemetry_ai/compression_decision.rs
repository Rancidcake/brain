/// Intelligent compression decision making
/// Chooses between LZ4 (fast, ~60% for CSV) and ZStd (better compression, ~300% for CSV, +2ms latency)
use super::file_format::{FileFormatInfo, CompressionAlgorithm};
use super::network_quality::NetworkQuality;
use super::context_memory::ContextMemory;

/// Compression decision with reasoning
#[derive(Debug, Clone)]
pub struct CompressionDecision {
    pub algorithm: CompressionAlgorithm,
    pub expected_ratio: f32,
    pub latency_penalty_ms: f32,
    pub reasoning: String,
}

impl CompressionDecision {
    /// Make intelligent compression decision
    pub fn decide(
        file_info: &FileFormatInfo,
        network_quality: &NetworkQuality,
        context_memory: Option<&ContextMemory>,
        latency_budget_ms: f32,
    ) -> Self {
        // Check if file is already compressed
        if !file_info.is_compressible {
            return Self {
                algorithm: CompressionAlgorithm::None,
                expected_ratio: 1.0,
                latency_penalty_ms: 0.0,
                reasoning: format!("File format {} is already compressed", file_info.mime_type),
            };
        }
        
        // Check context memory for learned preferences
        if let Some(memory) = context_memory {
            let format_key = &file_info.mime_type;
            if let Some(best_compression) = memory.get_best_compression(format_key, network_quality.score) {
                let algorithm = match best_compression.as_str() {
                    "lz4" => CompressionAlgorithm::Lz4,
                    "zstd" => CompressionAlgorithm::ZStd,
                    _ => file_info.recommended_compression,
                };
                
                return Self {
                    algorithm,
                    expected_ratio: file_info.compression_ratio_estimate,
                    latency_penalty_ms: if matches!(algorithm, CompressionAlgorithm::ZStd) { 2.0 } else { 0.0 },
                    reasoning: format!("Using learned preference: {} (from {} past transfers)", 
                                     best_compression, 
                                     memory.get_statistics(format_key).map(|s| s.total_transfers).unwrap_or(0)),
                };
            }
        }
        
        // Decision logic based on file type and network
        match file_info.format {
            super::file_format::DetectedFormat::Csv => {
                // CSV: ZStd gives 300% compression but +2ms latency
                // Use ZStd if network is good and latency budget allows
                if network_quality.score > 0.7 && latency_budget_ms > 2.0 {
                    Self {
                        algorithm: CompressionAlgorithm::ZStd,
                        expected_ratio: 0.33, // 300% compression = 1/3 size
                        latency_penalty_ms: 2.0,
                        reasoning: "CSV format: Using ZStd for maximum compression (300% vs 60% for LZ4)".to_string(),
                    }
                } else {
                    Self {
                        algorithm: CompressionAlgorithm::Lz4,
                        expected_ratio: 0.60, // 60% compression
                        latency_penalty_ms: 0.0,
                        reasoning: "CSV format: Using LZ4 for low latency (network quality or latency budget constraints)".to_string(),
                    }
                }
            }
            super::file_format::DetectedFormat::Text => {
                // Text: Good compression with both, prefer LZ4 for speed
                if network_quality.is_patchy {
                    // Bad network: use LZ4 for speed
                    Self {
                        algorithm: CompressionAlgorithm::Lz4,
                        expected_ratio: 0.50,
                        latency_penalty_ms: 0.0,
                        reasoning: "Text format: Using LZ4 for speed on patchy network".to_string(),
                    }
                } else {
                    // Good network: can afford ZStd
                    Self {
                        algorithm: CompressionAlgorithm::ZStd,
                        expected_ratio: 0.40,
                        latency_penalty_ms: 2.0,
                        reasoning: "Text format: Using ZStd for better compression on good network".to_string(),
                    }
                }
            }
            super::file_format::DetectedFormat::Image(_) => {
                // Images: Usually already compressed, but can compress metadata
                Self {
                    algorithm: CompressionAlgorithm::Lz4,
                    expected_ratio: 0.85,
                    latency_penalty_ms: 0.0,
                    reasoning: "Image format: Using LZ4 for metadata compression".to_string(),
                }
            }
            super::file_format::DetectedFormat::Video(_) => {
                // Video: Already compressed, minimal benefit
                Self {
                    algorithm: CompressionAlgorithm::Lz4,
                    expected_ratio: 0.95,
                    latency_penalty_ms: 0.0,
                    reasoning: "Video format: Using LZ4 for container overhead only".to_string(),
                }
            }
            _ => {
                // Default: use recommended from file info
                Self {
                    algorithm: file_info.recommended_compression,
                    expected_ratio: file_info.compression_ratio_estimate,
                    latency_penalty_ms: if matches!(file_info.recommended_compression, CompressionAlgorithm::ZStd) { 2.0 } else { 0.0 },
                    reasoning: format!("Using recommended compression for {}", file_info.mime_type),
                }
            }
        }
    }
}

