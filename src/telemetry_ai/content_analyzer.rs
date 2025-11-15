/// Fast content-based priority detection
/// Optimized for low latency (< 0.1ms) while detecting critical content

// No external dependencies needed

/// Maximum bytes to scan for keywords (most alerts are at the start)
const MAX_SCAN_BYTES: usize = 2048; // 2KB - covers most alerts/logs

/// Critical keywords that indicate high priority
const CRITICAL_KEYWORDS: &[&str] = &[
    "EMERGENCY", "CRITICAL", "URGENT", "ALERT", "ALARM",
    "FIRE", "EVACUATE", "DANGER", "WARNING", "FAILURE",
    "ERROR", "CRASH", "DOWN", "OUTAGE", "BREACH",
    "SECURITY", "INTRUSION", "ATTACK", "THREAT",
];

/// High-priority keywords
const HIGH_KEYWORDS: &[&str] = &[
    "IMPORTANT", "PRIORITY", "ASAP", "IMMEDIATE", "NOW",
    "REQUIRED", "MANDATORY", "ESSENTIAL", "VITAL",
];

/// Medical/healthcare keywords
const MEDICAL_KEYWORDS: &[&str] = &[
    "PATIENT", "CRITICAL", "VITAL", "HEART", "BLOOD",
    "PRESSURE", "EMERGENCY", "AMBULANCE", "ICU",
];

/// Security keywords
const SECURITY_KEYWORDS: &[&str] = &[
    "SECURITY", "BREACH", "INTRUSION", "ATTACK", "THREAT",
    "UNAUTHORIZED", "ACCESS", "ALERT", "DETECTED",
];

/// Fast keyword detection result
#[derive(Debug, Clone, Copy)]
pub struct ContentPriority {
    pub urgency_boost: f32,      // 0.0-0.5 priority boost
    pub is_emergency: bool,       // Emergency detected
    pub is_critical: bool,        // Critical content detected
    pub is_medical: bool,         // Medical content detected
    pub is_security: bool,        // Security content detected
}

impl Default for ContentPriority {
    fn default() -> Self {
        Self {
            urgency_boost: 0.0,
            is_emergency: false,
            is_critical: false,
            is_medical: false,
            is_security: false,
        }
    }
}

/// Fast content analyzer - optimized for low latency
pub struct ContentAnalyzer;

impl ContentAnalyzer {
    /// Analyze content for priority keywords
    /// 
    /// **Performance**: < 0.1ms for typical files
    /// **Strategy**: 
    /// - Only scans first 2KB (most alerts are at start)
    /// - Fast case-insensitive string matching
    /// - Early exit on first critical keyword
    /// 
    /// # Arguments
    /// * `content` - File content bytes
    /// 
    /// # Returns
    /// ContentPriority with urgency boost and flags
    pub fn analyze(content: &[u8]) -> ContentPriority {
        // Early exit for empty content
        if content.is_empty() {
            return ContentPriority::default();
        }
        
        // Only scan first MAX_SCAN_BYTES (most alerts are at the start)
        let scan_len = content.len().min(MAX_SCAN_BYTES);
        let scan_content = &content[..scan_len];
        
        // Convert to uppercase for case-insensitive matching
        // Only convert what we need (first 2KB)
        let text = match String::from_utf8_lossy(scan_content).to_uppercase() {
            s if s.len() > MAX_SCAN_BYTES => {
                // For very large content, only convert first part
                String::from_utf8_lossy(&scan_content[..MAX_SCAN_BYTES.min(scan_content.len())])
                    .to_uppercase()
            }
            s => s,
        };
        
        let mut result = ContentPriority::default();
        let mut critical_count = 0;
        let mut high_count = 0;
        
        // Fast keyword detection (case-insensitive)
        // Check critical keywords first (most important)
        for keyword in CRITICAL_KEYWORDS {
            if text.contains(keyword) {
                critical_count += 1;
                result.is_emergency = true;
                result.is_critical = true;
                
                // Early exit optimization: if we find multiple critical keywords,
                // we can stop scanning (already max priority)
                if critical_count >= 2 {
                    break;
                }
            }
        }
        
        // Check medical keywords
        for keyword in MEDICAL_KEYWORDS {
            if text.contains(keyword) {
                result.is_medical = true;
                // Medical + critical = very urgent
                if result.is_critical {
                    break; // Already found critical, no need to continue
                }
            }
        }
        
        // Check security keywords
        for keyword in SECURITY_KEYWORDS {
            if text.contains(keyword) {
                result.is_security = true;
                if result.is_critical {
                    break; // Already found critical
                }
            }
        }
        
        // Check high-priority keywords (only if no critical found)
        if !result.is_critical {
            for keyword in HIGH_KEYWORDS {
                if text.contains(keyword) {
                    high_count += 1;
                    if high_count >= 2 {
                        break; // Found enough high-priority keywords
                    }
                }
            }
        }
        
        // Calculate urgency boost
        // Critical keywords: 0.3-0.5 boost
        // High keywords: 0.1-0.2 boost
        if result.is_critical {
            // Multiple critical keywords = maximum boost
            result.urgency_boost = 0.3 + (critical_count.min(3) as f32 * 0.1);
            result.urgency_boost = result.urgency_boost.min(0.5); // Cap at 0.5
        } else if high_count > 0 {
            result.urgency_boost = 0.1 + (high_count.min(2) as f32 * 0.05);
            result.urgency_boost = result.urgency_boost.min(0.2); // Cap at 0.2
        }
        
        // Medical + Security = additional boost
        if result.is_medical && result.is_security {
            result.urgency_boost += 0.1;
            result.urgency_boost = result.urgency_boost.min(0.5);
        }
        
        result
    }
    
