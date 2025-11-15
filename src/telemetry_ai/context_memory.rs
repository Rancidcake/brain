/// Context memory system - learns from past transfers to make better decisions
use std::collections::HashMap;
use parking_lot::RwLock;
// use anyhow::Result; // Not currently used

/// Memory entry for a file transfer
#[derive(Debug, Clone)]
pub struct TransferMemory {
    pub file_format: String,
    pub file_size: u64,
    pub compression_used: String,
    pub compression_ratio_achieved: f32,
    pub chunk_size_used: u32,
    pub network_quality_score: f32,
    pub transfer_time_ms: u64,
    pub success: bool,
    pub retry_count: u32,
    pub timestamp: u64,
}

/// Context memory that learns from past transfers
pub struct ContextMemory {
    memories: RwLock<HashMap<String, Vec<TransferMemory>>>,
    max_memories_per_format: usize,
}

impl ContextMemory {
    pub fn new(max_memories_per_format: usize) -> Self {
        Self {
            memories: RwLock::new(HashMap::new()),
            max_memories_per_format,
        }
    }
    
    /// Store a transfer memory
    pub fn remember(&self, format: &str, memory: TransferMemory) {
        let mut memories = self.memories.write();
        let format_memories = memories.entry(format.to_string()).or_insert_with(Vec::new);
        
        format_memories.push(memory);
        
        // Keep only recent memories
        if format_memories.len() > self.max_memories_per_format {
            format_memories.remove(0);
        }
    }
    
    /// Get best compression algorithm based on past experience
    pub fn get_best_compression(&self, format: &str, network_quality: f32) -> Option<String> {
        let memories = self.memories.read();
        
        if let Some(format_memories) = memories.get(format) {
            // Filter by similar network quality (±0.2)
            let relevant: Vec<&TransferMemory> = format_memories
                .iter()
                .filter(|m| (m.network_quality_score - network_quality).abs() < 0.2)
                .collect();
            
            if relevant.is_empty() {
                return None;
            }
            
            // Find compression with best average compression ratio
            let mut compression_stats: HashMap<String, (f32, usize)> = HashMap::new();
            
            for mem in relevant {
                let entry = compression_stats
                    .entry(mem.compression_used.clone())
                    .or_insert((0.0, 0));
                entry.0 += mem.compression_ratio_achieved;
                entry.1 += 1;
            }
            
            // Return compression with best average ratio
            compression_stats
                .iter()
                .max_by(|a, b| {
                    let avg_a = a.1 .0 / a.1 .1 as f32;
                    let avg_b = b.1 .0 / b.1 .1 as f32;
                    avg_a.partial_cmp(&avg_b).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(compression, _)| compression.clone())
        } else {
            None
        }
    }
    
    /// Get optimal chunk size based on past experience
    pub fn get_optimal_chunk_size(&self, format: &str, file_size: u64, network_quality: f32) -> Option<u32> {
        let memories = self.memories.read();
        
        if let Some(format_memories) = memories.get(format) {
            // Filter by similar file size (±20%) and network quality
            let relevant: Vec<&TransferMemory> = format_memories
                .iter()
                .filter(|m| {
                    let size_diff = (m.file_size as f64 - file_size as f64).abs() / file_size as f64;
                    let quality_diff = (m.network_quality_score - network_quality).abs();
                    size_diff < 0.2 && quality_diff < 0.2
                })
                .collect();
            
            if relevant.is_empty() {
                return None;
            }
            
            // Find chunk size with best average transfer time
            let mut chunk_stats: HashMap<u32, (u64, usize)> = HashMap::new();
            
            for mem in relevant {
                if mem.success {
                    let entry = chunk_stats
                        .entry(mem.chunk_size_used)
                        .or_insert((0, 0));
                    entry.0 += mem.transfer_time_ms;
                    entry.1 += 1;
                }
            }
            
            // Return chunk size with lowest average transfer time
            chunk_stats
                .iter()
                .min_by(|a, b| {
                    let avg_a = a.1 .0 as f64 / a.1 .1 as f64;
                    let avg_b = b.1 .0 as f64 / b.1 .1 as f64;
                    avg_a.partial_cmp(&avg_b).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(chunk_size, _)| *chunk_size)
        } else {
            None
        }
    }
    
    /// Get success rate for a format
    pub fn get_success_rate(&self, format: &str) -> f32 {
        let memories = self.memories.read();
        
        if let Some(format_memories) = memories.get(format) {
            if format_memories.is_empty() {
                return 1.0; // Default: assume success
            }
            
            let successes = format_memories.iter().filter(|m| m.success).count();
            successes as f32 / format_memories.len() as f32
        } else {
            1.0
        }
    }
    
    /// Clear old memories (older than max_age_seconds)
    pub fn cleanup_old(&self, max_age_seconds: u64) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let mut memories = self.memories.write();
        
        for format_memories in memories.values_mut() {
            format_memories.retain(|m| now.saturating_sub(m.timestamp) < max_age_seconds);
        }
        
        // Remove empty entries
        memories.retain(|_, v| !v.is_empty());
    }
    
    /// Get statistics for a format
    pub fn get_statistics(&self, format: &str) -> Option<FormatStatistics> {
        let memories = self.memories.read();
        
        if let Some(format_memories) = memories.get(format) {
            if format_memories.is_empty() {
                return None;
            }
            
            let total = format_memories.len();
            let successes = format_memories.iter().filter(|m| m.success).count();
            let avg_compression = format_memories.iter().map(|m| m.compression_ratio_achieved).sum::<f32>() / total as f32;
            let avg_transfer_time = format_memories.iter().map(|m| m.transfer_time_ms).sum::<u64>() / total as u64;
            
            Some(FormatStatistics {
                total_transfers: total,
                success_rate: successes as f32 / total as f32,
                avg_compression_ratio: avg_compression,
                avg_transfer_time_ms: avg_transfer_time,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct FormatStatistics {
    pub total_transfers: usize,
    pub success_rate: f32,
    pub avg_compression_ratio: f32,
    pub avg_transfer_time_ms: u64,
}

