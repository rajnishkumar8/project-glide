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

/// Each entry is a configured account/model pair. Credentials live outside the router.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection { ApiKey, Subscription, Agent, SelfHosted }

pub struct Profile {
    pub id: String,
    pub connection: Connection,
    pub model: ModelDescriptor,
    pub available: bool,
    pub free_quota_verified: bool,
}

pub struct Route<'a> {
    pub required: &'a [Capability],
    // The first entry is preferred. Only explicitly listed backups may be selected.
    pub accounts: &'a [&'a str],
    pub cost: CostPolicy,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RouteError { InvalidRequest, AmbiguousAccount, NoEligibleProvider }

impl Route<'_> {
    pub fn select<'a>(&self, profiles: &'a [Profile]) -> Result<&'a Profile, RouteError> {
        if self.required.is_empty() || self.accounts.iter().any(|id| id.trim().is_empty()) {
            return Err(RouteError::InvalidRequest);
        }
        for id in self.accounts {
            let mut matches = profiles.iter().filter(|p| p.id.as_str() == *id);
            let Some(profile) = matches.next() else { continue };
            if matches.next().is_some() { return Err(RouteError::AmbiguousAccount); }
            if profile.available
                && self.required.iter().all(|c| profile.model.capabilities.contains(c))
                && self.cost.permits(&profile.model, profile.free_quota_verified)
            {
                return Ok(profile);
            }
        }
        Err(RouteError::NoEligibleProvider)
    }
}

#[cfg(test)]
mod routing_tests {
    use super::*;
    fn profile(id: &str, capability: Capability) -> Profile {
        Profile {
            id: id.into(), connection: Connection::ApiKey, available: true,
            free_quota_verified: true,
            model: ModelDescriptor { provider: "sample".into(), model: id.into(),
                capabilities: vec![capability], pricing: Pricing::FreeQuota },
        }
    }

    #[test]
    fn independent_routes_respect_task_permissions() {
        let profiles = [profile("voice", Capability::SpeechToText), profile("brain", Capability::Text)];
        let speech = Route { required: &[Capability::SpeechToText], accounts: &["voice"], cost: CostPolicy::FreeOnly };
        let text = Route { required: &[Capability::Text], accounts: &["brain"], cost: CostPolicy::FreeOnly };
        let (a, b) = (speech.select(&profiles).unwrap(), text.select(&profiles).unwrap());
        assert_eq!((a.id.as_str(), b.id.as_str()), ("voice", "brain"));
        let blocked = Route { required: &[Capability::Text], ..speech };
        assert_eq!(blocked.select(&profiles).err(), Some(RouteError::NoEligibleProvider));
    }

    #[test]
    fn fallback_respects_price_availability_and_all_capabilities() {
        let mut profiles = [profile("first", Capability::Text), profile("second", Capability::Text)];
        let route = Route { required: &[Capability::Text, Capability::Vision],
            accounts: &["first", "second"], cost: CostPolicy::FreeOnly };
        profiles[1].model.capabilities.push(Capability::Vision);
        assert_eq!(route.select(&profiles).unwrap().id, "second");
        profiles[0].model.capabilities.push(Capability::Vision);
        assert_eq!(route.select(&profiles).unwrap().id, "first");
        profiles[0].available = false;
        profiles[1].free_quota_verified = false;
        assert_eq!(route.select(&profiles).err(), Some(RouteError::NoEligibleProvider));
        profiles[1].id = "first".into();
        assert_eq!(route.select(&profiles).err(), Some(RouteError::AmbiguousAccount));
    }
}


/// A transport owns credentials and must use only the selected account and model.
/// Never retry a submitted prompt on another provider.
pub trait TextProvider {
    type Error;
    fn complete(&mut self, account: &Profile, prompt: &str) -> Result<String, Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum TextError<E> {
    InvalidPrompt,
    Routing(RouteError),
    Provider(E),
}

impl Route<'_> {
    /// Select before sending. Even a route with no extra requirements needs text support.
    pub fn complete_text<P: TextProvider + ?Sized>(
        &self,
        profiles: &[Profile],
        provider: &mut P,
        prompt: &str,
    ) -> Result<String, TextError<P::Error>> {
        if prompt.trim().is_empty() {
            return Err(TextError::InvalidPrompt);
        }
        let mut required = self.required.to_vec();
        if !required.contains(&Capability::Text) {
            required.push(Capability::Text);
        }
        let route = Route { required: &required, accounts: self.accounts, cost: self.cost };
        let account = route.select(profiles).map_err(TextError::Routing)?;
        provider.complete(account, prompt).map_err(TextError::Provider)
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;

    #[derive(Default)]
    struct Fake(Vec<String>);

    impl TextProvider for Fake {
        type Error = &'static str;
        fn complete(&mut self, account: &Profile, prompt: &str) -> Result<String, Self::Error> {
            self.0.push(account.id.clone());
            match account.model.provider.as_str() {
                "local" => Ok(format!("local: {prompt}")),
                _ => Err("timeout"),
            }
        }
    }

    #[test]
    fn dispatch_checks_policy_and_never_replays_after_a_timeout() {
        let mut profiles = ["hosted", "local"].map(|id| Profile {
            id: id.into(),
            connection: if id == "local" { Connection::SelfHosted } else { Connection::ApiKey },
            model: ModelDescriptor {
                provider: id.into(), model: "test".into(),
                capabilities: vec![Capability::Vision],
                pricing: if id == "local" { Pricing::SelfHosted } else { Pricing::FreeQuota },
            },
            available: true,
            free_quota_verified: false,
        });
        let route = Route {
            accounts: &["hosted", "local"], required: &[Capability::Vision], cost: CostPolicy::FreeOnly,
        };
        let mut fake = Fake::default();
        profiles[0].model.capabilities.push(Capability::Text);
        assert_eq!(route.complete_text(&profiles, &mut fake, "hi"),
                   Err(TextError::Routing(RouteError::NoEligibleProvider)));
        profiles[1].model.capabilities.push(Capability::Text);
        assert_eq!(route.complete_text(&profiles, &mut fake, " "), Err(TextError::InvalidPrompt));
        assert!(fake.0.is_empty());
        assert_eq!(route.complete_text(&profiles, &mut fake, "hi").unwrap(), "local: hi");
        profiles[0].free_quota_verified = true;
        assert_eq!(route.complete_text(&profiles, &mut fake, "hi"), Err(TextError::Provider("timeout")));
        assert_eq!(fake.0, ["local", "hosted"]);
    }
}
