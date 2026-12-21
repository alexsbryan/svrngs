// SPDX-License-Identifier: AGPL-3.0-or-later
//! A link to a group, made in one place for `svrngs link` and the home page (start-home): its token drawn, its relays,
//! and its `Invite` in the record.

use std::path::Path;

use svrngs_core::link::{Origin, Token, SECRET_LEN};

use crate::iroh::PublicKey;
use crate::node::Host;
use crate::{actor_of, MintInvite, Person, RailError, Refused};
use svrngs_core::relay::Url;

/// How long a link lets people in: a day, upstream's one invite lapse (commonwealth-discovery membership.rs:53); the
/// core decides any lapse (u2-4b).
pub const LINK_LIFE_SECS: i64 = 24 * 60 * 60;

/// How many secrets [`draw`] tries before answering one whose token spells a kept word: the issuer's fixed key part may
/// spell one no secret changes.
const DRAWS: usize = 256;

/// Where this computer keeps the guest links it made, one file per link key (GUESTS §5): off the record, as only this
/// computer redeems one.
pub const VISIT_LINKS: &str = "visit-links";

/// A guest link as kept until redeemed or lapsed: its group, the visit's length in seconds from when the guest opens
/// it, and when it was made.
pub type VisitLink = (String, i64, i64);

/// The one spelling of the file in a group's directory that keeps the page
/// its https links print on (u2-7; group.rs `write_origin` writes it).
pub const ORIGIN_FILE: &str = "origin";

/// The page a group's directory `dir` keeps for its https links, `None` when none; an unreadable file is an error,
/// never an absence (ARCH 6).
pub fn kept_page(dir: &Path) -> Result<Option<Origin>, String> {
    let Some(raw) = crate::group::kept(&dir.join(ORIGIN_FILE)).map_err(|e| e.to_string())? else {
        tracing::debug!(target: "group", dir = %dir.display(), "group: no origin kept");
        return Ok(None);
    };
    Origin::parse(&raw)
        .map(Some)
        .ok_or_else(|| "not an http(s) address without a '#'".into())
}

/// A link made: its token, the page its https link is on when the group
/// keeps one, and, a device link, whose computer or phone it adds.
#[derive(Debug)]
pub struct Linked {
    pub token: Token,
    pub page: Option<Origin>,
    pub device: Option<Person>,
}

/// Why no link was made.
#[derive(Debug, thiserror::Error)]
pub enum Unminted {
    #[error("this computer does not stand in the group")]
    NotIn,
    #[error("{0}")]
    Unkept(String),
}

/// A fresh token for `issuer` via `relays`: its secret redrawn, up to [`DRAWS`] times, while the token spells a word
/// DESIGN §1 keeps from people.
#[expect(clippy::disallowed_methods, reason = "draws a link's secret")]
pub fn draw(issuer: PublicKey, relays: Vec<Url>) -> Token {
    let mut token = Token {
        issuer: ed25519_dalek::VerifyingKey::from_bytes(issuer.as_bytes())
            .expect("iroh's key is a checked ed25519 key (iroh-base key.rs:122-127)"),
        secret: [0; SECRET_LEN],
        relays,
    };
    for draw in 1..=DRAWS {
        // As identity.rs: getrandom failing is a host with no entropy.
        getrandom::fill(&mut token.secret).expect("failed to draw a link's secret");
        if !token.spells_a_kept_word() {
            tracing::debug!(target: "link", draw, "link: a token spelling no kept word");
            return token;
        }
    }
    tracing::debug!(target: "link", draws = DRAWS, "link: every draw spelled a kept word — the issuer's key or relay spells it; printed anyway");
    token
}

impl Host {
    /// An `Invite` for a fresh token lapsing [`LINK_LIFE_SECS`] after `now`, signed here, maybe adding `device_of`'s
    /// device; it closes the issuer's last.
    pub fn mint(
        &self,
        group: &str,
        relays: Vec<Url>,
        device_of: Option<String>,
        now: i64,
    ) -> Result<Token, Unminted> {
        let token = draw(self.transport.id(), relays);
        // Where this computer is reached, in the record before a joiner
        // pulls it, so the joiner can dial it back (relay-in-record).
        self.say_relay(self.home());
        let mint = MintInvite {
            key: actor_of(&token.key()),
            until: now + LINK_LIFE_SECS,
            device_of,
        };
        let recorded = match self.rail.commit(group, &mint) {
            Ok(Ok(recorded)) => recorded,
            Ok(Err(Refused::NoStanding)) => {
                tracing::debug!(target: "link", group, "link: refused — this computer does not stand in the group");
                return Err(Unminted::NotIn);
            }
            Ok(Err(Refused::Older)) => {
                tracing::debug!(target: "link", group, "link: refused — an older svrngs made the group");
                return Err(Unminted::Unkept(RailError::Older.to_string()));
            }
            Ok(Err(Refused::Uncounted(_))) => {
                return Err(Unminted::Unkept(format!(
                    "{group} would not count the link"
                )))
            }
            Ok(Err(Refused::Command(never))) => match never {},
            // An invite is an authority act, which commit never paces, and far within a line's bound.
            Ok(Err(Refused::Paced { .. } | Refused::TooMany | Refused::TooLarge)) => {
                return Err(Unminted::Unkept(format!("{group} paced an invite")))
            }
            Err(e) => return Err(Unminted::Unkept(e.to_string())),
        };
        tracing::debug!(target: "link", group, invite = %recorded.lines()[0].id, until = mint.until, "link: minted");
        Ok(token)
    }

