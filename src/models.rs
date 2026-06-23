/// Data models for the Facebook group member scraper.

/// Represents a single member extracted from a Facebook group.
#[derive(Debug, Clone)]
pub struct GroupMember {
    /// The member's full display name.
    pub name: String,
    /// The member's Facebook profile URL.
    pub profile_url: String,
}

impl GroupMember {
    pub fn new(name: String, profile_url: String) -> Self {
        Self { name, profile_url }
    }
}
