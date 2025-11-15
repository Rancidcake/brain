# Smart File Transfer AI Guide

## 🎯 Overview

TrackShift now acts as an intelligent **side AI** for your smart file transfer system, making decisions at every step of your pipeline:

1. **Priority Tagger** - Assigns intelligent priorities
2. **Compression** - Chooses LZ4 vs ZStd (60% vs 300% for CSV, with 2ms latency tradeoff)
3. **Dynamic Chunking** - Optimizes chunk sizes based on file type and network
4. **Routing** - Selects best network path (5G/WiFi/Starlink/Multipath)
5. **Scheduling** - Sets WFQ weights for priority queues
6. **Redundancy Detection** - Skips duplicate/redundant data
7. **Learning** - Remembers past transfers to improve decisions

## 🚀 Quick Start

### Basic Usage

```rust
use trackshift::telemetry_ai::*;
use std::path::Path;

// Initialize AI system
let ai = TelemetryAi::new("models/slm.onnx", "models/embedder.onnx")?;

// Get network metrics
let network = NetworkMetricsInput {
    rtt_ms: 20.0,
    throughput_mbps: 100.0,
    loss_rate: 0.01,
    ..Default::default()
};

// Read file
let file_path = Path::new("data.csv");
let file_content = std::fs::read(file_path)?;

// Get smart transfer plan
let plan = ai.smart_file_transfer_decision(
    file_path,
    &file_content,
    network,
    false, // is_user_requested
    false, // is_time_sensitive
    Some(10.0), // latency_budget_ms
)?;

// Print plan
plan.print_summary();

// Use in your pipeline
let priority = plan.priority_level(); // 0-3
let compression = plan.compression_algorithm_name(); // "lz4" or "zstd"
let chunk_size = plan.chunking.chunk_size;
let route = plan.routing; // RouteDecision enum
```

## 📋 Integration with Your Pipeline

### 1. Priority Tagger

```rust
// Get priority assignment
let priority = plan.priority.priority; // FilePriority enum
let priority_score = plan.priority.score; // 0.0-1.0

// Use in your priority tagger
priority_tagger.set_priority(file_id, plan.priority_level());
```

### 2. Compression Decision

```rust
// Get compression recommendation
match plan.compression.algorithm {
    CompressionAlgorithm::Lz4 => {
        // Fast compression (~60% for CSV, 0ms latency)
        compressor.use_lz4();
    }
    CompressionAlgorithm::ZStd => {
        // Better compression (~300% for CSV, +2ms latency)
        compressor.use_zstd();
    }
    CompressionAlgorithm::None => {
        // Already compressed (images, videos, archives)
        compressor.skip();
    }
    _ => {}
}

// Expected compression ratio
let expected_size = file_size as f32 * plan.compression.expected_ratio;
```

### 3. Dynamic Chunking

```rust
// Get chunking strategy
let chunk_size = plan.chunking.chunk_size; // bytes
let is_dynamic = plan.chunking.is_dynamic; // true for patchy networks

// Use in your chunker
chunker.set_chunk_size(chunk_size);
if is_dynamic {
    chunker.enable_dynamic_chunking();
}
```

### 4. Routing

```rust
// Get route decision
match plan.routing {
    RouteDecision::FiveG => router.switch_to_5g(),
    RouteDecision::WiFi => router.switch_to_wifi(),
    RouteDecision::Starlink => router.switch_to_starlink(),
    RouteDecision::Multipath => router.enable_multipath(),
}
```

### 5. WFQ Scheduler

```rust
// Get WFQ weights
let (p0, p1, p2) = plan.wfq_weights; // percentages (must sum to 100)

// Update scheduler
scheduler.update_weights(p0, p1, p2);
scheduler.set_p2_enabled(plan.p2_enabled);
```

### 6. Redundancy Detection

```rust
// Check if should send
if !plan.should_send {
    println!("Skipping redundant data ({}% similar)", 
             plan.similarity_score * 100.0);
    return; // Skip transfer
}
```

## 🧠 Learning from Past Transfers

The AI learns from past transfers to make better decisions:

```rust
// After transfer completes, record the results
ai.record_transfer_completion(
    "text/csv",              // file format
    100_000,                 // file size
    "zstd",                  // compression used
    0.33,                    // compression ratio achieved (300% = 0.33)
    64 * 1024,               // chunk size used
    0.8,                     // network quality score
    500,                     // transfer time (ms)
    true,                    // success
    0,                       // retry count
);

// Future decisions will use this knowledge
let plan = ai.smart_file_transfer_decision(...)?;
// Will prefer ZStd if it performed better in the past
```

## 📊 Supported File Formats

### Images
- JPEG, PNG, WebP, GIF, BMP, HEIC
- Extracts dimensions, alpha channel info
- Compression: Usually skip (already compressed)

### CSV
- Detects columns and rows
- Compression: ZStd recommended (300% vs 60% for LZ4)
- Chunking: 64KB chunks for resume capability

