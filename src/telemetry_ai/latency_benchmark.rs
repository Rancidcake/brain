/// Latency benchmarking and profiling for decision-making system
// Unused imports removed

/// Latency breakdown for a single decision
#[derive(Debug, Clone)]
pub struct LatencyBreakdown {
    pub format_detection_ms: f64,
    pub network_assessment_ms: f64,
    pub priority_assignment_ms: f64,
    pub compression_decision_ms: f64,
    pub chunking_decision_ms: f64,
    pub embedding_generation_ms: f64,
    pub redundancy_check_ms: f64,
    pub routing_decision_ms: f64,
    pub total_ms: f64,
}

impl LatencyBreakdown {
    pub fn new() -> Self {
        Self {
            format_detection_ms: 0.0,
            network_assessment_ms: 0.0,
            priority_assignment_ms: 0.0,
            compression_decision_ms: 0.0,
            chunking_decision_ms: 0.0,
            embedding_generation_ms: 0.0,
            redundancy_check_ms: 0.0,
            routing_decision_ms: 0.0,
            total_ms: 0.0,
        }
    }
    
    pub fn print_breakdown(&self) {
        println!("⏱️  Latency Breakdown:");
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!("  Format Detection:      {:6.3} ms ({:5.1}%)", 
                 self.format_detection_ms, 
                 self.format_detection_ms / self.total_ms * 100.0);
        println!("  Network Assessment:    {:6.3} ms ({:5.1}%)", 
                 self.network_assessment_ms,
                 self.network_assessment_ms / self.total_ms * 100.0);
        println!("  Priority Assignment:   {:6.3} ms ({:5.1}%)", 
                 self.priority_assignment_ms,
                 self.priority_assignment_ms / self.total_ms * 100.0);
        println!("  Compression Decision:  {:6.3} ms ({:5.1}%)", 
                 self.compression_decision_ms,
                 self.compression_decision_ms / self.total_ms * 100.0);
        println!("  Chunking Decision:     {:6.3} ms ({:5.1}%)", 
                 self.chunking_decision_ms,
                 self.chunking_decision_ms / self.total_ms * 100.0);
        println!("  Embedding Generation:  {:6.3} ms ({:5.1}%)", 
                 self.embedding_generation_ms,
                 self.embedding_generation_ms / self.total_ms * 100.0);
        println!("  Redundancy Check:      {:6.3} ms ({:5.1}%)", 
                 self.redundancy_check_ms,
                 self.redundancy_check_ms / self.total_ms * 100.0);
        println!("  Routing Decision:      {:6.3} ms ({:5.1}%)", 
                 self.routing_decision_ms,
                 self.routing_decision_ms / self.total_ms * 100.0);
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!("  TOTAL:                 {:6.3} ms", self.total_ms);
        
        // Performance assessment
        if self.total_ms < 3.0 {
            println!("  ✅ EXCELLENT: Under 3ms target!");
        } else if self.total_ms < 5.0 {
            println!("  ✅ GOOD: Under 5ms (acceptable)");
        } else if self.total_ms < 10.0 {
            println!("  ⚠️  MODERATE: Under 10ms (could be optimized)");
        } else {
            println!("  ❌ SLOW: Over 10ms (needs optimization)");
        }
    }
}

/// Latency statistics from multiple runs
#[derive(Debug, Clone)]
pub struct LatencyStats {
    pub min_ms: f64,
    pub max_ms: f64,
    pub avg_ms: f64,
    pub p50_ms: f64,  // Median
    pub p95_ms: f64,  // 95th percentile
    pub p99_ms: f64,  // 99th percentile
    pub count: usize,
}

impl LatencyStats {
    pub fn from_measurements(measurements: &[f64]) -> Self {
        if measurements.is_empty() {
            return Self {
                min_ms: 0.0,
                max_ms: 0.0,
                avg_ms: 0.0,
                p50_ms: 0.0,
                p95_ms: 0.0,
                p99_ms: 0.0,
                count: 0,
            };
        }
        
        let mut sorted = measurements.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        
        let count = sorted.len();
        let sum: f64 = sorted.iter().sum();
        let avg = sum / count as f64;
        
        Self {
            min_ms: sorted[0],
            max_ms: sorted[count - 1],
            avg_ms: avg,
            p50_ms: percentile(&sorted, 0.50),
            p95_ms: percentile(&sorted, 0.95),
            p99_ms: percentile(&sorted, 0.99),
            count,
        }
    }
    
