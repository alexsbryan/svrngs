// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's seed and id: the hash of founder key, name, group name and salt, so same-named groups differ and an
//! issuer's seed proves its id. No I/O.

use alloc::string::{String, ToString};
use alloc::vec;

use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};

use crate::{authority::GroupPolicy, field, Name, Person, Roster};

/// What a group is founded on. Every field is inside the id's hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seed {
    name: Name,
    founder: Name,
    key: VerifyingKey,
    salt: [u8; 16],
    pub(crate) policy: Option<GroupPolicy>,
}

impl Seed {
    /// A sources-v1 seed, the only kind svrngs makes now. Its policy is part
    /// of its identity, and an older svrngs refuses its seed field.
    pub fn from_parts(name: Name, founder: Name, key: VerifyingKey, salt: [u8; 16]) -> Self {
        Self {
            name,
            founder,
            key,
            salt,
            policy: Some(GroupPolicy::SourcesV1),
        }
    }

    /// Whether an older svrngs made the group, as its roster says
    /// ([`Roster::older`]).
    pub fn older(&self) -> bool {
        self.roster().older()
    }

    /// The group's id: whole BLAKE3, 64 lowercase hex, of `DOMAIN || name || founder || key || salt`, length-prefixed.
    /// It names the group's directory.
    pub fn id(&self) -> String {
        let mut input = match self.policy {
            None => crate::sig::GROUP_ID_DOMAIN,
            Some(GroupPolicy::SourcesV1) => crate::sig::SOURCE_GROUP_ID_DOMAIN,
        }
        .to_vec();
        field(&mut input, self.name.as_str().as_bytes());
        field(&mut input, self.founder.as_str().as_bytes());
        input.extend_from_slice(self.key.as_bytes());
        input.extend_from_slice(&self.salt);
        blake3::hash(&input).to_hex().to_string()
    }

    pub fn name(&self) -> &Name {
        &self.name
    }

    pub fn founder(&self) -> &Name {
        &self.founder
    }

    /// The founder's key, as the record spells an actor.
    pub fn founder_actor(&self) -> String {
        hex::encode(self.key.as_bytes())
    }

    /// The register's seed: the founder's key, bound to the founder's name
    /// (DESIGN §6). The one writer of a group's `roster.json`.
    pub fn roster(&self) -> Roster {
        let founder = (
            Person::from(self.founder.clone()),
            vec![self.founder_actor()],
        );
        Roster {
            policy: self.policy,
            ..Roster::new([founder].into())
        }
    }

    /// The seed from its four fields as text, as `seed.json` holds them,
    /// sources-v1 until [`Self::from_text`] reads its file's policy.
    pub fn parse(name: &str, founder: &str, key_hex: &str, salt_hex: &str) -> Option<Self> {
        let key: [u8; 32] = hex::decode(key_hex).ok()?.try_into().ok()?;
        let key = VerifyingKey::from_bytes(&key).ok()?;
        let salt: [u8; 16] = hex::decode(salt_hex).ok()?.try_into().ok()?;
        Some(Self::from_parts(
            Name::kept(name.to_string()).ok()?,
            Name::kept(founder.to_string()).ok()?,
            key,
            salt,
        ))
    }

    /// The seed as `seed.json` holds it.
    pub fn to_text(&self) -> String {
        let file = SeedFile {
            name: self.name.as_str().to_string(),
            founder: self.founder.as_str().to_string(),
            key: self.founder_actor(),
            salt: hex::encode(self.salt),
            policy: self.policy,
        };
        serde_json::to_string_pretty(&file).expect("a seed serializes")
    }

    /// A seed from `seed.json`'s text.
    pub fn from_text(raw: &str) -> Result<Self, String> {
        let file: SeedFile = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut seed = Self::parse(&file.name, &file.founder, &file.key, &file.salt)
            .ok_or_else(|| String::from("a field is not what a seed holds"))?;
        seed.policy = file.policy;
        Ok(seed)
    }
}

/// `seed.json`'s shape.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SeedFile {
    name: String,
    founder: String,
    key: String,
    salt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    policy: Option<GroupPolicy>,
}

/// The seed an issuer answered for `group`, believed only when it hashes
/// to `group`: an issuer answering another group's seed is not believed.
pub fn answered(group: &str, text: &str) -> Option<Seed> {
    let seed = Seed::from_text(text)
        .inspect_err(|why| {
            tracing::debug!(target: "group", group, why, "group: refused — the seed answered is not a seed");
        })
        .ok()?;
    if seed.id() != group {
        tracing::debug!(target: "group", group, hashes_to = %seed.id(), "group: refused — the seed answered is another group's");
        return None;
    }
    Some(seed)
}
