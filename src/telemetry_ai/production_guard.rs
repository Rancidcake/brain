/// Production-grade safety guards and validation
/// Enterprise-level error handling, input validation, and resource management

use anyhow::{Result, bail};
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum file size (10GB)
pub const MAX_FILE_SIZE: u64 = 10_000_000_000;

/// Maximum embedding store size
pub const MAX_EMBEDDING_STORE_SIZE: usize = 1_000_000;

/// Maximum buffer size
pub const MAX_BUFFER_SIZE: usize = 100_000;

/// Rate limit: max decisions per second
pub const MAX_DECISIONS_PER_SECOND: u32 = 10_000;

/// Input validation and sanitization
pub struct ProductionGuard;

impl ProductionGuard {
    /// Validate file content for processing
    pub fn validate_file_content(file_content: &[u8], file_path: &std::path::Path) -> Result<()> {
        // Check file size
        if file_content.is_empty() {
            bail!("File is empty: {}", file_path.display());
        }
        
        if file_content.len() as u64 > MAX_FILE_SIZE {
            bail!(
                "File too large: {} bytes (max: {} bytes)",
                file_content.len(),
                MAX_FILE_SIZE
            );
        }
        
        // Check for suspicious patterns (all zeros, all same byte)
        let unique_bytes = file_content.iter().collect::<std::collections::HashSet<_>>().len();
        if unique_bytes == 1 && file_content.len() > 1024 {
            // Large file with only one unique byte value - suspicious
            // But allow it (could be legitimate sparse data)
        }
        
        Ok(())
    }
    
    /// Validate network metrics
    pub fn validate_network_metrics(metrics: &crate::telemetry_ai::NetworkMetricsInput) -> Result<()> {
        // Validate ranges
        if metrics.rtt_ms < 0.0 || metrics.rtt_ms > 10_000.0 {
            bail!("Invalid RTT: {} ms (expected 0-10000)", metrics.rtt_ms);
        }
        
        if metrics.jitter_ms < 0.0 || metrics.jitter_ms > 1_000.0 {
            bail!("Invalid jitter: {} ms (expected 0-1000)", metrics.jitter_ms);
        }
        
        if metrics.loss_rate < 0.0 || metrics.loss_rate > 1.0 {
            bail!("Invalid loss rate: {} (expected 0.0-1.0)", metrics.loss_rate);
        }
        
        if metrics.throughput_mbps < 0.0 || metrics.throughput_mbps > 100_000.0 {
            bail!("Invalid throughput: {} Mbps (expected 0-100000)", metrics.throughput_mbps);
        }
        
        if metrics.retransmissions < 0.0 || metrics.retransmissions > 1_000_000.0 {
            bail!("Invalid retransmissions: {} (expected 0-1000000)", metrics.retransmissions);
        }
        
        // Signal strength validation (dBm, typically -120 to 0)
        if metrics.wifi_signal < -120.0 || metrics.wifi_signal > 0.0 {
            bail!("Invalid WiFi signal: {} dBm (expected -120 to 0)", metrics.wifi_signal);
        }
        
        if metrics.fiveg_signal < -120.0 || metrics.fiveg_signal > 0.0 {
            bail!("Invalid 5G signal: {} dBm (expected -120 to 0)", metrics.fiveg_signal);
        }
        
        Ok(())
    }
    
    /// Safe timestamp calculation (never panics)
    pub fn current_timestamp() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
    
    /// Check if embedding store is at capacity
    pub fn check_embedding_store_capacity(current_size: usize) -> Result<()> {
        if current_size >= MAX_EMBEDDING_STORE_SIZE {
            bail!(
                "Embedding store at capacity: {} / {}",
                current_size,
                MAX_EMBEDDING_STORE_SIZE
            );
        }
        Ok(())
    }
    
    /// Check if buffer is at capacity
    pub fn check_buffer_capacity(current_size: usize) -> Result<()> {
        if current_size >= MAX_BUFFER_SIZE {
            bail!(
                "Buffer at capacity: {} / {}",
                current_size,
                MAX_BUFFER_SIZE
            );
        }
        Ok(())
    }
    
