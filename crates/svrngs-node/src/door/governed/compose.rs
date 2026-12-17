// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every approval one exact command needs, composed by eudoxia, not the door (house-lab f6d22d8 clean/src/lib.rs
//! `Route::dispatch`).

use std::collections::BTreeSet;

use eudoxia::{
    atomic, Actor, Asked, AtomicError, AuthorityUse, Condition, DeriveError, Evidence, Id, Ingress,
    Operation, Owner, Principal, Purpose, Resource, Rule, Rules, Subject, Term, Unclassified,
    Value, Verdict,
};

/// Whether eudoxia permits `person` `verb` on `resource` with `args`: every party in `answers` required, each yes
/// approving; unjudged is an error.
pub(crate) fn permits(
    answers: &[(&str, bool)],
    person: &str,
    (resource, verb, args): (&str, &str, &[i64]),
    now: i64,
) -> Result<bool, String> {
    let said = |e: &dyn std::fmt::Debug| format!("eudoxia can't judge it: {e:?}");
    let key: [u8; 32] = hex::decode(person)
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or("a person's key")?;
    let who = Principal::new(key).map_err(|e| said(&e))?;
    let operation = Operation::new(verb).map_err(|e| said(&e))?;
    let resource = Resource::new(resource).map_err(|e| said(&e))?;
    let required = (answers.iter().map(|(o, _)| Owner::new(*o)))
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(|e| said(&e))?;
    let ingress = Ingress::<Unclassified>::profile(
        Actor::Key { key: who },
        Subject::Principal { principal: who },
        AuthorityUse::Personal,
        operation.clone(),
        resource.clone(),
    );
    let bytes = args.iter().flat_map(|x| x.to_be_bytes()).collect();
    let id = |s: &str| Id::new(s).map_err(|e| said(&e));
    let effect = ingress
        .effect::<()>(id("command")?, bytes)
        .map_err(|e| said(&e))?;
    let approved = answers.iter().filter(|(_, yes)| *yes);
    let approved = approved.map(|(o, _)| o.to_string()).collect();
    let fact = id("approved")?;
    let asked = Asked {
        at: now,
        operation: operation.clone(),
        resource,
        facts: [(fact.clone(), Value::Texts(approved))].into(),
    };
    let rule = Rule {
        id: fact.clone(),
        operations: [operation].into(),
        verdict: Verdict::Permit,
        condition: Condition::In(Term::Owner, Term::Fact(fact)),
    };
    let rules = Rules::new(vec![rule]).map_err(|e| said(&e))?;
    let (basis, _) = rules
        .basis(id("share")?, &effect, required, &asked)
        .map_err(|e| said(&e))?;
    let checked = atomic(
        basis,
        ingress,
        Purpose::Live,
        &args,
        effect,
        &Evidence::default(),
        |_, _, _| (),
    );
    match checked {
        Ok(()) => Ok(true),
        Err(AtomicError::Derive(DeriveError::Judgment(_))) => Ok(false),
        Err(e) => Err(said(&e)),
    }
}
