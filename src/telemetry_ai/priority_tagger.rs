/// Intelligent priority tagging for file transfers
/// 
/// Priority is determined by a multi-factor analysis:
/// 1. **Criticality factors**: File type, integrity requirements, user intent
/// 2. **Urgency factors**: Time sensitivity, user request, file size
/// 3. **Resource constraints**: Network quality (bad networks = prioritize critical only)
/// 
/// Priority Levels:
/// - Critical: System-critical, user-requested critical, time-sensitive critical
/// - High: Important data, user-requested, moderate time sensitivity
/// - Normal: Standard transfers, background tasks
/// - Low: Bulk transfers, non-urgent, large files
use super::file_format::FileFormatInfo;
use super::network_quality::NetworkQuality;
use super::FilePriority;
use super::transfer_context::TransferContext;
use super::content_analyzer::ContentPriority;

/// Priority assignment with detailed reasoning
#[derive(Debug, Clone)]
pub struct PriorityAssignment {
    pub priority: FilePriority,
    pub score: f32, // 0.0-1.0, higher = more important
    pub reasoning: String,
    pub factors: PriorityFactors,
}

/// Detailed breakdown of priority factors
#[derive(Debug, Clone)]
pub struct PriorityFactors {
    pub file_type_score: f32,
    pub size_score: f32,
    pub user_request_score: f32,
    pub time_sensitivity_score: f32,
    pub network_adjustment: f32,
}

impl PriorityAssignment {
    /// Assign priority using logical, multi-factor analysis
    /// 
    /// # Priority Rules (in order of importance):
    /// 
    /// 1. **Deadline urgency** → Critical if deadline very soon
    /// 2. **Time-sensitive + User-requested** → Critical (must complete ASAP)
    /// 3. **Binary/System files** → Critical (integrity critical)
    /// 4. **User-requested** → High (user is waiting)
    /// 5. **Time-sensitive** → High (deadline approaching)
    /// 6. **Small files** → Higher priority (quick wins)
    /// 7. **Large files** → Lower priority (can wait)
    /// 8. **Bad network** → Only critical/high get priority (conserve bandwidth)
    /// 9. **Cost constraints** → Lower priority if expensive network
    /// 10. **Resource constraints** → Adjust based on battery/storage/quota
    pub fn assign(
        file_info: &FileFormatInfo,
        file_size: u64,
        network_quality: &NetworkQuality,
        is_user_requested: bool,
        is_time_sensitive: bool,
        context: Option<&TransferContext>,
    ) -> Self {
        Self::assign_with_content(
            file_info,
            file_size,
            network_quality,
            is_user_requested,
            is_time_sensitive,
            context,
            &ContentPriority::default(), // No content analysis (backward compatible)
        )
    }
    
