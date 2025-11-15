/// Example: Smart File Transfer with AI assistance
/// 
/// This example shows how to use TrackShift as a side AI for your smart file transfer system.
/// It handles multiple file formats (images, CSV, text, video) and makes intelligent decisions
/// at every step of your pipeline.

use trackshift::telemetry_ai::*;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    println!("🚀 Smart File Transfer AI System");
    println!("===================================\n");

    // Initialize AI system
    let ai_system = TelemetryAi::new("models/slm.onnx", "models/embedder.onnx")?;
    println!("✅ AI system initialized\n");

    // Example 1: CSV file transfer
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Example 1: CSV File Transfer");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    
    let csv_content = b"name,age,city\nAlice,30,New York\nBob,25,San Francisco\nCharlie,35,Seattle\n";
    let csv_path = Path::new("data.csv");
    
    let network_metrics = NetworkMetricsInput {
        rtt_ms: 20.0,
        throughput_mbps: 100.0,
        loss_rate: 0.01,
        ..Default::default()
    };
    
    let plan = ai_system.smart_file_transfer_decision(
        csv_path,
        csv_content,
        network_metrics,
        false, // not user requested
        false, // not time sensitive
        Some(5.0), // 5ms latency budget
    )?;
    
    plan.print_summary();
    
    // Integration with your pipeline:
    println!("\n🔌 Pipeline Integration:");
    println!("  → Priority Tagger: Set priority to {}", plan.priority_level());
    println!("  → Compression: Use {} (expected ratio: {:.1}%)", 
             plan.compression_algorithm_name(), 
             plan.compression.expected_ratio * 100.0);
    println!("  → Chunker: Use {} bytes chunks", plan.chunking.chunk_size);
    println!("  → Router: Switch to {:?}", plan.routing);
    println!("  → Scheduler: WFQ weights P0={}%, P1={}%, P2={}%", 
             plan.wfq_weights.0, plan.wfq_weights.1, plan.wfq_weights.2);
    
    // Example 2: Image file transfer
    println!("\n\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Example 2: Image File Transfer");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    
    // Create a simple PNG header (minimal valid PNG)
    let png_content = create_minimal_png();
    let png_path = Path::new("image.png");
    
    let network_metrics = NetworkMetricsInput {
        rtt_ms: 15.0,
        throughput_mbps: 150.0,
        loss_rate: 0.001,
        wifi_signal: -45.0,
        ..Default::default()
    };
    
    let plan = ai_system.smart_file_transfer_decision(
        png_path,
        &png_content,
        network_metrics,
        true, // user requested
        false, // not time sensitive
        None, // default latency budget
    )?;
    
    plan.print_summary();
    
    // Example 3: Text file transfer
    println!("\n\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Example 3: Text File Transfer");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    
    let text_content = b"This is a sample text file with some content that can be compressed.\n".repeat(100);
    let text_path = Path::new("document.txt");
    
    let network_metrics = NetworkMetricsInput {
        rtt_ms: 50.0,
        throughput_mbps: 10.0,
        loss_rate: 0.05, // Patchy network
        jitter_ms: 15.0,
        ..Default::default()
    };
    
    let plan = ai_system.smart_file_transfer_decision(
        text_path,
        &text_content,
        network_metrics,
        false,
        true, // time sensitive
        Some(2.0), // tight latency budget
    )?;
    
    plan.print_summary();
    
    // Example 4: Learning from past transfers
    println!("\n\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Example 4: Learning from Past Transfers");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    
    // Record some past transfers
    ai_system.record_transfer_completion(
        "text/csv",
        100_000,
        "zstd",
        0.33, // 300% compression achieved
        64 * 1024,
        0.8,
        500,
        true,
        0,
    );
    
    ai_system.record_transfer_completion(
        "text/csv",
        100_000,
        "lz4",
        0.60, // 60% compression achieved
        64 * 1024,
        0.8,
        300,
        true,
        0,
    );
    
    // Now ask for decision - it should prefer ZStd based on better compression
    let network_metrics_learned = NetworkMetricsInput {
        rtt_ms: 20.0,
        throughput_mbps: 100.0,
        loss_rate: 0.01,
        ..Default::default()
    };
    
    let plan = ai_system.smart_file_transfer_decision(
        csv_path,
        csv_content,
        network_metrics_learned,
        false,
        false,
        Some(10.0),
    )?;
    
    println!("After learning from past transfers:");
    plan.print_summary();
    
    // Show statistics
    if let Some(stats) = ai_system.context_memory().get_statistics("text/csv") {
        println!("\n📊 CSV Transfer Statistics:");
        println!("   Total transfers: {}", stats.total_transfers);
        println!("   Success rate: {:.1}%", stats.success_rate * 100.0);
        println!("   Avg compression ratio: {:.1}%", stats.avg_compression_ratio * 100.0);
        println!("   Avg transfer time: {}ms", stats.avg_transfer_time_ms);
    }
    
    println!("\n✅ All examples completed!");
    Ok(())
}

/// Create a minimal valid PNG for testing
fn create_minimal_png() -> Vec<u8> {
    // Minimal 1x1 PNG (89 50 4E 47 0D 0A 1A 0A ...)
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
        0x00, 0x00, 0x00, 0x0D, // IHDR chunk length
        0x49, 0x48, 0x44, 0x52, // IHDR
        0x00, 0x00, 0x00, 0x01, // width: 1
        0x00, 0x00, 0x00, 0x01, // height: 1
        0x08, 0x02, 0x00, 0x00, 0x00, // bit depth, color type, etc.
        0x90, 0x77, 0x53, 0xDE, // CRC
        0x00, 0x00, 0x00, 0x0A, // IDAT chunk length
        0x49, 0x44, 0x41, 0x54, // IDAT
        0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, // compressed data
        0x0D, 0x0A, 0x2D, 0xB4, // CRC
        0x00, 0x00, 0x00, 0x00, // IEND chunk length
        0x49, 0x45, 0x4E, 0x44, // IEND
        0xAE, 0x42, 0x60, 0x82, // CRC
    ]
}