    pub fn print_stats(&self, label: &str) {
        println!("📊 {} Latency Statistics ({} runs):", label, self.count);
        println!("  Min:    {:6.3} ms", self.min_ms);
        println!("  Avg:    {:6.3} ms", self.avg_ms);
        println!("  Median: {:6.3} ms", self.p50_ms);
        println!("  P95:    {:6.3} ms", self.p95_ms);
        println!("  P99:    {:6.3} ms", self.p99_ms);
        println!("  Max:    {:6.3} ms", self.max_ms);
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = (sorted.len() as f64 * p).ceil() as usize - 1;
    sorted[index.min(sorted.len() - 1)]
}

/// Benchmark runner
pub struct LatencyBenchmark {
    measurements: Vec<f64>,
    breakdowns: Vec<LatencyBreakdown>,
}

impl LatencyBenchmark {
    pub fn new() -> Self {
        Self {
            measurements: Vec::new(),
            breakdowns: Vec::new(),
        }
    }
    
    pub fn record(&mut self, total_ms: f64, breakdown: LatencyBreakdown) {
        self.measurements.push(total_ms);
        self.breakdowns.push(breakdown);
    }
    
    pub fn get_stats(&self) -> LatencyStats {
        LatencyStats::from_measurements(&self.measurements)
    }
    
    pub fn get_avg_breakdown(&self) -> LatencyBreakdown {
        if self.breakdowns.is_empty() {
            return LatencyBreakdown::new();
        }
        
        let count = self.breakdowns.len() as f64;
        let mut avg = LatencyBreakdown::new();
        
        for breakdown in &self.breakdowns {
            avg.format_detection_ms += breakdown.format_detection_ms;
            avg.network_assessment_ms += breakdown.network_assessment_ms;
            avg.priority_assignment_ms += breakdown.priority_assignment_ms;
            avg.compression_decision_ms += breakdown.compression_decision_ms;
            avg.chunking_decision_ms += breakdown.chunking_decision_ms;
            avg.embedding_generation_ms += breakdown.embedding_generation_ms;
            avg.redundancy_check_ms += breakdown.redundancy_check_ms;
            avg.routing_decision_ms += breakdown.routing_decision_ms;
            avg.total_ms += breakdown.total_ms;
        }
        
        avg.format_detection_ms /= count;
        avg.network_assessment_ms /= count;
        avg.priority_assignment_ms /= count;
        avg.compression_decision_ms /= count;
        avg.chunking_decision_ms /= count;
        avg.embedding_generation_ms /= count;
        avg.redundancy_check_ms /= count;
        avg.routing_decision_ms /= count;
        avg.total_ms /= count;
        
        avg
    }
    
    pub fn print_full_report(&self) {
        println!("\n📈 Latency Benchmark Report");
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        
        let stats = self.get_stats();
        stats.print_stats("Overall");
        
        println!("\n📊 Average Breakdown:");
        let avg_breakdown = self.get_avg_breakdown();
        avg_breakdown.print_breakdown();
        
        // Identify bottlenecks
        println!("\n🔍 Bottleneck Analysis:");
        let breakdown = &avg_breakdown;
        let mut components = vec![
            ("Format Detection", breakdown.format_detection_ms),
            ("Network Assessment", breakdown.network_assessment_ms),
            ("Priority Assignment", breakdown.priority_assignment_ms),
            ("Compression Decision", breakdown.compression_decision_ms),
            ("Chunking Decision", breakdown.chunking_decision_ms),
            ("Embedding Generation", breakdown.embedding_generation_ms),
            ("Redundancy Check", breakdown.redundancy_check_ms),
            ("Routing Decision", breakdown.routing_decision_ms),
        ];
        
        components.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        
        println!("  Top 3 slowest components:");
        for (i, (name, time)) in components.iter().take(3).enumerate() {
            println!("    {}. {}: {:.3} ms ({:.1}%)", 
                     i + 1, name, time, time / breakdown.total_ms * 100.0);
        }
    }
}

/// Helper function for timing operations
pub fn time_op<T, F>(_name: &str, op: F) -> (T, f64)
where
    F: FnOnce() -> T,
{
    let start = std::time::Instant::now();
    let result = op();
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    (result, elapsed)
}

/// Helper function for timing operations that return Results
pub fn time_op_result<T, E, F>(_name: &str, op: F) -> Result<(T, f64), E>
where
    F: FnOnce() -> Result<T, E>,
{
    let start = std::time::Instant::now();
    let result = op()?;
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    Ok((result, elapsed))
}