    /// Assign priority with content analysis boost (NEW - fast keyword detection)
    pub fn assign_with_content(
        file_info: &FileFormatInfo,
        file_size: u64,
        network_quality: &NetworkQuality,
        is_user_requested: bool,
        is_time_sensitive: bool,
        context: Option<&TransferContext>,
        content_priority: &ContentPriority, // NEW: Content-based priority boost
    ) -> Self {
        let mut factors = PriorityFactors {
            file_type_score: 0.0,
            size_score: 0.0,
            user_request_score: 0.0,
            time_sensitivity_score: 0.0,
            network_adjustment: 1.0,
        };
        
        // ============================================
        // FACTOR 1: File Type Criticality
        // ============================================
        // Binary files: Critical (system integrity, firmware updates)
        // CSV/Data: High (important data, but can retry)
        // Text: Normal (usually logs, can wait)
        // Media: Normal-Low (entertainment, not critical)
        // Archives: Low (bulk data, can wait)
        match file_info.format {
            super::file_format::DetectedFormat::Binary => {
                factors.file_type_score = 0.9; // Critical: System integrity required
            }
            super::file_format::DetectedFormat::Csv => {
                factors.file_type_score = 0.7; // High: Important data
            }
            super::file_format::DetectedFormat::Text => {
                factors.file_type_score = 0.4; // Normal: Usually logs/docs
            }
            super::file_format::DetectedFormat::Image(_) | 
            super::file_format::DetectedFormat::Video(_) => {
                factors.file_type_score = 0.3; // Low-Normal: Media files
            }
            super::file_format::DetectedFormat::Archive => {
                factors.file_type_score = 0.2; // Low: Bulk data
            }
            _ => {
                factors.file_type_score = 0.5; // Default: Normal
            }
        }
        
        // ============================================
        // FACTOR 2: File Size Impact
        // ============================================
        // Small files (<1MB): Higher priority (quick to transfer)
        // Medium files (1-100MB): Normal priority
        // Large files (>100MB): Lower priority (can wait, use bandwidth efficiently)
        // Very large files (>1GB): Low priority (background transfer)
        if file_size < 1_000_000 {
            // < 1MB: Quick wins, prioritize
            factors.size_score = 0.2;
        } else if file_size < 10_000_000 {
            // 1-10MB: Normal
            factors.size_score = 0.0;
        } else if file_size < 100_000_000 {
            // 10-100MB: Slightly lower
            factors.size_score = -0.1;
        } else if file_size < 1_000_000_000 {
            // 100MB-1GB: Lower priority
            factors.size_score = -0.2;
        } else {
            // > 1GB: Low priority (background)
            factors.size_score = -0.3;
        }
        
        // ============================================
        // FACTOR 3: User Intent
        // ============================================
        // User-requested files: High priority (user is waiting)
        // Background/system: Normal priority
        if is_user_requested {
            factors.user_request_score = 0.3; // Significant boost
        } else {
            factors.user_request_score = 0.0;
        }
        
        // ============================================
        // FACTOR 4: Time Sensitivity & Deadline Urgency
        // ============================================
        // Time-sensitive: High priority (deadline approaching)
        // Can wait: Normal priority
        if is_time_sensitive {
            factors.time_sensitivity_score = 0.4; // Strong boost
        } else {
            factors.time_sensitivity_score = 0.0;
        }
        
        // Enhanced: Use actual deadline urgency if available
        if let Some(ctx) = context {
            let deadline_urgency = ctx.deadline_urgency();
            if deadline_urgency > factors.time_sensitivity_score {
                factors.time_sensitivity_score = deadline_urgency; // Use actual urgency
            }
        }
        
        // ============================================
        // FACTOR 6: Content-Based Priority Boost (NEW - Fast Keyword Detection)
        // ============================================
        // Emergency/Critical keywords detected in content
        // This ensures important data gets priority even in low-priority formats
        let content_boost = content_priority.urgency_boost;
        
        // Special handling for emergency content:
        // - Override format assumptions (emergency text > normal text)
        // - Override network penalties (emergency always gets through)
        // - Override size penalties (emergency small files get max priority)
        if content_priority.is_emergency {
            // Emergency content: Override low format scores
            if factors.file_type_score < 0.5 {
                factors.file_type_score = 0.7; // Boost low-priority formats
            }
            
            // Emergency content: Override size penalties
            if factors.size_score < 0.0 {
                factors.size_score = 0.0; // Remove size penalties for emergencies
            }
        }
        
        // Medical + Security content: Additional boost
        if content_priority.is_medical || content_priority.is_security {
            if factors.file_type_score < 0.6 {
                factors.file_type_score = 0.6; // Boost to at least High
            }
        }
        
        // ============================================
        // CALCULATE BASE SCORE
        // ============================================
        let mut score = factors.file_type_score 
            + factors.size_score
            + factors.user_request_score
            + factors.time_sensitivity_score
            + content_boost; // NEW: Add content-based boost
        
        // ============================================
        // FACTOR 5: Network Quality Adjustment
        // ============================================
        // On bad networks: Only critical files get priority
        // Rationale: Conserve bandwidth, prevent congestion
        // Good networks: All priorities work normally
        // EXCEPTION: Emergency content always gets through (NEW)
        if network_quality.score < 0.5 {
            // Bad network: Aggressively prioritize only critical
            if content_priority.is_emergency {
                // Emergency content: Don't penalize on bad networks
                factors.network_adjustment = 1.0; // No reduction for emergencies
                // score stays the same
            } else if score < 0.7 {
                // Non-critical files: Reduce priority significantly
                factors.network_adjustment = 0.6; // 40% reduction
                score *= factors.network_adjustment;
            } else {
                // Critical files: Keep priority but slight reduction
                factors.network_adjustment = 0.9; // 10% reduction
                score *= factors.network_adjustment;
            }
        } else if network_quality.score < 0.7 {
            // Patchy network: Moderate prioritization
            if content_priority.is_emergency {
                // Emergency content: Minimal penalty
                factors.network_adjustment = 0.95; // Only 5% reduction
                score *= factors.network_adjustment;
            } else if score < 0.6 {
                factors.network_adjustment = 0.8; // 20% reduction
                score *= factors.network_adjustment;
            }
        }
        
        // ============================================
        // FACTOR 6: Extended Context Factors (NEW)
        // ============================================
        if let Some(ctx) = context {
            // Cost impact: Reduce priority if expensive network
            let file_size_mb = file_size as f32 / 1_000_000.0;
            let cost_impact = ctx.cost_impact(file_size_mb);
            if cost_impact > 0.5 && score < 0.8 {
                // Expensive transfer, reduce priority unless critical
                score *= 0.85; // 15% reduction
            }
            
            // Battery concern: Reduce priority if low battery
            if ctx.battery_concern() && score < 0.8 {
                score *= 0.9; // 10% reduction (conserve battery)
            }
            
            // Storage constraint: Reduce priority if storage low
            if !ctx.has_sufficient_storage(file_size) && score < 0.8 {
                score *= 0.8; // 20% reduction (can't store it)
            }
            
            // Quota constraint: Reduce priority if quota low
            if !ctx.has_sufficient_quota(file_size_mb) && score < 0.8 {
                score *= 0.7; // 30% reduction (save quota for critical)
            }
            
            // Transfer history: Reduce priority if recently transferred
            let history_factor = ctx.transfer_history_factor();
            if history_factor > 0.7 && score < 0.8 {
                score *= 0.8; // 20% reduction (might be redundant)
            }
            
            // Failure risk: Increase priority if high failure risk (needs attention)
            let failure_risk = ctx.failure_risk();
            if failure_risk > 0.5 {
                score += failure_risk * 0.2; // Boost priority for risky files
            }
            
            // Destination priority: Boost if critical destination
            if ctx.destination_priority > 0.8 {
                score += 0.1; // Boost for critical destinations
            }
            
            // File freshness: Boost if fresh file
            let freshness = ctx.file_freshness();
            if freshness > 0.8 {
                score += 0.05; // Slight boost for fresh files
            }
            
            // Concurrent transfers: Reduce priority if many concurrent
            let concurrent_impact = ctx.concurrent_impact();
            if concurrent_impact > 0.5 && score < 0.8 {
                score *= 0.9; // 10% reduction (bandwidth competition)
            }
        }
        
        // Clamp score to valid range
        score = score.max(0.0).min(1.0);
        
        // ============================================
        // MAP TO PRIORITY LEVELS
        // ============================================
        // Critical: 0.8+ (must complete immediately)
        // High: 0.6-0.8 (important, should complete soon)
        // Normal: 0.4-0.6 (standard priority)
        // Low: <0.4 (can wait, background transfer)
        let priority = if score >= 0.8 {
            FilePriority::Critical
        } else if score >= 0.6 {
            FilePriority::High
        } else if score >= 0.4 {
            FilePriority::Normal
        } else {
            FilePriority::Low
        };
        
        // Build detailed reasoning
        let mut reasoning_parts = Vec::new();
        
        if factors.file_type_score > 0.7 {
            reasoning_parts.push(format!("Critical file type ({})", file_info.mime_type));
        } else if factors.file_type_score > 0.5 {
            reasoning_parts.push(format!("Important file type ({})", file_info.mime_type));
        }
        
        if is_user_requested {
            reasoning_parts.push("User-requested".to_string());
        }
        
        if is_time_sensitive {
            reasoning_parts.push("Time-sensitive".to_string());
        }
        
        if file_size < 1_000_000 {
            reasoning_parts.push("Small file (quick transfer)".to_string());
        } else if file_size > 100_000_000 {
            reasoning_parts.push("Large file (background transfer)".to_string());
        }
        
        if network_quality.score < 0.5 {
            reasoning_parts.push("Bad network (prioritizing critical only)".to_string());
        }
        
        let reasoning = if reasoning_parts.is_empty() {
            format!("Standard priority (score: {:.2})", score)
        } else {
            format!("Priority score: {:.2} - {}", score, reasoning_parts.join(", "))
        };
        
        Self {
            priority,
            score,
            reasoning,
            factors,
        }
    }
}