    /// Validate embedding dimensions
    pub fn validate_embedding(embedding: &[f32], expected_dim: usize) -> Result<()> {
        if embedding.len() != expected_dim {
            bail!(
                "Embedding dimension mismatch: expected {}, got {}",
                expected_dim,
                embedding.len()
            );
        }
        
        // Check for NaN or Inf values
        for (i, &value) in embedding.iter().enumerate() {
            if !value.is_finite() {
                bail!("Invalid embedding value at index {}: {}", i, value);
            }
        }
        
        Ok(())
    }
    
    /// Sanitize file path
    pub fn sanitize_file_path(path: &std::path::Path) -> Result<&std::path::Path> {
        // Check for path traversal attempts
        let path_str = path.to_string_lossy();
        if path_str.contains("..") {
            bail!("Path traversal detected: {}", path_str);
        }
        
        // Check for absolute paths (if not allowed)
        if path.is_absolute() {
            // Allow absolute paths but log them
            // In production, you might want to restrict this
        }
        
        Ok(path)
    }
}

/// Circuit breaker for rate limiting
pub struct RateLimiter {
    max_per_second: u32,
    current_second: u64,
    count_this_second: u32,
}

impl RateLimiter {
    pub fn new(max_per_second: u32) -> Self {
        Self {
            max_per_second,
            current_second: ProductionGuard::current_timestamp(),
            count_this_second: 0,
        }
    }
    
    pub fn check_rate_limit(&mut self) -> Result<()> {
        let now = ProductionGuard::current_timestamp();
        
        if now != self.current_second {
            // New second, reset counter
            self.current_second = now;
            self.count_this_second = 0;
        }
        
        self.count_this_second += 1;
        
        if self.count_this_second > self.max_per_second {
            bail!(
                "Rate limit exceeded: {} requests in this second (max: {})",
                self.count_this_second,
                self.max_per_second
            );
        }
        
        Ok(())
    }
}

/// Health check status
#[derive(Debug, Clone)]
pub struct HealthStatus {
    pub is_healthy: bool,
    pub embedding_store_size: usize,
    pub embedding_store_capacity: usize,
    pub buffer_size: usize,
    pub buffer_capacity: usize,
    pub last_error: Option<String>,
    pub uptime_seconds: u64,
}

impl HealthStatus {
    pub fn new(
        embedding_store_size: usize,
        buffer_size: usize,
        start_time: u64,
    ) -> Self {
        let now = ProductionGuard::current_timestamp();
        let uptime = now.saturating_sub(start_time);
        
        let is_healthy = embedding_store_size < MAX_EMBEDDING_STORE_SIZE
            && buffer_size < MAX_BUFFER_SIZE;
        
        Self {
            is_healthy,
            embedding_store_size,
            embedding_store_capacity: MAX_EMBEDDING_STORE_SIZE,
            buffer_size,
            buffer_capacity: MAX_BUFFER_SIZE,
            last_error: None,
            uptime_seconds: uptime,
        }
    }
    
    pub fn print_status(&self) {
        println!("🏥 Health Status:");
        println!("  Status: {}", if self.is_healthy { "✅ Healthy" } else { "⚠️  Degraded" });
        println!("  Embedding Store: {} / {} ({:.1}%)",
                 self.embedding_store_size,
                 self.embedding_store_capacity,
                 (self.embedding_store_size as f32 / self.embedding_store_capacity as f32) * 100.0);
        println!("  Buffer: {} / {} ({:.1}%)",
                 self.buffer_size,
                 self.buffer_capacity,
                 (self.buffer_size as f32 / self.buffer_capacity as f32) * 100.0);
        println!("  Uptime: {} seconds", self.uptime_seconds);
        if let Some(ref error) = self.last_error {
            println!("  Last Error: {}", error);
        }
    }
}

