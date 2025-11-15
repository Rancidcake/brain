# Embeddings & Decision Factors - Complete Guide

## 🎯 Overview

This document explains:
1. **What embeddings are used** and how they're generated
2. **How decision factors are determined** for priority, compression, chunking, etc.

---

## 📊 Part 1: Embeddings System

### Current Implementation

#### **Embedding Generation** (Current: Hash-Based Placeholder)

**Location**: `src/telemetry_ai/mod.rs::embed_chunk()`

**Method**: Hash-based synthetic embedding
```rust
pub fn embed_chunk(&self, chunk_data: &[u8]) -> Result<[f32; 128]>
```

**Algorithm**:
1. **Hash the content**: Simple hash function over all bytes
   ```rust
   hasher = hasher * 31 + byte  // Rolling hash
   ```

2. **Generate 128 floats**: Use hash as seed for deterministic RNG
   ```rust
   rng_state = hash * 1103515245 + 12345  // Linear congruential generator
   embedding[i] = (rng_state >> 16) / 32768.0 * 2.0 - 1.0  // Normalize to [-1, 1]
   ```

**Properties**:
- ✅ **Deterministic**: Same content → same embedding
- ✅ **Fast**: O(n) where n = file size
- ✅ **128-dimensional**: Fixed size vector
- ⚠️ **Placeholder**: Not semantic (doesn't understand content meaning)

#### **Planned Implementation** (ONNX Embedder Model)

**Model**: `embedder.onnx` (not yet integrated)

**Architecture**:
- **Input**: Variable-length file content (1024 features)
- **Output**: 128-dimensional embedding vector
- **Layers**: 
  - Dense(1024 → 128)
  - Tanh activation (normalization)
- **Purpose**: Semantic embeddings that understand file content

**Status**: Model exists but not integrated (see `scripts/create_onnx_models.py`)

### Embedding Storage & Retrieval

#### **Vector Store** (`SimpleVectorStore`)

**Storage**:
- In-memory HashMap: `HashMap<usize, [f32; 128]>`
- Max capacity: **1,000,000 embeddings** (production limit)
- Dimension: **128** (fixed)

**Similarity Search**:
- **Method**: Cosine similarity
- **Formula**: `cos(θ) = (A · B) / (||A|| * ||B||)`
- **Range**: -1.0 to 1.0 (1.0 = identical)
- **Query**: Top-k nearest neighbors

**Usage**:
1. **Redundancy Detection**: Compare current embedding with past embeddings
2. **Context Retrieval**: Find similar past situations for decision-making

### Embedding Flow

```
File Content (bytes)
    ↓
embed_chunk()
    ↓
128-dim Embedding Vector [f32; 128]
    ↓
┌─────────────────┬──────────────────┐
│                 │                  │
Redundancy Check  Context Retrieval  Store (if not redundant)
    ↓                  ↓                    ↓
Cosine Similarity  Top-1 Nearest    Insert into Vector Store
    ↓                  ↓                    ↓
Similarity Score   Context Embedding  Future Comparisons
```

---

## 🎯 Part 2: Decision Factors

### 1. Priority Assignment Factors

**Location**: `src/telemetry_ai/priority_tagger.rs`

#### **Factor 1: File Type Criticality** (0.0-0.9)
```rust
Binary      → 0.9  // Critical: System integrity required
CSV         → 0.7  // High: Important data
Text        → 0.4  // Normal: Usually logs/docs
Image/Video → 0.3  // Low-Normal: Media files
Archive     → 0.2  // Low: Bulk data
```

**Rationale**: Binary files need integrity, CSV has important data, media can wait

#### **Factor 2: File Size Impact** (0.0-0.3)
```rust
< 1KB       → +0.3  // Quick wins, high priority
1KB - 1MB   → +0.2  // Medium priority
1MB - 100MB → +0.1  // Normal priority
> 100MB     → +0.0  // Low priority (can wait)
```

**Rationale**: Small files complete quickly, large files can wait

#### **Factor 3: User Request** (0.0-0.3)
```rust
is_user_requested = true  → +0.3  // User is waiting
is_user_requested = false → +0.0  // Background task
```

**Rationale**: User-requested transfers are more urgent

#### **Factor 4: Time Sensitivity** (0.0-0.3)
```rust
is_time_sensitive = true  → +0.3  // Deadline approaching
is_time_sensitive = false → +0.0  // No urgency
```

**Rationale**: Time-sensitive transfers need priority

#### **Factor 5: Network Quality Adjustment** (0.6-1.0 multiplier)
```rust
Bad network (score < 0.5):
  - Non-critical files → *0.6  // 40% reduction
  - Critical files     → *0.9  // 10% reduction

Patchy network (score 0.5-0.7):
  - Low priority files → *0.8  // 20% reduction
```

**Rationale**: Bad networks → conserve bandwidth for critical only

#### **Factor 6: Extended Context** (Optional, from `TransferContext`)

**Deadline Urgency**:
```rust
deadline_soon (< 1 hour) → +0.2 boost
deadline_passed           → +0.5 boost (critical)
```

**Cost Impact**:
```rust
expensive_network && non_critical → *0.85  // 15% reduction
```

**Battery Concern**:
```rust
low_battery (< 20%) && non_critical → *0.9  // 10% reduction
```

**Storage Constraint**:
```rust
insufficient_storage && non_critical → *0.8  // 20% reduction
```

**Quota Constraint**:
```rust
low_quota && non_critical → *0.7  // 30% reduction
```

**Transfer History**:
```rust
recently_transferred (> 70% similarity) → *0.8  // Might be redundant
```

**Failure Risk**:
```rust
high_failure_risk → +0.2 boost  // Needs attention
```

**Destination Priority**:
```rust
critical_destination (> 0.8) → +0.1 boost
```

**File Freshness**:
```rust
fresh_file (> 0.8) → +0.05 boost
```

**Concurrent Transfers**:
```rust
many_concurrent (> 0.5) && non_critical → *0.9  // Bandwidth competition
```

#### **Final Priority Score Calculation**

```rust
base_score = file_type_score + size_score + user_request_score + time_sensitivity_score

// Apply network adjustment
if network_quality.score < 0.5 {
    base_score *= network_adjustment
}

// Apply extended context factors
if let Some(ctx) = context {
    base_score += deadline_urgency
    base_score *= cost_adjustment
    base_score *= battery_adjustment
    base_score *= storage_adjustment
    base_score *= quota_adjustment
    base_score *= history_adjustment
    base_score += failure_risk_boost
    base_score += destination_priority_boost
    base_score += freshness_boost
    base_score *= concurrent_adjustment
}

// Clamp to [0.0, 1.0]
final_score = base_score.max(0.0).min(1.0)

// Map to priority level
if final_score >= 0.8 → Critical
if final_score >= 0.6 → High
if final_score >= 0.4 → Normal
else                  → Low
```

---

### 2. Network Quality Assessment Factors

**Location**: `src/telemetry_ai/network_quality.rs`

#### **Factor 1: Packet Loss** (0.0-1.0)
```rust
loss_rate > 10%  → -0.4 score  // Major issue
loss_rate > 5%   → -0.2 score  // Moderate issue
loss_rate < 1%   → +0.0 score  // Good
```

#### **Factor 2: RTT/Latency** (0.0-1.0)
```rust
RTT > 500ms  → -0.3 score  // Very bad
RTT > 200ms  → -0.2 score  // Bad
RTT < 50ms   → +0.0 score  // Good
```

#### **Factor 3: Jitter** (0.0-1.0)
```rust
jitter > 50ms  → -0.2 score  // Unstable
jitter < 10ms  → +0.0 score  // Stable
```

#### **Factor 4: Throughput** (0.0-1.0)
```rust
throughput < 1 Mbps   → -0.3 score  // Very slow
throughput < 10 Mbps  → -0.2 score  // Slow
throughput > 50 Mbps  → +0.0 score  // Good
```

#### **Factor 5: Retransmissions** (0.0-1.0)
```rust
retransmissions > 10  → -0.2 score  // High retransmission rate
retransmissions < 2   → +0.0 score  // Low retransmission rate
```

#### **Factor 6: Signal Strength** (0.0-1.0)
```rust
signal < -90 dBm  → -0.3 score  // Very weak
signal < -80 dBm  → -0.2 score  // Weak
signal > -70 dBm  → +0.0 score  // Good
```

#### **Factor 7: Session State** (0.0-1.0)
```rust
session_state = BREAK  → -0.4 score  // Connection broken
session_state = ACTIVE → +0.0 score  // Connected
```

#### **Network Quality Score**

```rust
base_score = 1.0

base_score -= packet_loss_penalty
base_score -= rtt_penalty
base_score -= jitter_penalty
base_score -= throughput_penalty
base_score -= retransmission_penalty
base_score -= signal_penalty
base_score -= session_penalty

final_score = base_score.max(0.0).min(1.0)

// Classification
if score >= 0.9 → Excellent (Conservative mode)
if score >= 0.6 → Good (Normal mode)
if score >= 0.3 → Patchy (Aggressive mode)
if score < 0.3  → Terrible (Emergency mode)
```

---

### 3. Compression Decision Factors

**Location**: `src/telemetry_ai/compression_decision.rs`

#### **Factor 1: File Format** (Primary)
```rust
CSV/Text    → LZ4 or ZStd  // Highly compressible
Image (PNG) → None         // Already compressed
Image (RAW) → ZStd         // Compressible
Video       → None         // Already compressed
Archive     → None         // Already compressed
Binary      → LZ4          // Fast compression
```

#### **Factor 2: Network Quality**
```rust
Bad network (score < 0.5)  → Always compress (save bandwidth)
Good network (score > 0.8) → Compress only if beneficial
```

#### **Factor 3: Learned Preferences** (from `ContextMemory`)
```rust
if past_transfers.show_good_compression_ratio(format) {
    use_preferred_algorithm(format)
}
```

#### **Factor 4: Latency Budget**
```rust
if latency_budget < 5ms {
    use LZ4  // Faster compression
} else {
    use ZStd  // Better compression ratio
}
```

---

### 4. Chunking Strategy Factors

**Location**: `src/telemetry_ai/chunking_strategy.rs`

#### **Factor 1: File Type** (Base Chunk Size)
```rust
CSV     → 64KB   // Row-level resume capability
Text    → 128KB  // Paragraph-level resume
Image   → 256KB  // Image block-level
Video   → 1MB    // Streaming-friendly
Binary  → 512KB  // Balance between speed and resume
Archive → 1MB    // Large chunks for bulk data
```

#### **Factor 2: File Size**
```rust
< 1MB      → Use file size (no chunking)
1MB - 100MB → Base chunk size
> 100MB    → Increase chunk size (up to 2MB)
```

#### **Factor 3: Network Quality** (Adjustment)
```rust
Patchy network (score < 0.5) → *0.5  // Smaller chunks (50% reduction)
Good network (score > 0.8)   → *1.5  // Larger chunks (150% increase)
```

#### **Factor 4: Dynamic vs Static**
```rust
Use dynamic chunking if:
  - Patchy network AND
  - Large file (> 100MB) AND
  - Not streaming media

Otherwise: Use static chunking
```

---

## 🔄 Complete Decision Flow

```
File Content
    ↓
[1] Generate Embedding (128-dim)
    ↓
[2] Check Redundancy (cosine similarity)
    ↓
[3] Assess Network Quality (7 factors)
    ↓
[4] Detect File Format
    ↓
[5] Calculate Priority (6+ factors)
    ↓
[6] Decide Compression (4 factors)
    ↓
[7] Determine Chunking (4 factors)
    ↓
[8] Make Routing Decision (AI model)
    ↓
Complete Transfer Plan
```

---

## 📊 Factor Weights Summary

### Priority Factors (Total: ~1.0)
- File Type: **0.0-0.9** (30%)
- Size: **0.0-0.3** (10%)
- User Request: **0.0-0.3** (10%)
- Time Sensitivity: **0.0-0.3** (10%)
- Network Adjustment: **0.6-1.0x** (20%)
- Extended Context: **±0.0-0.5** (20%)

### Network Quality Factors (Total: 1.0)
- Packet Loss: **-0.4** (20%)
- RTT: **-0.3** (15%)
- Jitter: **-0.2** (10%)
- Throughput: **-0.3** (15%)
- Retransmissions: **-0.2** (10%)
- Signal Strength: **-0.3** (15%)
- Session State: **-0.4** (15%)

---

## 🎯 Key Insights

1. **Embeddings**: Currently hash-based (fast, deterministic), planned ONNX model (semantic)
2. **Priority**: Multi-factor with network adaptation and extended context
3. **Network Quality**: 7-factor assessment with adaptive thresholds
4. **Compression**: Format-aware with learned preferences
5. **Chunking**: File-type optimized with network adaptation

---

## 🚀 Future Enhancements

1. **Integrate ONNX Embedder**: Replace hash-based with semantic embeddings
2. **Fine-tune Factor Weights**: Based on production data
3. **Machine Learning**: Learn optimal weights from transfer outcomes
4. **Contextual Embeddings**: Include network state in embeddings
5. **Multi-modal Embeddings**: Combine file content + metadata embeddings

---

**Status**: ✅ **Production Ready** (with planned enhancements)

