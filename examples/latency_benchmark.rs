/// Latency benchmark for smart file transfer decision-making
/// 
/// This example measures the latency of each component in the decision-making process
/// and provides detailed statistics.

use trackshift::telemetry_ai::*;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    println!("⏱️  Latency Benchmark - Smart File Transfer Decision System");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    
    let ai_system = TelemetryAi::new("models/slm.onnx", "models/embedder.onnx")?;
    let mut benchmark = LatencyBenchmark::new();
    
    // Test files
    let csv_content = b"name,age,city\nAlice,30,New York\nBob,25,San Francisco\n";
    let csv_path = Path::new("data.csv");
    
    let text_content = b"This is a sample text file with some content that can be compressed.\n".repeat(100);
    let text_path = Path::new("document.txt");
    
    let network_metrics = NetworkMetricsInput {
        rtt_ms: 20.0,
        throughput_mbps: 100.0,
        loss_rate: 0.01,
        ..Default::default()
    };
    
    println!("\n📊 Running latency benchmarks...\n");
    
    // Benchmark CSV file
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Benchmark 1: CSV File ({} bytes)", csv_content.len());
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    
    for i in 0..100 {
        let (_, breakdown) = ai_system.smart_file_transfer_decision_with_latency(
            csv_path,
            csv_content,
            network_metrics.clone(),
            false,
            false,
            Some(10.0),
        )?;
        
        benchmark.record(breakdown.total_ms, breakdown.clone());
        
        if i == 0 {
            // Show first run breakdown
            breakdown.print_breakdown();
        }
    }
    
    benchmark.print_full_report();
    
    // Reset for text file benchmark
    benchmark = LatencyBenchmark::new();
    
    println!("\n\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("Benchmark 2: Text File ({} bytes)", text_content.len());
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    
    for i in 0..100 {
        let (_, breakdown) = ai_system.smart_file_transfer_decision_with_latency(
            text_path,
            &text_content,
            network_metrics.clone(),
            false,
            false,
            Some(10.0),
        )?;
        
        benchmark.record(breakdown.total_ms, breakdown.clone());
        
        if i == 0 {
            breakdown.print_breakdown();
        }
    }
    
    benchmark.print_full_report();
    
    println!("\n✅ Benchmark complete!");
    Ok(())
}