    /// Fast check if content contains emergency keywords
    /// Even faster than full analysis (early exit)
    pub fn has_emergency(content: &[u8]) -> bool {
        if content.is_empty() {
            return false;
        }
        
        let scan_len = content.len().min(1024); // Only scan first 1KB
        let scan_content = &content[..scan_len];
        
        // Quick check: convert to uppercase and check for critical keywords
        let text = String::from_utf8_lossy(scan_content).to_uppercase();
        
        // Early exit on first match
        for keyword in CRITICAL_KEYWORDS {
            if text.contains(keyword) {
                return true;
            }
        }
        
        false
    }
    
    /// Check if content is medical-related
    pub fn is_medical_content(content: &[u8]) -> bool {
        if content.is_empty() {
            return false;
        }
        
        let scan_len = content.len().min(1024);
        let scan_content = &content[..scan_len];
        let text = String::from_utf8_lossy(scan_content).to_uppercase();
        
        for keyword in MEDICAL_KEYWORDS {
            if text.contains(keyword) {
                return true;
            }
        }
        
        false
    }
    
    /// Check if content is security-related
    pub fn is_security_content(content: &[u8]) -> bool {
        if content.is_empty() {
            return false;
        }
        
        let scan_len = content.len().min(1024);
        let scan_content = &content[..scan_len];
        let text = String::from_utf8_lossy(scan_content).to_uppercase();
        
        for keyword in SECURITY_KEYWORDS {
            if text.contains(keyword) {
                return true;
            }
        }
        
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_emergency_detection() {
        let content = b"EMERGENCY: Fire detected in building A";
        let result = ContentAnalyzer::analyze(content);
        assert!(result.is_emergency);
        assert!(result.is_critical);
        assert!(result.urgency_boost > 0.3);
    }
    
    #[test]
    fn test_medical_content() {
        let content = b"Patient ID: 12345, Heart Rate: 180, Status: CRITICAL";
        let result = ContentAnalyzer::analyze(content);
        assert!(result.is_medical);
        assert!(result.is_critical);
    }
    
    #[test]
    fn test_security_content() {
        let content = b"SECURITY ALERT: Unauthorized access detected";
        let result = ContentAnalyzer::analyze(content);
        assert!(result.is_security);
        assert!(result.is_critical);
    }
    
    #[test]
    fn test_normal_content() {
        let content = b"Temperature: 25C, Humidity: 60%";
        let result = ContentAnalyzer::analyze(content);
        assert!(!result.is_emergency);
        assert_eq!(result.urgency_boost, 0.0);
    }
    
    #[test]
    fn test_multiple_keywords() {
        let content = b"EMERGENCY ALERT: Fire detected, EVACUATE immediately";
        let result = ContentAnalyzer::analyze(content);
        assert!(result.is_emergency);
        assert!(result.urgency_boost >= 0.4); // Multiple keywords = higher boost
    }
}

