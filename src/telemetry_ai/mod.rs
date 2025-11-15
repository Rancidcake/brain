// use ndarray::Array2; // Not currently used
use ort::Session;
use std::sync::Arc;
use anyhow::{Result, Context};

mod vector_store;
mod network_quality;
mod buffer;
mod file_format;
mod context_memory;
mod compression_decision;
mod priority_tagger;
mod chunking_strategy;
mod transfer_context;
mod latency_benchmark;
mod production_guard;
mod content_analyzer;

use vector_store::SimpleVectorStore;
use network_quality::{NetworkQuality, NetworkAction};
pub use buffer::{TelemetryBuffer, BufferedChunk, BufferStatus};
pub use file_format::{FileFormatInfo, DetectedFormat, CompressionAlgorithm, FileMetadata};
pub use context_memory::{ContextMemory, TransferMemory, FormatStatistics};
pub use compression_decision::CompressionDecision;
pub use priority_tagger::PriorityAssignment;
pub use chunking_strategy::ChunkingStrategy;
pub use transfer_context::TransferContext;
pub use latency_benchmark::{LatencyBreakdown, LatencyStats, LatencyBenchmark};
pub use production_guard::{ProductionGuard, RateLimiter, HealthStatus, MAX_FILE_SIZE, MAX_EMBEDDING_STORE_SIZE, MAX_BUFFER_SIZE};
pub use content_analyzer::{ContentAnalyzer, ContentPriority};

/// Network metrics input (simplified for high-level API)
#[derive(Debug, Clone)]
pub struct NetworkMetricsInput {
    pub rtt_ms: f32,
    pub jitter_ms: f32,
    pub loss_rate: f32,
    pub throughput_mbps: f32,
    pub retransmissions: f32,
    pub queue_p0: f32,
    pub queue_p1: f32,
    pub queue_p2: f32,
    pub p0_rate: f32,
    pub p1_rate: f32,
    pub p2_rate: f32,
    pub wifi_signal: f32,
    pub fiveg_signal: f32,
    pub starlink_latency: f32,
    pub session_state: f32, // 0=ACTIVE, 1=BREAK
    pub retries: f32,
}

impl Default for NetworkMetricsInput {
    fn default() -> Self {
        Self {
            rtt_ms: 15.0,
            jitter_ms: 2.0,
            loss_rate: 0.001,
            throughput_mbps: 100.0,
            retransmissions: 0.0,
            queue_p0: 0.0,
            queue_p1: 0.0,
            queue_p2: 0.0,
            p0_rate: 0.0,
            p1_rate: 0.0,
            p2_rate: 0.0,
            wifi_signal: -50.0,
            fiveg_signal: -60.0,
            starlink_latency: 40.0,
            session_state: 0.0,
            retries: 0.0,
        }
    }
}

/// File type classification for transfer optimization
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    Media = 0,      // Video, audio files (large, streaming-friendly)
    Document = 1,   // PDFs, office docs (medium, compressible)
    Data = 2,       // Database, logs (variable, may need integrity)
    Archive = 3,   // ZIP, TAR (already compressed)
    Binary = 4,     // Executables, firmware (critical integrity)
    Unknown = 5,    // Unknown type
}

impl From<u32> for FileType {
    fn from(value: u32) -> Self {
        match value {
            0 => FileType::Media,
            1 => FileType::Document,
            2 => FileType::Data,
            3 => FileType::Archive,
            4 => FileType::Binary,
            _ => FileType::Unknown,
        }
    }
}

/// File priority level for transfer scheduling
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilePriority {
    Critical = 0,   // Emergency, real-time critical
    High = 1,       // Important, time-sensitive
    Normal = 2,     // Standard priority
    Low = 3,        // Background, bulk transfers
}

impl From<u32> for FilePriority {
    fn from(value: u32) -> Self {
        match value {
            0 => FilePriority::Critical,
            1 => FilePriority::High,
            2 => FilePriority::Normal,
            _ => FilePriority::Low,
        }
    }
}

/// Input features for the AI decision model
#[derive(Debug, Clone)]
pub struct AiInput {
    // Network metrics (existing)
    pub rtt_ms: f32,
    pub jitter_ms: f32,
    pub loss_rate: f32,
    pub throughput_mbps: f32,
    pub retransmissions: f32,
    pub queue_p0: f32,
    pub queue_p1: f32,
    pub queue_p2: f32,
    pub p0_rate: f32,
    pub p1_rate: f32,
    pub p2_rate: f32,
    pub wifi_signal: f32,
    pub fiveg_signal: f32,
    pub starlink_latency: f32,
    pub session_state: f32, // 0=ACTIVE, 1=BREAK
    
    // Embeddings (existing)
    pub embed_current: [f32; 128], // from ONNX embedding model
    pub embed_context: [f32; 128],  // from HNSW nearest neighbor
    
    // Chunk metadata (existing)
    pub chunk_size: f32,
    pub retries: f32,
    
    // File transfer metadata (NEW)
    /// Total file size in bytes (0.0 if not a file transfer)
    pub file_size: f32,
    /// File type (0=Media, 1=Document, 2=Data, 3=Archive, 4=Binary, 5=Unknown)
    pub file_type: f32,
    /// File priority (0=Critical, 1=High, 2=Normal, 3=Low)
    pub file_priority: f32,
    /// Transfer progress (0.0-1.0, 1.0 = complete)
    pub transfer_progress: f32,
    /// Bytes transferred so far
    pub bytes_transferred: f32,
    /// Whether integrity check is required (1.0=yes, 0.0=no)
    pub requires_integrity_check: f32,
    /// Number of failed integrity checks (0.0+)
    pub integrity_check_failures: f32,
    /// Whether this is a resume/retry of previous transfer (1.0=yes, 0.0=no)
    pub is_resume: f32,
}

/// Route decision enum
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteDecision {
    FiveG = 0,
    WiFi = 1,
    Starlink = 2,
    Multipath = 3,
}