    /// A link to `group` for the home page, `link` and `new`: https on the asked, kept or own page; a device or guest
    /// link; relays, the reached one first.
    pub fn link(
        &self,
        group: &str,
        device: bool,
        page: Option<&Origin>,
        visit: Option<i64>,
    ) -> Result<Linked, Unminted> {
        let _minting = (self.minting.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        self.link_held(group, device, page, visit)
    }

    /// `seed`'s group kept and `new`'s first link made, none minted between, so a link the home page makes at once is
    /// the newer. The refusal, or the link.
    pub fn keep_linked(
        &self,
        seed: &crate::group::Seed,
        page: Option<&Origin>,
        own: &[Url],
    ) -> Result<Result<Linked, Unminted>, String> {
        let _minting = (self.minting.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        self.keep_group(seed, page, own)?;
        tracing::debug!(target: "link", group = %seed.id(), "link: the group kept; its first link minted before any other");
        Ok(self.link_held(&seed.id(), false, None, None))
    }

    /// The page `group`'s https links print on: its own, read first, else this computer's origin, since a phone opens
    /// only an https link (give-page-host).
    pub(crate) fn printed_page(&self, group: &str) -> Result<Option<Origin>, String> {
        let dir = self.rail.group_dir(group).map_err(|e| e.to_string())?;
        kept_page(&dir)?.map_or_else(|| kept_page(self.rail.root()), |p| Ok(Some(p)))
    }

    /// [`Host::link`], its sequencer held.
    pub(crate) fn link_held(
        &self,
        group: &str,
        device: bool,
        page: Option<&Origin>,
        visit: Option<i64>,
    ) -> Result<Linked, Unminted> {
        let unkept = |e: &dyn std::fmt::Display| Unminted::Unkept(e.to_string());
        // Held first, so no journal is opened for a group it does not hold.
        let held = self.rail.namespaces().map_err(|e| unkept(&e))?;
        if !held.iter().any(|g| g == group) {
            tracing::debug!(target: "link", group, "link: refused — this computer does not hold the group");
            return Err(Unminted::NotIn);
        }
        let dir = self.rail.group_dir(group).map_err(|e| unkept(&e))?;
        if let Some(given) = page {
            crate::group::write_origin(&dir, given).map_err(|e| unkept(&e))?;
            tracing::debug!(target: "link", group, origin = given.as_str(), "link: the group's origin changed");
        }
        let page = self.printed_page(group).map_err(|e| unkept(&e))?;
        let (key, device) = device.then(|| self.own_person(group)).transpose()?.unzip();
        let now = crate::door::unix_now()
            .ok_or_else(|| unkept(&"this computer's clock reads before 1970"))?;
        // At most two of where the group meets, the home first (relay
        // fallbacks): a link with none no phone's page can open.
        let relays = self.meeting(group).carried(self.home().as_ref());
        if relays.is_empty() {
            tracing::warn!(target: "link", group, "link: no relay — the link carries the key alone, and no phone's page can open it");
        }
        let token = match visit {
            None => self.mint(group, relays, key, now)?,
            Some(_) if page.is_none() => {
                tracing::debug!(target: "link", group, "link: refused — a guest's link opens in a browser, and this group keeps no page");
                return Err(unkept(&"this group keeps no page for a guest to open"));
            }
            Some(length) => {
                let (token, dir) = (
                    draw(self.transport.id(), relays),
                    self.rail.root().join(VISIT_LINKS),
                );
                let kept = serde_json::to_vec(&(group, length, now)).map_err(|e| unkept(&e))?;
                let at = dir.join(actor_of(&token.key()));
                (std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(at, kept)))
                    .map_err(|e| unkept(&e))?;
                tracing::debug!(target: "link", group, length, "link: a guest's link, kept here and in no record");
                token
            }
        };
        tracing::debug!(target: "link", group, ?device, page = ?page.as_ref().map(Origin::as_str), "link: made, on the group's kept page too, else this computer's, when it keeps one");
        Ok(Linked {
            token,
            page,
            device,
        })
    }

    /// The guest link keyed `link`, claimed: removed as read, so it admits one guest once. None if never made here,
    /// already claimed, or lapsed.
    pub(crate) fn claim_visit(&self, link: &str, now: i64) -> Option<VisitLink> {
        let at = self.rail.root().join(VISIT_LINKS).join(link);
        let kept = (std::fs::read(&at).ok()).filter(|_| std::fs::remove_file(&at).is_ok());
        let kept = kept.and_then(|k| serde_json::from_slice::<VisitLink>(&k).ok());
        let lapsed = kept.as_ref().map(|k| now > k.2 + LINK_LIFE_SECS);
        tracing::debug!(target: "link", link, held = kept.is_some(), ?lapsed, "link: a guest's link claimed, if this computer made it and nobody claimed it first, and in time");
        kept.filter(|_| lapsed == Some(false))
    }

    /// This computer's person in `group`, by first key and name (bash-devices): whom a device link adds a device of.
    /// Standing as nobody makes none.
    pub fn own_person(&self, group: &str) -> Result<(String, Person), Unminted> {
        let me = actor_of(self.rail.signer());
        let standing = (self.rail.standing(group)).map_err(|e| Unminted::Unkept(e.to_string()))?;
        let own = (standing.member(&me)).map(|m| (m.person_key.clone(), m.person.clone()));
        tracing::debug!(target: "link", group, ?own, "link: a device link — this computer's person");
        own.ok_or(Unminted::NotIn)
    }
}

#[cfg(test)]
#[path = "invite_tests.rs"]
mod tests;
