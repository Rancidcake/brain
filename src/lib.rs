pub mod telemetry_ai;

// Re-export main types for convenience
pub use telemetry_ai::{
    TelemetryAi, AiInput, AiDecision, NetworkMetricsInput,
    RouteDecision, Severity, OptimizationHint, RetryStrategy,
    SmartTransferPlan, FileFormatInfo, DetectedFormat, CompressionAlgorithm,
    ContextMemory, CompressionDecision, PriorityAssignment, ChunkingStrategy,
};

