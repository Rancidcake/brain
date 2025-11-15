/// Extended transfer context with additional factors for better decision-making
/// 
/// This module adds critical factors that were missing from the initial design:
/// - Transfer deadlines (absolute time, not just boolean)
/// - Network cost considerations (metered vs unmetered)
/// - Resource constraints (battery, storage, bandwidth quota)
/// - Transfer history and patterns
/// - Concurrent transfer impact
/// - File freshness and access patterns

// Timestamp calculation moved to ProductionGuard

/// Extended context for transfer decisions
#[derive(Debug, Clone)]
pub struct TransferContext {
    /// Absolute deadline (Unix timestamp, 0 = no deadline)
    pub deadline_timestamp: u64,
    
    /// Network cost per MB (0.0 = free/unmetered, >0.0 = cost in currency units)
    pub network_cost_per_mb: f32,
    
    /// Battery level (0.0-1.0, 1.0 = full, None = not applicable/desktop)
    pub battery_level: Option<f32>,
    
    /// Is device charging? (None = desktop/not applicable)
    pub is_charging: Option<bool>,
    
    /// Available storage space in bytes (None = unknown)
    pub available_storage_bytes: Option<u64>,
    
    /// Number of concurrent transfers
    pub concurrent_transfers: u32,
    
    /// Transfer queue depth (files waiting to transfer)
    pub queue_depth: u32,
    
    /// File modification time (Unix timestamp, for freshness check)
    pub file_modification_time: u64,
    
    /// How many times this file has been transferred before
    pub transfer_count: u32,
    
    /// Last transfer time (Unix timestamp, 0 = never transferred)
    pub last_transfer_time: u64,
    
    /// Number of previous transfer failures for this file
    pub failure_count: u32,
    
    /// Is this a metered connection? (cellular, satellite)
    pub is_metered: bool,
    
    /// Remaining bandwidth quota in MB (None = unlimited)
    pub bandwidth_quota_remaining_mb: Option<f32>,
    
    /// File access frequency (times accessed per day, 0.0 = never accessed)
    pub access_frequency_per_day: f32,
    
    /// Is this file part of a dependency chain?
    pub has_dependencies: bool,
    
    /// Destination priority (0.0-1.0, 1.0 = critical destination)
    pub destination_priority: f32,
    
    /// Time of day factor (0.0-1.0, 1.0 = peak hours, 0.0 = off-peak)
    pub time_of_day_factor: f32,
}

impl Default for TransferContext {
    fn default() -> Self {
        let now = crate::telemetry_ai::production_guard::ProductionGuard::current_timestamp();
        
        Self {
            deadline_timestamp: 0, // No deadline
            network_cost_per_mb: 0.0, // Free
            battery_level: None, // Desktop/unknown
            is_charging: None, // Desktop/unknown
            available_storage_bytes: None, // Unknown
            concurrent_transfers: 0,
            queue_depth: 0,
            file_modification_time: now, // Assume current
            transfer_count: 0,
            last_transfer_time: 0, // Never transferred
            failure_count: 0,
            is_metered: false, // Assume unmetered
            bandwidth_quota_remaining_mb: None, // Unlimited
            access_frequency_per_day: 0.0, // Never accessed
            has_dependencies: false,
            destination_priority: 0.5, // Normal priority
            time_of_day_factor: 0.5, // Normal time
        }
    }
}

impl TransferContext {
    /// Calculate urgency score based on deadline
    /// Returns 0.0-1.0, where 1.0 = deadline very soon
    pub fn deadline_urgency(&self) -> f32 {
        if self.deadline_timestamp == 0 {
            return 0.0; // No deadline
        }
        
        let now = crate::telemetry_ai::production_guard::ProductionGuard::current_timestamp();
        
        if now >= self.deadline_timestamp {
            return 1.0; // Deadline passed, maximum urgency
        }
        
        let time_remaining = self.deadline_timestamp - now;
        
        // Urgency increases exponentially as deadline approaches
        // 1 hour remaining = 0.5 urgency
        // 10 minutes remaining = 0.9 urgency
        // 1 minute remaining = 0.99 urgency
        if time_remaining < 60 {
            // Less than 1 minute
            0.99
        } else if time_remaining < 600 {
            // Less than 10 minutes
            0.9
        } else if time_remaining < 3600 {
            // Less than 1 hour
            0.5 + (3600.0 - time_remaining as f32) / 3600.0 * 0.4
        } else if time_remaining < 86400 {
            // Less than 1 day
            0.3 + (86400.0 - time_remaining as f32) / 86400.0 * 0.2
        } else {
            // More than 1 day
            0.1 + (86400.0 * 7.0 - time_remaining as f32).max(0.0) / (86400.0 * 7.0) * 0.2
        }
    }
    