impl From<u32> for RouteDecision {
    fn from(value: u32) -> Self {
        match value {
            0 => RouteDecision::FiveG,
            1 => RouteDecision::WiFi,
            2 => RouteDecision::Starlink,
            3 => RouteDecision::Multipath,
            _ => RouteDecision::FiveG, // default fallback
        }
    }
}

/// Severity classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    High = 0,
    Low = 1,
}

impl From<u32> for Severity {
    fn from(value: u32) -> Self {
        match value {
            0 => Severity::High,
            _ => Severity::Low,
        }
    }
}

/// Transfer status for real-time monitoring
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferStatus {
    Pending = 0,       // Waiting to start
    InProgress = 1,    // Actively transferring
    Paused = 2,        // Paused (network issues)
    Verifying = 3,     // Integrity check in progress
    Completed = 4,     // Successfully completed
    Failed = 5,        // Transfer failed
    Corrupted = 6,     // Integrity check failed
}

impl From<u32> for TransferStatus {
    fn from(value: u32) -> Self {
        match value {
            0 => TransferStatus::Pending,
            1 => TransferStatus::InProgress,
            2 => TransferStatus::Paused,
            3 => TransferStatus::Verifying,
            4 => TransferStatus::Completed,
            5 => TransferStatus::Failed,
            _ => TransferStatus::Corrupted,
        }
    }
}

/// Integrity check method
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityMethod {
    None = 0,          // No integrity check
    Checksum = 1,      // Simple checksum (fast)
    CRC32 = 2,         // CRC32 (balanced)
    SHA256 = 3,        // SHA256 (strong, slower)
    Parallel = 4,      // Transfer + verify in parallel
}

impl From<u32> for IntegrityMethod {
    fn from(value: u32) -> Self {
        match value {
            0 => IntegrityMethod::None,
            1 => IntegrityMethod::Checksum,
            2 => IntegrityMethod::CRC32,
            3 => IntegrityMethod::SHA256,
            _ => IntegrityMethod::Parallel,
        }
    }
}

/// AI decision output struct
#[derive(Debug, Clone)]
pub struct AiDecision {
    // Routing and scheduling (existing)
    pub route: RouteDecision,
    pub severity: Severity,
    pub p2_enable: bool,
    pub congestion_predicted: bool,
    pub wfq_p0_weight: u32,
    pub wfq_p1_weight: u32,
    pub wfq_p2_weight: u32,
    
    // Data optimization (existing)
    /// Whether this data should be sent (false if redundant)
    pub should_send: bool,
    /// Similarity score to previous data (0.0-1.0, 1.0 = identical)
    pub similarity_score: f32,
    /// Compression/optimization recommendation
    pub optimization_hint: OptimizationHint,
    
    // Network quality (existing)
    /// Network quality assessment
    pub network_quality: NetworkQuality,
    /// Should buffer data (network too bad to send)
    pub should_buffer: bool,
    /// Retry strategy recommendation
    pub retry_strategy: RetryStrategy,
    
    // File transfer features (NEW)
    /// Recommended chunk size for file transfer (bytes)
    pub recommended_chunk_size: u32,
    /// Whether to enable parallel transfers (multiple chunks simultaneously)
    pub enable_parallel_transfer: bool,
    /// Number of parallel streams to use (1-8)
    pub parallel_streams: u8,
    /// Integrity check method to use
    pub integrity_method: IntegrityMethod,
    /// Whether to verify integrity after transfer
    pub verify_after_transfer: bool,
    /// Current transfer status
    pub transfer_status: TransferStatus,
    /// Estimated time to completion (seconds, 0.0 if unknown)
    pub estimated_completion_time: f32,
    /// Recommended action for current transfer
    pub transfer_action: TransferAction,
}

/// Transfer action recommendation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferAction {
    Continue = 0,      // Continue normal transfer
    Pause = 1,        // Pause and wait for better network
    Resume = 2,       // Resume paused transfer
    Retry = 3,        // Retry failed transfer
    SwitchRoute = 4,  // Switch to different network route
    Compress = 5,     // Compress before transfer
    Split = 6,        // Split into smaller chunks
}

/// Optimization hints based on data patterns
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptimizationHint {
    SendFull,      // Send full data (new/important)
    SendDelta,     // Send only changes (similar data)
    Skip,          // Skip sending (redundant)
    Compress,      // Compress before sending (repetitive pattern)
}

/// Retry strategy for patchy networks
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryStrategy {
    Immediate,     // Retry immediately (good network)
    Exponential,   // Exponential backoff (patchy network)
    Aggressive,    // Aggressive retries (critical data)
    Buffer,        // Buffer and retry later (network down)
}

/// Vector store for context retrieval
/// Currently uses a simple cosine similarity implementation
/// Can be swapped with HNSW implementation when dependency issues are resolved
pub type HnswContextStore = SimpleVectorStore;

/// Telemetry AI decision engine
pub struct TelemetryAi {
    slm_session: Option<Arc<Session>>,
    embedder_session: Option<Arc<Session>>,
    context_store: Arc<parking_lot::RwLock<HnswContextStore>>,
    context_memory: Arc<ContextMemory>,
    start_time: u64, // For uptime tracking
}

impl TelemetryAi {
    /// Initialize the telemetry AI system
    /// 
    /// # Arguments
    /// * `slm_model_path` - Path to the SLM ONNX model file (slm.onnx)
    /// * `embedder_model_path` - Path to the embedder ONNX model file (embedder.onnx)
    pub fn new(_slm_model_path: &str, _embedder_model_path: &str) -> Result<Self> {
        // Initialize vector store (128-dimensional embeddings)
        let context_store = Arc::new(parking_lot::RwLock::new(
            HnswContextStore::new(128)
        ));
        
        // Initialize context memory (learns from past transfers)
        let context_memory = Arc::new(ContextMemory::new(100)); // Keep last 100 transfers per format

        Ok(Self {
            slm_session: None,
            embedder_session: None,
            context_store,
            context_memory,
            start_time: ProductionGuard::current_timestamp(),
        })
    }
    
    /// Get context memory for learning from past transfers
    pub fn context_memory(&self) -> Arc<ContextMemory> {
        self.context_memory.clone()
    }
    
