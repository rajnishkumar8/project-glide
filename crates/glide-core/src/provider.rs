//! Provider capabilities and pricing policy, independent of operating system.
//! Network/authentication adapters are intentionally not implemented yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability { Text, Vision, SpeechToText, TextToSpeech, RealtimeAudioVideo, ToolCalling }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pricing { FreeQuota, Paid, SelfHosted, Unknown }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDescriptor { pub provider: String, pub model: String, pub capabilities: Vec<Capability>, pub pricing: Pricing }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostPolicy { FreeOnly, AllowPaid }
impl CostPolicy {
    /// Free quota is only eligible when the adapter can independently ensure it
    /// will not spill to paid usage. Unknown pricing must never pass free mode.
    pub fn permits(self, model: &ModelDescriptor, free_quota_verified: bool) -> bool {
        match (self, model.pricing) {
            (_, Pricing::Unknown) => false,
            (Self::FreeOnly, Pricing::Paid) => false,
            (Self::FreeOnly, Pricing::FreeQuota) => free_quota_verified,
            _ => true,
        }
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn free_only_fails_closed() {
        let mut model = ModelDescriptor { provider: "example".into(), model: "test".into(), capabilities: vec![Capability::Text], pricing: Pricing::FreeQuota };
        assert!(!CostPolicy::FreeOnly.permits(&model, false)); assert!(CostPolicy::FreeOnly.permits(&model, true));
        model.pricing = Pricing::Paid; assert!(!CostPolicy::FreeOnly.permits(&model, true)); model.pricing = Pricing::Unknown; assert!(!CostPolicy::AllowPaid.permits(&model, true));
    }
}
