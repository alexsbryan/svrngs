// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every relay URL this computer makes or reads, without the DNS root's trailing dot, since WebKit refuses TLS to such
//! a host ([`svrngs_core::relay`]).

use iroh::address_lookup::{
    AddressLookup, AddressLookupBuilder, AddressLookupBuilderError, EndpointData, EndpointInfo,
    Error, Item,
};
use iroh::{Endpoint, EndpointId, RelayMap, RelayUrl};
use n0_future::boxed::BoxStream;
use n0_future::StreamExt as _;

/// `url` without its host's trailing dot ([`svrngs_core::relay::dotless`]).
pub fn dotless(url: RelayUrl) -> RelayUrl {
    RelayUrl::from(svrngs_core::relay::dotless(url.into()))
}

/// A relay's URL as written, read dotless: svrngs-core's one reading
/// ([`svrngs_core::relay::parse`], which says a refusal), as iroh's URL.
pub fn parse(raw: &str) -> Result<RelayUrl, svrngs_core::relay::ParseError> {
    svrngs_core::relay::parse(raw).map(RelayUrl::from)
}

/// n0's relays as iroh configures them, but dotless (`iroh-1.0.2/src/defaults.rs:27-33`); iroh's choice of production
/// or staging is kept.
pub fn n0_relays() -> RelayMap {
    dotless_map(&iroh::endpoint::default_relay_mode().relay_map())
}

/// `map`, its relays' URLs dotless and nothing else changed.
pub fn dotless_map(map: &RelayMap) -> RelayMap {
    map.relays::<Vec<_>>()
        .into_iter()
        .map(|relay| {
            let mut relay = (*relay).clone();
            relay.url = dotless(relay.url);
            relay
        })
        .collect()
}

/// An address lookup built as `B` builds it, whose answers' relays are dotless; what it publishes passes unchanged, as
/// this computer's relay is dotless.
#[derive(Debug)]
pub struct DotlessLookup<B>(pub B);

impl<B: AddressLookupBuilder> AddressLookupBuilder for DotlessLookup<B> {
    fn into_address_lookup(
        self,
        endpoint: &Endpoint,
    ) -> Result<impl AddressLookup, AddressLookupBuilderError> {
        Ok(Dotless(self.0.into_address_lookup(endpoint)?))
    }
}

/// A built lookup, its answers' relays made dotless as they arrive.
#[derive(Debug)]
pub struct Dotless<L>(pub L);

impl<L: AddressLookup> AddressLookup for Dotless<L> {
    fn publish(&self, data: &EndpointData) {
        self.0.publish(data);
    }

    fn resolve(&self, endpoint_id: EndpointId) -> Option<BoxStream<Result<Item, Error>>> {
        let answers = self.0.resolve(endpoint_id)?;
        // `Box::pin`, not `.boxed()`: in a browser iroh's stream is not
        // `Send` (n0-future-0.3.2/src/lib.rs:64-72), and the page builds
        // this file too.
        Some(Box::pin(answers.map(|answer| answer.map(dotless_item))))
    }
}

/// `item` with each relay it names dotless, else as it came.
fn dotless_item(item: Item) -> Item {
    let info = item.endpoint_info();
    let mut data = info.data.clone();
    data.clear_relay_urls();
    for relay in info.relay_urls() {
        data.add_relay_url(dotless(relay.clone()));
    }
    tracing::debug!(
        target: "transport",
        peer = %info.endpoint_id.fmt_short(),
        relays = ?data.relay_urls().map(ToString::to_string).collect::<Vec<_>>(),
        "relay: a lookup's answer, its relays read dotless"
    );
    Item::new(
        EndpointInfo::from_parts(info.endpoint_id, data),
        item.provenance(),
        item.last_updated(),
    )
}

#[cfg(test)]
#[path = "relay_tests.rs"]
mod tests;