    /// Smart file transfer decision - comprehensive AI assistance for file transfers
    /// This is the main API for your smart file transfer system
    /// 
    /// # Arguments
    /// * `file_path` - Path to the file (for format detection)
    /// * `file_content` - File content bytes
    /// * `network_metrics` - Current network conditions
    /// * `is_user_requested` - Whether user explicitly requested this transfer
    /// * `is_time_sensitive` - Whether transfer is time-sensitive
    /// * `latency_budget_ms` - Maximum acceptable latency for compression (default: 10ms)
    /// 
    /// # Returns
    /// Complete transfer plan with all decisions
    pub fn smart_file_transfer_decision(
        &self,
        file_path: &std::path::Path,
        file_content: &[u8],
        network_metrics: NetworkMetricsInput,
        is_user_requested: bool,
        is_time_sensitive: bool,
        latency_budget_ms: Option<f32>,
    ) -> Result<SmartTransferPlan> {
        let (plan, _) = self.smart_file_transfer_decision_with_latency(
            file_path,
            file_content,
            network_metrics,
            is_user_requested,
            is_time_sensitive,
            latency_budget_ms,
        )?;
        Ok(plan)
    }
    
    /// Smart file transfer decision with latency measurement
    pub fn smart_file_transfer_decision_with_latency(
        &self,
        file_path: &std::path::Path,
        file_content: &[u8],
        network_metrics: NetworkMetricsInput,
        is_user_requested: bool,
        is_time_sensitive: bool,
        latency_budget_ms: Option<f32>,
    ) -> Result<(SmartTransferPlan, LatencyBreakdown)> {
        // Production-grade input validation
        ProductionGuard::sanitize_file_path(file_path)
            .context("Invalid file path")?;
        ProductionGuard::validate_file_content(file_content, file_path)
            .context("File content validation failed")?;
        ProductionGuard::validate_network_metrics(&network_metrics)
            .context("Network metrics validation failed")?;
        
        let start = std::time::Instant::now();
        let mut breakdown = LatencyBreakdown::new();
        let latency_budget = latency_budget_ms.unwrap_or(10.0);
        
        // 1. Detect file format and extract metadata
        let (file_info, elapsed) = latency_benchmark::time_op_result("format_detection", || 
            FileFormatInfo::detect(file_path, file_content))?;
        breakdown.format_detection_ms = elapsed;
        
        // 1.5. Fast content analysis for priority detection (NEW - < 0.1ms)
        let (content_priority, elapsed) = latency_benchmark::time_op("content_analysis", ||
            ContentAnalyzer::analyze(file_content));
        breakdown.priority_assignment_ms += elapsed; // Add to priority time
        
        // 2. Assess network quality
        let (network_quality, elapsed) = latency_benchmark::time_op("network_assessment", ||
            NetworkQuality::assess(&network_metrics));
        breakdown.network_assessment_ms = elapsed;
        
        // 3. Assign priority (with content analysis boost and optional extended context)
        let (priority, elapsed) = latency_benchmark::time_op("priority_assignment", ||
            PriorityAssignment::assign_with_content(
                &file_info,
                file_content.len() as u64,
                &network_quality,
                is_user_requested,
                is_time_sensitive,
                None, // TODO: Pass TransferContext when available
                &content_priority, // NEW: Content-based priority boost
            ));
        breakdown.priority_assignment_ms += elapsed;
        
        // 4. Determine compression strategy
        let (compression, elapsed) = latency_benchmark::time_op("compression_decision", ||
            CompressionDecision::decide(
                &file_info,
                &network_quality,
                Some(&self.context_memory),
                latency_budget,
            ));
        breakdown.compression_decision_ms = elapsed;
        
        // 5. Determine chunking strategy
        let (chunking, elapsed) = latency_benchmark::time_op("chunking_decision", ||
            ChunkingStrategy::determine(
                &file_info,
                file_content.len() as u64,
                &network_quality,
                Some(&self.context_memory),
            ));
        breakdown.chunking_decision_ms = elapsed;
        
        // 6. Generate embedding for redundancy detection
        let (embedding, elapsed) = latency_benchmark::time_op_result("embedding_generation", ||
            self.embed_chunk(file_content))?;
        breakdown.embedding_generation_ms = elapsed;
        
        // 7. Check redundancy
        let ((similarity_score, is_redundant), elapsed) = latency_benchmark::time_op_result("redundancy_check", ||
            self.check_redundancy(&embedding, 
                network_quality.adaptive_redundancy_threshold()))?;
        breakdown.redundancy_check_ms = elapsed;
        
        // 8. Make routing and scheduling decisions
        let ai_input = AiInput {
            rtt_ms: network_metrics.rtt_ms,
            jitter_ms: network_metrics.jitter_ms,
            loss_rate: network_metrics.loss_rate,
            throughput_mbps: network_metrics.throughput_mbps,
            retransmissions: network_metrics.retransmissions,
            queue_p0: network_metrics.queue_p0,
            queue_p1: network_metrics.queue_p1,
            queue_p2: network_metrics.queue_p2,
            p0_rate: network_metrics.p0_rate,
            p1_rate: network_metrics.p1_rate,
            p2_rate: network_metrics.p2_rate,
            wifi_signal: network_metrics.wifi_signal,
            fiveg_signal: network_metrics.fiveg_signal,
            starlink_latency: network_metrics.starlink_latency,
            session_state: network_metrics.session_state,
            embed_current: embedding,
            embed_context: {
                let store = self.context_store.read();
                store.get_context(&embedding)
                    .unwrap_or_else(|_| {
                        // Fallback to zero vector if context retrieval fails
                        [0.0; 128]
                    })
            },
            chunk_size: chunking.chunk_size as f32,
            retries: network_metrics.retries,
            file_size: file_content.len() as f32,
            file_type: file_info.format.to_file_type() as u32 as f32,
            file_priority: priority.priority as u32 as f32,
            transfer_progress: 0.0,
            bytes_transferred: 0.0,
            requires_integrity_check: if matches!(file_info.format.to_file_type(), FileType::Binary) { 1.0 } else { 0.0 },
            integrity_check_failures: 0.0,
            is_resume: 0.0,
        };
        
        let (mut decision, elapsed) = latency_benchmark::time_op_result("routing_decision", ||
            self.ai_decide(&ai_input))?;
        breakdown.routing_decision_ms = elapsed;
        
        decision.network_quality = network_quality;
        decision.should_send = !is_redundant;
        decision.similarity_score = similarity_score;
        
        // 9. Store embedding if not redundant
        if !is_redundant {
            self.insert_embedding(&embedding)?;
        }
        
        breakdown.total_ms = start.elapsed().as_secs_f64() * 1000.0;
        
        let plan = SmartTransferPlan {
            file_info,
            priority,
            compression,
            chunking,
            routing: decision.route,
            network_quality,
            should_send: !is_redundant,
            similarity_score,
            wfq_weights: (decision.wfq_p0_weight, decision.wfq_p1_weight, decision.wfq_p2_weight),
            p2_enabled: decision.p2_enable,
            congestion_predicted: decision.congestion_predicted,
            retry_strategy: decision.retry_strategy,
            should_buffer: decision.should_buffer,
            integrity_method: decision.integrity_method,
            estimated_completion_time: decision.estimated_completion_time,
        };
        
        Ok((plan, breakdown))
    }
    