    /// Calculate file freshness score (0.0-1.0, 1.0 = very fresh)
    pub fn file_freshness(&self) -> f32 {
        let now = crate::telemetry_ai::production_guard::ProductionGuard::current_timestamp();
        
        let age_seconds = now.saturating_sub(self.file_modification_time);
        
        // Freshness decays over time
        // 1 hour old = 0.95 freshness
        // 1 day old = 0.7 freshness
        // 1 week old = 0.3 freshness
        // 1 month old = 0.1 freshness
        if age_seconds < 3600 {
            0.95 + (3600.0 - age_seconds as f32) / 3600.0 * 0.05
        } else if age_seconds < 86400 {
            0.7 + (86400.0 - age_seconds as f32) / 86400.0 * 0.25
        } else if age_seconds < 604800 {
            0.3 + (604800.0 - age_seconds as f32) / 604800.0 * 0.4
        } else if age_seconds < 2592000 {
            0.1 + (2592000.0 - age_seconds as f32) / 2592000.0 * 0.2
        } else {
            0.1
        }
    }
    
    /// Calculate cost impact score (0.0-1.0, 1.0 = very expensive)
    pub fn cost_impact(&self, file_size_mb: f32) -> f32 {
        if !self.is_metered || self.network_cost_per_mb == 0.0 {
            return 0.0; // Free/unmetered
        }
        
        let total_cost = file_size_mb * self.network_cost_per_mb;
        
        // Normalize cost (assume $0.01/MB is expensive)
        // $0.01/MB = 1.0 impact
        // $0.001/MB = 0.1 impact
        (total_cost / 0.01).min(1.0)
    }
    
    /// Check if battery is a concern
    pub fn battery_concern(&self) -> bool {
        if let Some(battery) = self.battery_level {
            battery < 0.2 && self.is_charging != Some(true) // Low battery and not charging
        } else {
            false // Desktop/unknown, not a concern
        }
    }
    
    /// Check if storage is sufficient
    pub fn has_sufficient_storage(&self, required_bytes: u64) -> bool {
        if let Some(available) = self.available_storage_bytes {
            // Need at least 2x the file size for safety (compression, temp files)
            available >= required_bytes * 2
        } else {
            true // Unknown, assume sufficient
        }
    }
    
    /// Check if bandwidth quota is sufficient
    pub fn has_sufficient_quota(&self, required_mb: f32) -> bool {
        if let Some(quota) = self.bandwidth_quota_remaining_mb {
            quota >= required_mb * 1.1 // Need 10% buffer
        } else {
            true // Unlimited
        }
    }
    
    /// Calculate transfer history factor (0.0-1.0)
    /// Higher = file transferred recently/frequently (might be redundant)
    pub fn transfer_history_factor(&self) -> f32 {
        if self.transfer_count == 0 {
            return 0.0; // Never transferred
        }
        
        let now = crate::telemetry_ai::production_guard::ProductionGuard::current_timestamp();
        
        let time_since_last = if self.last_transfer_time > 0 {
            now.saturating_sub(self.last_transfer_time)
        } else {
            u64::MAX
        };
        
        // If transferred recently (< 1 hour), high factor (might be redundant)
        if time_since_last < 3600 {
            0.8
        } else if time_since_last < 86400 {
            0.4
        } else {
            0.1
        }
    }
    
    /// Calculate failure risk (0.0-1.0, 1.0 = high risk)
    pub fn failure_risk(&self) -> f32 {
        if self.failure_count == 0 {
            return 0.0;
        }
        
        // Exponential increase with failures
        // 1 failure = 0.3 risk
        // 2 failures = 0.6 risk
        // 3+ failures = 0.9 risk
        (1.0 - (0.7_f32).powi(self.failure_count as i32)).min(0.9)
    }
    
    /// Calculate concurrent transfer impact (0.0-1.0, 1.0 = high impact)
    pub fn concurrent_impact(&self) -> f32 {
        // More concurrent transfers = more competition for bandwidth
        if self.concurrent_transfers == 0 {
            return 0.0;
        }
        
        // 1 transfer = 0.1 impact
        // 5 transfers = 0.5 impact
        // 10+ transfers = 0.9 impact
        (self.concurrent_transfers as f32 / 10.0).min(0.9)
    }
}