### Text
- Plain text, logs, JSON, XML, YAML
- Compression: LZ4 or ZStd based on network
- Chunking: 128KB chunks

### Video
- MP4, AVI, MKV, WebM, MOV
- Compression: Minimal (already compressed)
- Chunking: 1MB chunks (streaming-friendly)

### Binary
- Executables, firmware
- Compression: LZ4 (moderate benefit)
- Integrity: SHA256 recommended

## 🎛️ Configuration

### Network Quality Thresholds

The AI automatically adapts based on network quality:

- **Score > 0.8**: Excellent network - use ZStd, larger chunks
- **Score 0.6-0.8**: Good network - normal operation
- **Score 0.4-0.6**: Patchy network - use LZ4, smaller chunks
- **Score < 0.4**: Bad network - buffer data, prioritize critical only

### Compression Tradeoffs

| Algorithm | CSV Ratio | Latency | Best For |
|-----------|----------|---------|----------|
| LZ4       | ~60%     | 0ms     | Fast transfers, patchy networks |
| ZStd      | ~300%    | +2ms    | Large files, good networks |

### Chunk Size Guidelines

| File Type | Base Size | Patchy Network | Good Network |
|-----------|-----------|----------------|--------------|
| CSV       | 64KB      | 32KB           | 64KB         |
| Text      | 128KB     | 64KB           | 192KB        |
| Image     | 256KB     | 128KB          | 384KB        |
| Video     | 1MB       | 512KB          | 1.5MB        |

## 🔍 Example: Complete Pipeline Integration

```rust
fn transfer_file(file_path: &Path) -> Result<()> {
    // 1. Initialize AI
    let ai = TelemetryAi::new("models/slm.onnx", "models/embedder.onnx")?;
    
    // 2. Read file
    let content = std::fs::read(file_path)?;
    
    // 3. Get network metrics (from your network monitor)
    let network = get_network_metrics();
    
    // 4. Get AI decision
    let plan = ai.smart_file_transfer_decision(
        file_path,
        &content,
        network,
        is_user_requested,
        is_time_sensitive,
        Some(10.0),
    )?;
    
    // 5. Check redundancy
    if !plan.should_send {
        return Ok(()); // Skip redundant data
    }
    
    // 6. Apply priority
    priority_tagger.tag(file_id, plan.priority_level());
    
    // 7. Compress
    let compressed = match plan.compression.algorithm {
        CompressionAlgorithm::Lz4 => lz4_compress(&content)?,
        CompressionAlgorithm::ZStd => zstd_compress(&content)?,
        _ => content,
    };
    
    // 8. Chunk
    let chunks = chunker.chunk(&compressed, plan.chunking.chunk_size)?;
    
    // 9. Route
    router.switch_path(plan.routing);
    
    // 10. Schedule
    scheduler.update_weights(plan.wfq_weights.0, plan.wfq_weights.1, plan.wfq_weights.2);
    
    // 11. Transfer chunks
    let start_time = std::time::Instant::now();
    for chunk in chunks {
        transfer_chunk(chunk)?;
    }
    let transfer_time = start_time.elapsed().as_millis() as u64;
    
    // 12. Record for learning
    ai.record_transfer_completion(
        &plan.file_info.mime_type,
        content.len() as u64,
        plan.compression_algorithm_name(),
        plan.compression.expected_ratio,
        plan.chunking.chunk_size,
        plan.network_quality.score,
        transfer_time,
        true,
        0,
    );
    
    Ok(())
}
```

## 📈 Statistics and Monitoring

```rust
// Get statistics for a file format
if let Some(stats) = ai.context_memory().get_statistics("text/csv") {
    println!("Total transfers: {}", stats.total_transfers);
    println!("Success rate: {:.1}%", stats.success_rate * 100.0);
    println!("Avg compression: {:.1}%", stats.avg_compression_ratio * 100.0);
    println!("Avg time: {}ms", stats.avg_transfer_time_ms);
}
```

## 🎯 Key Features

✅ **Format Detection** - Automatically detects images, CSV, text, video, etc.  
✅ **Smart Compression** - Chooses LZ4 vs ZStd based on file type and network  
✅ **Dynamic Chunking** - Optimizes chunk sizes for resume capability  
✅ **Priority Assignment** - Intelligent priority based on file type and context  
✅ **Redundancy Detection** - Skips duplicate data to save bandwidth  
✅ **Network Adaptation** - Adjusts strategy based on network quality  
✅ **Learning** - Remembers past transfers to improve decisions  
✅ **Pipeline Integration** - Easy integration with your existing pipeline  

## 🚀 Run Example

```bash
cargo run --example smart_file_transfer --release
```

This will demonstrate:
- CSV file transfer with compression decision
- Image file transfer with format detection
- Text file transfer on patchy network
- Learning from past transfers