    /// Record transfer completion for learning
    pub fn record_transfer_completion(
        &self,
        file_format: &str,
        file_size: u64,
        compression_used: &str,
        compression_ratio_achieved: f32,
        chunk_size_used: u32,
        network_quality_score: f32,
        transfer_time_ms: u64,
        success: bool,
        retry_count: u32,
    ) {
        let memory = TransferMemory {
            file_format: file_format.to_string(),
            file_size,
            compression_used: compression_used.to_string(),
            compression_ratio_achieved,
            chunk_size_used,
            network_quality_score,
            transfer_time_ms,
            success,
            retry_count,
            timestamp: ProductionGuard::current_timestamp(),
        };
        
        self.context_memory.remember(file_format, memory);
    }
    
    /// Generate embedding from telemetry chunk data
    /// 
    /// # Arguments
    /// * `chunk_data` - Raw telemetry data (will be padded/truncated to 1024 floats)
    /// 
    /// # Returns
    /// 128-dimensional embedding vector
    pub fn embed_chunk(&self, chunk_data: &[u8]) -> Result<[f32; 128]> {
        // Generate a synthetic embedding based on chunk data hash
        // This is a placeholder until models are available
        let mut embedding = [0.0f32; 128];
        
        // Simple hash-based embedding: use bytes as seed
        let mut hasher = 0u32;
        for byte in chunk_data.iter() {
            hasher = hasher.wrapping_mul(31).wrapping_add(*byte as u32);
        }
        
        // Generate 128 float values from the hash
        let mut rng_state = hasher;
        for i in 0..128 {
            rng_state = rng_state.wrapping_mul(1103515245).wrapping_add(12345);
            embedding[i] = ((rng_state >> 16) as f32 / 32768.0) * 2.0 - 1.0;
        }
        
        Ok(embedding)
    }
    
    /// Check if data is redundant (too similar to previous data)
    /// 
    /// # Arguments
    /// * `embedding` - Current chunk embedding
    /// * `similarity_threshold` - Threshold above which data is considered redundant (default: 0.95)
    /// 
    /// # Returns
    /// (similarity_score, is_redundant)
    pub fn check_redundancy(
        &self,
        embedding: &[f32; 128],
        similarity_threshold: f32,
    ) -> Result<(f32, bool)> {
        let store = self.context_store.read();
        
        if store.is_empty() {
            // No previous data, not redundant
            return Ok((0.0, false));
        }
        
        // Find most similar past embedding
        let neighbors = store.query(embedding, 1)?;
        
        if neighbors.is_empty() {
            return Ok((0.0, false));
        }
        
        // Calculate similarity
        let similarity = vector_store::SimpleVectorStore::cosine_similarity(
            embedding,
            &neighbors[0]
        );
        
        let is_redundant = similarity >= similarity_threshold;
        
        Ok((similarity, is_redundant))
    }
    
    /// Process a telemetry chunk end-to-end and get decision
    /// This is the main high-level API - handles everything automatically
    /// 
    /// # Arguments
    /// * `chunk_data` - Raw telemetry chunk bytes
    /// * `network_metrics` - Network metrics (RTT, jitter, etc.)
    /// * `redundancy_threshold` - Similarity threshold for redundancy detection (default: 0.95)
    /// 
    /// # Returns
    /// AI decision with routing, scheduling, congestion predictions, and redundancy detection
    pub fn process_chunk(
        &self,
        chunk_data: &[u8],
        network_metrics: NetworkMetricsInput,
    ) -> Result<AiDecision> {
        self.process_chunk_with_threshold(chunk_data, network_metrics, 0.95)
    }
    
