/// Intelligent chunking strategy for file transfers
/// 
/// **Why Chunking Matters:**
/// - Enables resume capability (if transfer fails, only retry failed chunks)
/// - Reduces memory usage (don't load entire file)
/// - Enables parallel transfers (multiple chunks simultaneously)
/// - Better error recovery (smaller retry units)
/// 
/// **Static vs Dynamic Chunking:**
/// - **Static**: Fixed chunk size throughout transfer (efficient, predictable)
/// - **Dynamic**: Adjusts chunk size based on network conditions (adaptive, resilient)
/// 
/// **When to Use Dynamic:**
/// - Patchy/unreliable networks: Smaller chunks when network degrades
/// - Variable network conditions: Adapts to changing conditions
/// - Large files on unstable networks: Better resume capability
/// 
/// **When to Use Static:**
/// - Stable networks: Predictable, efficient
/// - Small files: Overhead not worth it
/// - Streaming media: Consistent chunk sizes better for playback
use super::file_format::FileFormatInfo;
use super::network_quality::NetworkQuality;
use super::context_memory::ContextMemory;

/// Chunking strategy recommendation with detailed reasoning
#[derive(Debug, Clone)]
pub struct ChunkingStrategy {
    pub chunk_size: u32,
    pub is_dynamic: bool,
    pub min_chunk_size: u32,
    pub max_chunk_size: u32,
    pub reasoning: String,
}

