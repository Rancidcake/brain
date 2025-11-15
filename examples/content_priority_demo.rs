/// Demonstration of content-based priority detection
/// Shows how emergency/critical content gets proper priority even in low-priority formats

use trackshift::telemetry_ai::*;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    println!("🚨 Content-Based Priority Detection Demo");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    
    let ai_system = TelemetryAi::new("models/slm.onnx", "models/embedder.onnx")?;
    
    let network_metrics = NetworkMetricsInput {
        rtt_ms: 20.0,
        throughput_mbps: 100.0,
        loss_rate: 0.01,
        ..Default::default()
    };
    
    // Test scenarios
    let scenarios = vec![
        (
            "Emergency Alert in Text File",
            Path::new("alert.txt"),
            b"EMERGENCY: Fire detected in building A, evacuate immediately!".as_slice(),
            false, false,
        ),
        (
            "Normal Text File",
            Path::new("log.txt"),
            b"Temperature: 25C, Humidity: 60%, Status: OK".as_slice(),
            false, false,
        ),
        (
            "Medical Emergency CSV",
            Path::new("patient_vitals.csv"),
            b"Patient ID,Heart Rate,Blood Pressure,Status\n12345,180,200/120,CRITICAL".as_slice(),
            false, false,
        ),
        (
            "Security Alert Image",
            Path::new("security_alert.jpg"),
            b"SECURITY ALERT: Unauthorized access detected at 14:30".as_slice(),
            false, false,
        ),
        (
            "Normal Image",
            Path::new("photo.jpg"),
            b"Beautiful sunset photo".as_slice(),
            false, false,
        ),
    ];
    
    for (scenario_name, file_path, content, is_user_requested, is_time_sensitive) in scenarios {
        println!("\n📋 Scenario: {}", scenario_name);
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        
        // Analyze content first
        let content_priority = ContentAnalyzer::analyze(content);
        
        println!("Content Analysis:");
        println!("  Emergency: {}", content_priority.is_emergency);
        println!("  Critical: {}", content_priority.is_critical);
        println!("  Medical: {}", content_priority.is_medical);
        println!("  Security: {}", content_priority.is_security);
        println!("  Urgency Boost: +{:.2}", content_priority.urgency_boost);
        
        // Get transfer plan
        let (plan, breakdown) = ai_system.smart_file_transfer_decision_with_latency(
            file_path,
            content,
            network_metrics.clone(),
            is_user_requested,
            is_time_sensitive,
            Some(10.0),
        )?;
        
        println!("\nPriority Decision:");
        println!("  Priority: {:?}", plan.priority);
        println!("  Score: {:.2}", plan.priority.score);
        println!("  Reasoning: {}", plan.priority.reasoning);
        
        println!("\nLatency:");
        println!("  Total: {:.3} ms", breakdown.total_ms);
        println!("  Content Analysis: {:.3} ms", breakdown.priority_assignment_ms);
        
        // Show improvement
        if content_priority.is_emergency {
            println!("\n✅ SUCCESS: Emergency content detected and prioritized!");
        } else if content_priority.urgency_boost > 0.0 {
            println!("\n✅ SUCCESS: Important content detected and boosted!");
        } else {
            println!("\nℹ️  Normal content - standard priority");
        }
    }
    
    // Benchmark content analysis latency
    println!("\n\n⏱️  Content Analysis Latency Benchmark");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    
    let test_content = b"EMERGENCY ALERT: Fire detected, evacuate immediately!";
    let mut total_time = 0.0;
    let iterations = 1000;
    
    for _ in 0..iterations {
        let start = std::time::Instant::now();
        let _ = ContentAnalyzer::analyze(test_content);
        total_time += start.elapsed().as_secs_f64() * 1000.0;
    }
    
    let avg_time = total_time / iterations as f64;
    println!("Average latency: {:.3} ms ({} iterations)", avg_time, iterations);
    
    if avg_time < 0.1 {
        println!("✅ EXCELLENT: Under 0.1ms target!");
    } else if avg_time < 0.5 {
        println!("✅ GOOD: Under 0.5ms (acceptable)");
    } else {
        println!("⚠️  SLOW: Over 0.5ms (needs optimization)");
    }
    
    Ok(())
}