    /// Process a file transfer chunk with file-specific metadata
    /// Optimized for file transfer scenarios with integrity checks and progress tracking
    /// 
    /// # Arguments
    /// * `chunk_data` - File chunk bytes
    /// * `network_metrics` - Network metrics
    /// * `file_size` - Total file size in bytes
    /// * `file_type` - File type classification
    /// * `file_priority` - File priority level
    /// * `bytes_transferred` - Bytes already transferred
    /// * `requires_integrity_check` - Whether integrity verification is required
    /// * `integrity_check_failures` - Number of previous integrity check failures
    /// * `is_resume` - Whether this is resuming a previous transfer
    /// 
    /// # Returns
    /// AI decision optimized for file transfer with integrity checks and status tracking
    pub fn process_file_transfer(
        &self,
        chunk_data: &[u8],
        network_metrics: NetworkMetricsInput,
        file_size: u64,
        file_type: FileType,
        file_priority: FilePriority,
        bytes_transferred: u64,
        requires_integrity_check: bool,
        integrity_check_failures: u32,
        is_resume: bool,
    ) -> Result<AiDecision> {
        // Assess network quality
        let network_quality = NetworkQuality::assess(&network_metrics);
        
        // Generate embedding
        let embedding = self.embed_chunk(chunk_data)?;
        
        // Get context embedding
        let context_embedding = {
            let store = self.context_store.read();
            store.get_context(&embedding)
                .context("Failed to retrieve context")?
        };
        
        // Calculate transfer progress
        let transfer_progress = if file_size > 0 {
            (bytes_transferred as f32 / file_size as f32).min(1.0)
        } else {
            0.0
        };
        
        // Build AI input with file transfer metadata
        let ai_input = AiInput {
            rtt_ms: network_metrics.rtt_ms,
            jitter_ms: network_metrics.jitter_ms,
            loss_rate: network_metrics.loss_rate,
            throughput_mbps: network_metrics.throughput_mbps,
            retransmissions: network_metrics.retransmissions,
            queue_p0: network_metrics.queue_p0,
            queue_p1: network_metrics.queue_p1,
            queue_p2: network_metrics.queue_p2,
            p0_rate: network_metrics.p0_rate,
            p1_rate: network_metrics.p1_rate,
            p2_rate: network_metrics.p2_rate,
            wifi_signal: network_metrics.wifi_signal,
            fiveg_signal: network_metrics.fiveg_signal,
            starlink_latency: network_metrics.starlink_latency,
            session_state: network_metrics.session_state,
            embed_current: embedding,
            embed_context: context_embedding,
            chunk_size: chunk_data.len() as f32,
            retries: network_metrics.retries,
            // File transfer metadata
            file_size: file_size as f32,
            file_type: file_type as u32 as f32,
            file_priority: file_priority as u32 as f32,
            transfer_progress,
            bytes_transferred: bytes_transferred as f32,
            requires_integrity_check: if requires_integrity_check { 1.0 } else { 0.0 },
            integrity_check_failures: integrity_check_failures as f32,
            is_resume: if is_resume { 1.0 } else { 0.0 },
        };
        
        // Make base decision
        let mut decision = self.ai_decide(&ai_input)?;
        
        // Add network quality
        decision.network_quality = network_quality;
        
        // File transfer specific logic
        decision.should_send = true; // Always send file chunks (no redundancy check for files)
        decision.similarity_score = 0.0; // Not applicable for file transfers
        
        // Determine integrity check method based on file type and priority
        decision.integrity_method = if !requires_integrity_check {
            IntegrityMethod::None
        } else if file_priority == FilePriority::Critical || file_type == FileType::Binary {
            IntegrityMethod::SHA256  // Strong integrity for critical/binary files
        } else if file_size > 100_000_000 { // > 100MB
            IntegrityMethod::CRC32  // Balanced for large files
        } else {
            IntegrityMethod::Checksum  // Fast for smaller files
        };
        
        decision.verify_after_transfer = requires_integrity_check;
        
        // Determine recommended chunk size based on network and file size
        decision.recommended_chunk_size = if network_quality.is_patchy {
            // Smaller chunks on patchy networks for better resume capability
            if file_size > 10_000_000 {
                64 * 1024  // 64KB for large files
            } else {
                32 * 1024  // 32KB for smaller files
            }
        } else if file_size > 100_000_000 {
            1024 * 1024  // 1MB for large files on good networks
        } else {
            256 * 1024  // 256KB default
        };
        
        // Enable parallel transfer for large files on good networks
        decision.enable_parallel_transfer = file_size > 10_000_000 && network_quality.score > 0.7;
        decision.parallel_streams = if decision.enable_parallel_transfer {
            // More streams for better networks
            if network_quality.score > 0.9 {
                4
            } else {
                2
            }
        } else {
            1
        };
        
        // Determine transfer status
        decision.transfer_status = if integrity_check_failures > 2 {
            TransferStatus::Corrupted
        } else if !network_quality.is_connected || network_quality.score < 0.3 {
            TransferStatus::Paused
        } else if transfer_progress >= 1.0 {
            TransferStatus::Completed
        } else {
            TransferStatus::InProgress
        };
        
        // Estimate completion time
        decision.estimated_completion_time = if network_metrics.throughput_mbps > 0.0 && file_size > bytes_transferred {
            let remaining_bytes = (file_size - bytes_transferred) as f32;
            let remaining_mbits = remaining_bytes * 8.0 / 1_000_000.0;
            remaining_mbits / network_metrics.throughput_mbps
        } else {
            0.0
        };
        
        // Determine transfer action
        decision.transfer_action = if integrity_check_failures > 2 {
            TransferAction::Retry
        } else if !network_quality.is_connected {
            TransferAction::Pause
        } else if is_resume {
            TransferAction::Resume
        } else if network_quality.is_patchy && file_type == FileType::Document {
            TransferAction::Compress
        } else if network_quality.score < 0.5 && decision.route != RouteDecision::Multipath {
            TransferAction::SwitchRoute
        } else if file_size > 100_000_000 && network_quality.is_patchy {
            TransferAction::Split
        } else {
            TransferAction::Continue
        };
        
        // Adjust retry strategy for file transfers
        decision.retry_strategy = if integrity_check_failures > 0 {
            RetryStrategy::Aggressive  // Aggressive retry if integrity failed
        } else if !network_quality.is_connected {
            RetryStrategy::Buffer  // Buffer and resume later
        } else if file_priority == FilePriority::Critical {
            RetryStrategy::Aggressive
        } else {
            RetryStrategy::Exponential  // Exponential backoff for file transfers
        };
        
        decision.should_buffer = !network_quality.is_connected || network_quality.score < 0.2;
        
        // Adjust optimization hint for file types
        decision.optimization_hint = match file_type {
            FileType::Archive => OptimizationHint::SendFull,  // Already compressed
            FileType::Document if network_quality.is_patchy => OptimizationHint::Compress,
            FileType::Media => OptimizationHint::SendFull,  // Streaming-friendly
            _ => OptimizationHint::SendFull,
        };
        
        Ok(decision)
    }
    