impl ChunkingStrategy {
    /// Determine optimal chunking strategy using logical analysis
    /// 
    /// # Chunk Size Logic:
    /// 
    /// **Base Size by File Type:**
    /// - CSV: 64KB (row-based, needs fine-grained resume)
    /// - Text: 128KB (line-based, moderate resume needs)
    /// - Binary: 128KB (integrity-critical, moderate chunks)
    /// - Images: 256KB (already compressed, larger chunks OK)
    /// - Video: 1MB (streaming-friendly, large chunks)
    /// 
    /// **Network Adjustments:**
    /// - Patchy network (<0.6): 50% of base (better resume)
    /// - Good network (0.6-0.8): Base size
    /// - Excellent network (>0.8): 150% of base (efficiency)
    /// 
    /// **File Size Adjustments:**
    /// - Small files (<1MB): Cap at 32KB (file fits in 1-2 chunks)
    /// - Large files (>100MB): Minimum 512KB (reduce overhead)
    /// - Very large files (>1GB): Minimum 1MB (efficiency)
    /// 
    /// **Dynamic Chunking Decision:**
    /// - Use dynamic if: Patchy network AND (large file OR critical file)
    /// - Use static if: Stable network OR small file OR streaming media
    pub fn determine(
        file_info: &FileFormatInfo,
        file_size: u64,
        network_quality: &NetworkQuality,
        context_memory: Option<&ContextMemory>,
    ) -> Self {
        // ============================================
        // STEP 1: Check learned preferences
        // ============================================
        if let Some(memory) = context_memory {
            let format_key = &file_info.mime_type;
            if let Some(optimal_chunk_size) = memory.get_optimal_chunk_size(format_key, file_size, network_quality.score) {
                return Self {
                    chunk_size: optimal_chunk_size,
                    is_dynamic: false, // Learned size is static (proven to work)
                    min_chunk_size: (optimal_chunk_size as f32 * 0.5) as u32,
                    max_chunk_size: (optimal_chunk_size as f32 * 1.5) as u32,
                    reasoning: format!(
                        "Using learned optimal chunk size: {} bytes (from {} past transfers with similar conditions)",
                        optimal_chunk_size,
                        memory.get_statistics(format_key).map(|s| s.total_transfers).unwrap_or(0)
                    ),
                };
            }
        }
        
        // ============================================
        // STEP 2: Determine base chunk size by file type
        // ============================================
        let base_chunk_size = match file_info.format {
            super::file_format::DetectedFormat::Csv => {
                // CSV: Smaller chunks for row-level resume capability
                // Rationale: CSV files are row-based, smaller chunks = better resume granularity
                64 * 1024 // 64KB
            }
            super::file_format::DetectedFormat::Text => {
                // Text: Medium chunks for line-level resume
                // Rationale: Text files are line-based, moderate chunks balance efficiency and resume
                128 * 1024 // 128KB
            }
            super::file_format::DetectedFormat::Binary => {
                // Binary: Medium chunks for integrity
                // Rationale: Need to verify integrity frequently, but not too small (overhead)
                128 * 1024 // 128KB
            }
            super::file_format::DetectedFormat::Image(_) => {
                // Images: Larger chunks (already compressed)
                // Rationale: Images are compressed, larger chunks reduce overhead
                256 * 1024 // 256KB
            }
            super::file_format::DetectedFormat::Video(_) => {
                // Video: Large chunks (streaming-friendly)
                // Rationale: Video players expect consistent chunk sizes, larger = better streaming
                1024 * 1024 // 1MB
            }
            super::file_format::DetectedFormat::Archive => {
                // Archives: Medium chunks
                // Rationale: Already compressed, but may need integrity checks
                256 * 1024 // 256KB
            }
            _ => {
                // Default: Medium chunks
                256 * 1024 // 256KB
            }
        };
        
        // ============================================
        // STEP 3: Adjust for network quality
        // ============================================
        let network_adjusted_size = if network_quality.is_patchy {
            // Patchy network: Smaller chunks for better resume capability
            // Rationale: If network fails, smaller chunks = less data to retry
            (base_chunk_size as f32 * 0.5) as u32
        } else if network_quality.score > 0.8 {
            // Excellent network: Larger chunks for efficiency
            // Rationale: Stable network = can afford larger chunks = less overhead
            (base_chunk_size as f32 * 1.5) as u32
        } else {
            // Good network: Use base size
            base_chunk_size
        };
        
        // ============================================
        // STEP 4: Adjust for file size
        // ============================================
        let size_adjusted = if file_size < 1_000_000 {
            // Small files (<1MB): Cap chunk size
            // Rationale: File fits in few chunks, don't need large chunks
            network_adjusted_size.min(32 * 1024)
        } else if file_size < 10_000_000 {
            // Medium files (1-10MB): Use network-adjusted size
            network_adjusted_size
        } else if file_size < 100_000_000 {
            // Large files (10-100MB): Slightly larger chunks
            // Rationale: Reduce overhead, but still manageable
            network_adjusted_size.max(256 * 1024)
        } else if file_size < 1_000_000_000 {
            // Very large files (100MB-1GB): Larger chunks
            // Rationale: Efficiency matters more than resume granularity
            network_adjusted_size.max(512 * 1024)
        } else {
            // Huge files (>1GB): Maximum reasonable chunks
            // Rationale: Efficiency is critical, resume can handle larger chunks
            network_adjusted_size.max(1024 * 1024)
        };
        
        // ============================================
        // STEP 5: Apply safety bounds
        // ============================================
        // Minimum: 16KB (too small = excessive overhead)
        // Maximum: 2MB (too large = memory issues, poor resume)
        let final_chunk_size = size_adjusted.max(16 * 1024).min(2 * 1024 * 1024);
        
        // ============================================
        // STEP 6: Decide on dynamic vs static chunking
        // ============================================
        // Dynamic chunking: Adjust chunk size during transfer based on network conditions
        // 
        // Use dynamic if:
        // 1. Network is patchy/unreliable (needs adaptation)
        // 2. File is large (benefits from adaptation)
        // 3. File is critical (needs resilience)
        //
        // Use static if:
        // 1. Network is stable (no need to adapt)
        // 2. File is small (overhead not worth it)
        // 3. Streaming media (needs consistent chunk sizes)
        let should_use_dynamic = network_quality.is_patchy 
            && file_size > 1_000_000 // Only for files > 1MB
            && !matches!(file_info.format, super::file_format::DetectedFormat::Video(_)); // Not for streaming
        
        let min_chunk_size = if should_use_dynamic {
            // Dynamic: Can shrink to 50% of base if network degrades
            (final_chunk_size as f32 * 0.5) as u32
        } else {
            // Static: Fixed size
            final_chunk_size
        };
        
        let max_chunk_size = if should_use_dynamic {
            // Dynamic: Can grow to 150% of base if network improves
            ((final_chunk_size as f32 * 1.5) as u32).min(2 * 1024 * 1024)
        } else {
            // Static: Fixed size
            final_chunk_size
        };
        
        // ============================================
        // STEP 7: Build reasoning
        // ============================================
        let mut reasoning_parts = Vec::new();
        
        reasoning_parts.push(format!("Base: {}KB (file type: {})", 
            base_chunk_size / 1024, 
            file_info.mime_type));
        
        if network_quality.is_patchy {
            reasoning_parts.push("Reduced 50% for patchy network (better resume)".to_string());
        } else if network_quality.score > 0.8 {
            reasoning_parts.push("Increased 50% for excellent network (efficiency)".to_string());
        }
        
        if file_size < 1_000_000 {
            reasoning_parts.push("Capped at 32KB (small file)".to_string());
        } else if file_size > 100_000_000 {
            reasoning_parts.push("Increased minimum (large file, reduce overhead)".to_string());
        }
        
        if should_use_dynamic {
            reasoning_parts.push(format!("Dynamic: {}KB-{}KB (adapts to network)", 
                min_chunk_size / 1024, 
                max_chunk_size / 1024));
        } else {
            reasoning_parts.push("Static: Fixed size (stable network or streaming)".to_string());
        }
        
        let reasoning = reasoning_parts.join(" | ");
        
        Self {
            chunk_size: final_chunk_size,
            is_dynamic: should_use_dynamic,
            min_chunk_size,
            max_chunk_size,
            reasoning,
        }
    }
}