    /// Process chunk with custom redundancy threshold
    pub fn process_chunk_with_threshold(
        &self,
        chunk_data: &[u8],
        network_metrics: NetworkMetricsInput,
        redundancy_threshold: f32,
    ) -> Result<AiDecision> {
        // 0. Assess network quality FIRST (for adaptive behavior)
        let network_quality = NetworkQuality::assess(&network_metrics);
        
        // Use adaptive threshold if network is patchy
        let effective_threshold = if network_quality.is_patchy {
            network_quality.adaptive_redundancy_threshold()
        } else {
            redundancy_threshold
        };
        
        // 1. Generate embedding from chunk
        let embedding = self.embed_chunk(chunk_data)?;
        
        // 2. Check for redundancy BEFORE storing (with adaptive threshold)
        let (similarity_score, is_redundant) = self.check_redundancy(&embedding, effective_threshold)?;
        
        // 3. Only store if not redundant (to avoid polluting context store)
        if !is_redundant {
            self.insert_embedding(&embedding)?;
        }
        
        // 4. Get context embedding (similar past situations)
        let context_embedding = {
            let store = self.context_store.read();
            store.get_context(&embedding)
                .context("Failed to retrieve context")?
        };
        
        // 5. Build AI input (for telemetry, file transfer fields default to 0)
        let ai_input = AiInput {
            rtt_ms: network_metrics.rtt_ms,
            jitter_ms: network_metrics.jitter_ms,
            loss_rate: network_metrics.loss_rate,
            throughput_mbps: network_metrics.throughput_mbps,
            retransmissions: network_metrics.retransmissions,
            queue_p0: network_metrics.queue_p0,
            queue_p1: network_metrics.queue_p1,
            queue_p2: network_metrics.queue_p2,
            p0_rate: network_metrics.p0_rate,
            p1_rate: network_metrics.p1_rate,
            p2_rate: network_metrics.p2_rate,
            wifi_signal: network_metrics.wifi_signal,
            fiveg_signal: network_metrics.fiveg_signal,
            starlink_latency: network_metrics.starlink_latency,
            session_state: network_metrics.session_state,
            embed_current: embedding,
            embed_context: context_embedding,
            chunk_size: chunk_data.len() as f32,
            retries: network_metrics.retries,
            // File transfer fields (default to 0 for telemetry)
            file_size: 0.0,
            file_type: 5.0, // Unknown
            file_priority: 2.0, // Normal
            transfer_progress: 0.0,
            bytes_transferred: 0.0,
            requires_integrity_check: 0.0,
            integrity_check_failures: 0.0,
            is_resume: 0.0,
        };
        
        // 6. Make decision
        let mut decision = self.ai_decide(&ai_input)?;
        
        // 7. Add redundancy detection results
        decision.similarity_score = similarity_score;
        decision.should_send = !is_redundant;
        
        // 8. Determine optimization hint based on similarity AND network quality
        decision.optimization_hint = if is_redundant {
            OptimizationHint::Skip
        } else if network_quality.should_compress() {
            // Always compress on patchy networks
            OptimizationHint::Compress
        } else if similarity_score > 0.85 {
            OptimizationHint::SendDelta  // Similar but not identical - send only changes
        } else if similarity_score > 0.70 {
            OptimizationHint::Compress   // Some repetition - compress
        } else {
            OptimizationHint::SendFull   // New/unique data - send full
        };
        
        // 9. Add network quality assessment
        decision.network_quality = network_quality;
        
        // 10. Determine if should buffer (network too bad)
        decision.should_buffer = !network_quality.is_connected || network_quality.score < 0.3;
        
        // 11. Determine retry strategy based on network quality
        decision.retry_strategy = if !network_quality.is_connected {
            RetryStrategy::Buffer  // Network down - buffer and retry later
        } else if network_quality.score < 0.4 {
            RetryStrategy::Exponential  // Very patchy - exponential backoff
        } else if decision.severity == Severity::High {
            RetryStrategy::Aggressive  // Critical data - retry aggressively
        } else {
            RetryStrategy::Immediate  // Good network - retry immediately
        };
        
        // 12. Adjust route for patchy networks (prefer multipath if available)
        if network_quality.is_patchy && network_quality.score < 0.5 {
            // Prefer multipath for redundancy on patchy networks
            if decision.route != RouteDecision::Multipath {
                // Only override if not already multipath
                // In real system, check if multipath is available
            }
        }
        
        // 13. Adjust weights for patchy networks (prioritize critical)
        if network_quality.prioritize_critical_only() {
            // Give more weight to priority 0 (critical) on bad networks
            // Rebalance to favor P0: 70% P0, 20% P1, 10% P2
            decision.wfq_p0_weight = 70;
            decision.wfq_p1_weight = 20;
            decision.wfq_p2_weight = 10;
        }
        
        Ok(decision)
    }

    /// Get mutable reference to context store for inserting embeddings
    pub fn context_store(&self) -> Arc<parking_lot::RwLock<HnswContextStore>> {
        self.context_store.clone()
    }
    
    /// Insert an embedding into the context store
    pub fn insert_embedding(&self, embedding: &[f32; 128]) -> Result<usize> {
        let mut store = self.context_store.write();
        store.insert(embedding)
    }

    /// Main decision function - called for each telemetry chunk
    pub fn ai_decide(&self, _input: &AiInput) -> Result<AiDecision> {
        // Return a default decision (models not loaded)
        Ok(AiDecision {
            route: RouteDecision::FiveG,
            severity: Severity::Low,
            p2_enable: false,
            congestion_predicted: false,
            wfq_p0_weight: 60,
            wfq_p1_weight: 30,
            wfq_p2_weight: 10,
            should_send: true,  // Will be updated by process_chunk/process_file_transfer
            similarity_score: 0.0,  // Will be updated by process_chunk
            optimization_hint: OptimizationHint::SendFull,  // Will be updated by process_chunk/process_file_transfer
            network_quality: NetworkQuality {
                score: 1.0,
                is_patchy: false,
                is_connected: true,
                recommended_action: NetworkAction::Normal,
            },  // Will be updated by process_chunk/process_file_transfer
            should_buffer: false,  // Will be updated by process_chunk/process_file_transfer
            retry_strategy: RetryStrategy::Immediate,  // Will be updated by process_chunk/process_file_transfer
            // File transfer fields (defaults, will be updated by process_file_transfer)
            recommended_chunk_size: 256 * 1024,  // 256KB default
            enable_parallel_transfer: false,
            parallel_streams: 1,
            integrity_method: IntegrityMethod::None,
            verify_after_transfer: false,
            transfer_status: TransferStatus::Pending,
            estimated_completion_time: 0.0,
            transfer_action: TransferAction::Continue,
        })
    }

    /// Preprocess input features into a flat vector
    /// Original: 14 numeric + 128 embed_current + 128 embed_context = 270 features
    /// Extended: 14 base + 8 file transfer + 128 embed_current + 128 embed_context = 278 features
    /// Note: Model still expects 270 features, so file transfer features are used for post-processing decisions
    #[allow(dead_code)]
    fn preprocess_features(input: &AiInput, context_embed: &[f32; 128]) -> Vec<f32> {
        let mut features = Vec::with_capacity(270);
        
        // 14 numeric features (as per spec - keep original model input size)
        features.push(input.rtt_ms);
        features.push(input.jitter_ms);
        features.push(input.loss_rate);
        features.push(input.throughput_mbps);
        features.push(input.retransmissions);
        features.push(input.queue_p0);
        features.push(input.queue_p1);
        features.push(input.queue_p2);
        features.push(input.p0_rate);
        features.push(input.p1_rate);
        features.push(input.p2_rate);
        features.push(input.wifi_signal);
        features.push(input.fiveg_signal);
        features.push(input.starlink_latency);
        // Note: session_state, chunk_size, retries are in struct but not counted in "14 numeric"
        // File transfer features are used in post-processing logic, not in model input
        
        // 128 embedding_current
        features.extend_from_slice(&input.embed_current);
        
        // 128 embedding_context
        features.extend_from_slice(context_embed);
        
        // Total: 270 features (maintains compatibility with existing model)
        features
    }

    /// Run ONNX model inference (stub - models not available yet)
    #[allow(dead_code)]
    fn run_inference(_session: &Session, _features: &[f32]) -> Result<AiDecision> {
        // Placeholder - actual inference requires loaded ONNX models
        Ok(AiDecision {
            route: RouteDecision::FiveG,
            severity: Severity::Low,
            p2_enable: false,
            congestion_predicted: false,
            wfq_p0_weight: 60,
            wfq_p1_weight: 30,
            wfq_p2_weight: 10,
            should_send: true,
            similarity_score: 0.0,
            optimization_hint: OptimizationHint::SendFull,
            network_quality: NetworkQuality {
                score: 1.0,
                is_patchy: false,
                is_connected: true,
                recommended_action: NetworkAction::Normal,
            },
            should_buffer: false,
            retry_strategy: RetryStrategy::Immediate,
            recommended_chunk_size: 256 * 1024,
            enable_parallel_transfer: false,
            parallel_streams: 1,
            integrity_method: IntegrityMethod::None,
            verify_after_transfer: false,
            transfer_status: TransferStatus::Pending,
            estimated_completion_time: 0.0,
            transfer_action: TransferAction::Continue,
        })
    }
}

/// Complete smart transfer plan with all AI decisions
#[derive(Debug, Clone)]
pub struct SmartTransferPlan {
    pub file_info: FileFormatInfo,
    pub priority: PriorityAssignment,
    pub compression: CompressionDecision,
    pub chunking: ChunkingStrategy,
    pub routing: RouteDecision,
    pub network_quality: NetworkQuality,
    pub should_send: bool,
    pub similarity_score: f32,
    pub wfq_weights: (u32, u32, u32), // (P0, P1, P2)
    pub p2_enabled: bool,
    pub congestion_predicted: bool,
    pub retry_strategy: RetryStrategy,
    pub should_buffer: bool,
    pub integrity_method: IntegrityMethod,
    pub estimated_completion_time: f32,
}

impl SmartTransferPlan {
    /// Get compression algorithm name for pipeline integration
    pub fn compression_algorithm_name(&self) -> &'static str {
        match self.compression.algorithm {
            CompressionAlgorithm::None => "none",
            CompressionAlgorithm::Lz4 => "lz4",
            CompressionAlgorithm::ZStd => "zstd",
            CompressionAlgorithm::Custom => "custom",
        }
    }
    
    /// Get priority level as u8 (0=Critical, 255=Lowest)
    pub fn priority_level(&self) -> u8 {
        match self.priority.priority {
            FilePriority::Critical => 0,
            FilePriority::High => 1,
            FilePriority::Normal => 2,
            FilePriority::Low => 3,
        }
    }
    
    /// Print human-readable plan summary with detailed reasoning
    pub fn print_summary(&self) {
        println!("📋 Smart Transfer Plan");
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!("📁 File: {} ({})", self.file_info.mime_type, 
                 format_size(self.file_info.size_bytes));
        
        // Priority with detailed breakdown
        println!("🎯 Priority: {:?} (score: {:.2})", self.priority.priority, self.priority.score);
        println!("   {}", self.priority.reasoning);
        println!("   Breakdown: Type={:.2}, Size={:.2}, User={:.2}, Time={:.2}, Network={:.2}",
                 self.priority.factors.file_type_score,
                 self.priority.factors.size_score,
                 self.priority.factors.user_request_score,
                 self.priority.factors.time_sensitivity_score,
                 self.priority.factors.network_adjustment);
        println!();
        
        // Compression decision
        println!("🗜️  Compression: {:?}", self.compression.algorithm);
        println!("   Expected ratio: {:.1}%", self.compression.expected_ratio * 100.0);
        println!("   Latency penalty: {:.1}ms", self.compression.latency_penalty_ms);
        println!("   {}", self.compression.reasoning);
        println!();
        
        // Chunking strategy with dynamic explanation
        println!("📦 Chunking: {} bytes", self.chunking.chunk_size);
        if self.chunking.is_dynamic {
            println!("   Mode: DYNAMIC ({}KB - {}KB, adapts to network)", 
                     self.chunking.min_chunk_size / 1024,
                     self.chunking.max_chunk_size / 1024);
            println!("   Why: Patchy network + large file = adaptive chunking for resilience");
        } else {
            println!("   Mode: STATIC (fixed size)");
            println!("   Why: Stable network or streaming media = predictable chunks");
        }
        println!("   {}", self.chunking.reasoning);
        println!();
        
        // Network and routing
        println!("🌐 Network: Score {:.2} ({})", 
                 self.network_quality.score,
                 if self.network_quality.is_patchy { "PATCHY" } else { "GOOD" });
        println!("🛣️  Route: {:?}", self.routing);
        println!("⚖️  WFQ Weights: P0={}%, P1={}%, P2={}%", 
                 self.wfq_weights.0, self.wfq_weights.1, self.wfq_weights.2);
        println!("📊 P2 Enabled: {}", self.p2_enabled);
        println!();
        
        // Redundancy check
        if self.should_send {
            println!("✅ Should Send: YES");
            println!("   Similarity: {:.1}% (below threshold)", self.similarity_score * 100.0);
        } else {
            println!("⏭️  Should Send: NO (redundant data)");
            println!("   Similarity: {:.1}% (above threshold, skipping to save bandwidth)", 
                     self.similarity_score * 100.0);
        }
        println!();
        
        // Warnings and recommendations
        if self.congestion_predicted {
            println!("⚠️  Congestion predicted in next 200-500ms");
        }
        if self.should_buffer {
            println!("📦 Should buffer data (network too bad to send now)");
        }
        println!("🔄 Retry Strategy: {:?}", self.retry_strategy);
        if self.estimated_completion_time > 0.0 {
            println!("⏱️  Estimated completion: {:.1}s", self.estimated_completion_time);
        }
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preprocess_features() {
        let input = AiInput {
            rtt_ms: 10.0,
            jitter_ms: 2.0,
            loss_rate: 0.01,
            throughput_mbps: 100.0,
            retransmissions: 5.0,
            queue_p0: 10.0,
            queue_p1: 20.0,
            queue_p2: 30.0,
            p0_rate: 1000.0,
            p1_rate: 2000.0,
            p2_rate: 3000.0,
            wifi_signal: -50.0,
            fiveg_signal: -60.0,
            starlink_latency: 40.0,
            session_state: 0.0,
            embed_current: [0.5; 128],
            embed_context: [0.3; 128],
            chunk_size: 1024.0,
            retries: 0.0,
            // File transfer fields (defaults for telemetry)
            file_size: 0.0,
            file_type: 5.0,
            file_priority: 2.0,
            transfer_progress: 0.0,
            bytes_transferred: 0.0,
            requires_integrity_check: 0.0,
            integrity_check_failures: 0.0,
            is_resume: 0.0,
        };
        
        let context = [0.3; 128];
        let features = TelemetryAi::preprocess_features(&input, &context);
        
        assert_eq!(features.len(), 270); // 14 + 128 + 128
        assert_eq!(features[0], 10.0); // rtt_ms
    }
    
    #[test]
    fn test_file_type_from_u32() {
        assert_eq!(FileType::from(0), FileType::Media);
        assert_eq!(FileType::from(1), FileType::Document);
        assert_eq!(FileType::from(2), FileType::Data);
        assert_eq!(FileType::from(3), FileType::Archive);
        assert_eq!(FileType::from(4), FileType::Binary);
        assert_eq!(FileType::from(5), FileType::Unknown);
    }
    
    #[test]
    fn test_file_priority_from_u32() {
        assert_eq!(FilePriority::from(0), FilePriority::Critical);
        assert_eq!(FilePriority::from(1), FilePriority::High);
        assert_eq!(FilePriority::from(2), FilePriority::Normal);
        assert_eq!(FilePriority::from(3), FilePriority::Low);
    }
    
    #[test]
    fn test_transfer_status_from_u32() {
        assert_eq!(TransferStatus::from(0), TransferStatus::Pending);
        assert_eq!(TransferStatus::from(1), TransferStatus::InProgress);
        assert_eq!(TransferStatus::from(4), TransferStatus::Completed);
        assert_eq!(TransferStatus::from(5), TransferStatus::Failed);
    }
    
    #[test]
    fn test_integrity_method_from_u32() {
        assert_eq!(IntegrityMethod::from(0), IntegrityMethod::None);
        assert_eq!(IntegrityMethod::from(1), IntegrityMethod::Checksum);
        assert_eq!(IntegrityMethod::from(2), IntegrityMethod::CRC32);
        assert_eq!(IntegrityMethod::from(3), IntegrityMethod::SHA256);
    }

    #[test]
    fn test_route_decision_from_u32() {
        assert_eq!(RouteDecision::from(0), RouteDecision::FiveG);
        assert_eq!(RouteDecision::from(1), RouteDecision::WiFi);
        assert_eq!(RouteDecision::from(2), RouteDecision::Starlink);
        assert_eq!(RouteDecision::from(3), RouteDecision::Multipath);
    }

    #[test]
    fn test_severity_from_u32() {
        assert_eq!(Severity::from(0), Severity::High);
        assert_eq!(Severity::from(1), Severity::Low);
    }
    
    #[test]
    fn test_vector_store() {
        let mut store = HnswContextStore::new(128);
        
        // Insert some embeddings
        let emb1 = [0.1; 128];
        let emb2 = [0.2; 128];
        let emb3 = [0.3; 128];
        
        let id1 = store.insert(&emb1).unwrap();
        let id2 = store.insert(&emb2).unwrap();
        let id3 = store.insert(&emb3).unwrap();
        
        assert_eq!(store.len(), 3);
        assert!(!store.is_empty());
        
        // Query for nearest neighbor
        let query = [0.15; 128];
        let results = store.query(&query, 1).unwrap();
        assert_eq!(results.len(), 1);
        
        // Should find emb1 or emb2 (closest to 0.15)
        let context = store.get_context(&query).unwrap();
        assert_eq!(context.len(), 128);
    }
}
