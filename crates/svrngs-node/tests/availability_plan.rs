// SPDX-License-Identifier: AGPL-3.0-or-later
use serde_json::Value;
use svrngs_node::{
    job::Keep,
    lend::{LendName, Raw},
    plan::*,
    share::Pid,
};

fn facts() -> (Nature, Terms) {
    (
        Nature {
            name: LendName::parse("Coder").unwrap(),
            port: 8101_u16.try_into().unwrap(),
            raw: None,
            runs: Runs::ByHand,
            pid: Some(Pid {
                pid: 41,
                start: 197,
            }),
            binding: "observed".into(),
        },
        Terms {
            groups: [("house-id".into(), "House".into())].into(),
            limit: Some(2_u16.try_into().unwrap()),
            availability: Availability::Keep,
        },
    )
}

fn fold(events: &[Event], state: State) -> State {
    events.iter().cloned().fold(state, step)
}

fn observation(nature: Nature, terms: Terms, app: Return, door: Return) -> [Event; 4] {
    [
        Event::Nature(nature),
        Event::Starts { app, door },
        Event::Terms(terms),
        Event::Revision(13),
    ]
}

#[test]
fn p1_every_prefix_replays_and_material_changes_invalidate_the_token() {
    let (nature, terms) = facts();
    let events = observation(
        nature.clone(),
        terms.clone(),
        Return::SignIn,
        Return::SignIn,
    );
    let whole = fold(&events, State::default());
    let shown = plan(&whole).unwrap();
    for split in 0..=events.len() {
        let prefix = fold(&events[..split], State::default());
        assert_eq!(plan(&prefix).is_some(), split >= 4);
        let resumed = fold(&events[split..], prefix);
        assert_eq!(resumed, whole);
        assert_eq!(plan(&resumed).unwrap(), shown);
    }

    let mut changed = vec![
        ("revision", Event::Revision(14)),
        (
            "return",
            Event::Starts {
                app: Return::SignIn,
                door: Return::Unknown,
            },
        ),
    ];
    for (label, changed_nature) in [
        (
            "pid start",
            Nature {
                pid: Some(Pid {
                    pid: 41,
                    start: 198,
                }),
                ..nature.clone()
            },
        ),
        (
            "deployment",
            Nature {
                runs: Runs::Transient,
                ..nature.clone()
            },
        ),
        (
            "target",
            Nature {
                port: 8102_u16.try_into().unwrap(),
                ..nature.clone()
            },
        ),
        (
            "binding",
            Nature {
                binding: "new-socket".into(),
                ..nature.clone()
            },
        ),
    ] {
        changed.push((label, Event::Nature(changed_nature)));
    }
    changed.extend([
        (
            "audience id",
            Event::Terms(Terms {
                groups: [("different-id".into(), "House".into())].into(),
                ..terms.clone()
            }),
        ),
        (
            "limit",
            Event::Terms(Terms {
                limit: None,
                ..terms.clone()
            }),
        ),
        (
            "choice",
            Event::Terms(Terms {
                availability: Availability::ThisRun,
                ..terms.clone()
            }),
        ),
    ]);
    for (label, event) in changed {
        let current = step(whole.clone(), event);
        assert_ne!(plan(&current).unwrap().token, shown.token, "{label}");
    }
    let service = |files: &str| {
        Event::Nature(Nature {
            runs: Runs::OwnService(Keep {
                unit: "coder.service".into(),
                files: files.into(),
            }),
            ..nature.clone()
        })
    };
    let before = step(whole.clone(), service("v1"));
    let after = step(whole.clone(), service("v2"));
    assert_ne!(plan(&before).unwrap().token, plan(&after).unwrap().token);

    let peers = [
        ("house-id".into(), "House".into()),
        ("studio-id".into(), "Studio".into()),
    ];
    let select = |groups| {
        step(
            whole.clone(),
            Event::Terms(Terms {
                groups,
                ..terms.clone()
            }),
        )
    };
    let first = select(peers.iter().cloned().collect());
    let second = select(peers.into_iter().rev().collect());
    assert_eq!(plan(&first), plan(&second));
    // No group is `share`'s with no `--group`: drawn, and said as open to
    // nobody yet, with how to open it, never as open to anyone.
    let none = select(Default::default());
    let promise = plan(&none).unwrap().words().promise;
    assert!(
        promise.starts_with("Nobody can open it yet. To open it to one of your groups"),
        "{promise}"
    );
}

/// Every deployment, return and availability drawn as cases.json writes
/// it: a program started by hand, or another account's, whose lender keeps
/// sharing it, followed through its restarts and said so (`Plan::follows`).
/// Planted, watched failing: `Plan::follows` leaving out another account's
/// (its review "Share this run").
#[test]
fn p2_host_product_matches_the_written_plans_and_words() {
    use Return::*;
    let (base, terms) = facts();
    let cases: Value = serde_json::from_str(include_str!("../src/plan/cases.json")).unwrap();
    let returns = [SignIn, ThisRun, Unknown];
    let runs = [
        Runs::ByHand,
        Runs::Kept(Keep {
            unit: "coder".into(),
            files: "v1".into(),
        }),
        Runs::OwnService(Keep {
            unit: "coder.service".into(),
            files: "v1".into(),
        }),
        Runs::OtherAccount("other".into()),
        Runs::Transient,
    ];
    let mut checked = 0;
    {
        for raw in [None, Some(Raw::Tcp), Some(Raw::Udp)] {
            for (kind, runs) in runs.iter().enumerate() {
                for (a, &app) in returns.iter().enumerate() {
                    for (d, &door) in returns.iter().enumerate() {
                        for availability in [Availability::Keep, Availability::ThisRun] {
                            let nature = Nature {
                                raw,
                                runs: runs.clone(),
                                ..base.clone()
                            };
                            let terms = Terms {
                                availability,
                                ..terms.clone()
                            };
                            let state =
                                fold(&observation(nature, terms, app, door), State::default());
                            let plan = plan(&state).unwrap();
                            let deployment = cases["deployments"][kind].as_str().unwrap();
                            let point = cases["returns"][a][d].as_str().unwrap();
                            let (method, arrival, why) =
                                match (availability, raw, deployment, point) {
                                    (Availability::ThisRun, _, _, _) => ("run", "run", None),
                                    (_, Some(Raw::Udp), _, _) => ("run", "run", Some("udp")),
                                    (_, _, "reuse", "login") => ("reuse", point, None),
                                    (_, _, "reuse", reason) => (
                                        "run",
                                        "run",
                                        Some(if reason == "run" {
                                            if a >= d {
                                                "app"
                                            } else {
                                                "door"
                                            }
                                        } else {
                                            reason
                                        }),
                                    ),
                                    (_, _, reason @ ("by-hand" | "account"), _) => {
                                        ("follow", "run", Some(reason))
                                    }
                                    (_, _, reason, _) => ("run", "run", Some(reason)),
                                };
                            let context = (raw, kind, app, door, availability);
                            assert_eq!(
                                plan.when,
                                match arrival {
                                    "login" => SignIn,
                                    "run" => ThisRun,
                                    _ => unreachable!(),
                                },
                                "{context:?}"
                            );
                            let words = plan.words();
                            assert_eq!(words.promise, cases["promise"][arrival], "{context:?}");
                            let service = match runs {
                                Runs::OwnService(_) => "coder.service",
                                _ => "coder",
                            };
                            let impact = cases["impact"][method]
                                .as_str()
                                .unwrap()
                                .replace("{service}", service);
                            assert_eq!(words.impact, impact, "{context:?}");
                            assert_eq!(words.button, cases["button"][method], "{context:?}");
                            assert_eq!(words.reason, why.map(|key| format!("svrngs can’t verify that sharing will come back by itself with this setup: {}.", cases["reason"][key].as_str().unwrap())), "{context:?}");
                            match (method, &plan.method) {
                                ("reuse", Method::Reuse(_)) => (),
                                ("run" | "follow", Method::ThisRun) => {
                                    assert_eq!(plan.follows(), method == "follow", "{context:?}")
                                }
                                _ => panic!("wrong method: {context:?}"),
                            }
                            assert_eq!(plan.if_rev, 13);
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 270);
    println!("P2: {checked} combinations of deployment, return and availability");
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the local job's own listener, not a share dial"
)]
fn w2_failed_publication_leaves_the_listener_running_and_review_reuses_it() {
    use svrngs_node::lend::{self, Audience, Credentials, Lend};
    let dir = tempfile::tempdir().unwrap();
    let (mut nature, mut terms) = facts();
    terms.groups.insert("trip-id".into(), "Trip".into());
    let selected = Audience::Selected(vec!["trip-id".into(), "house-id".into()]);
    let observe = |nature: Nature| {
        let rev = lend::revision(dir.path(), &nature.name).unwrap();
        let mut observed = observation(nature, terms.clone(), Return::SignIn, Return::SignIn);
        observed[3] = Event::Revision(rev);
        fold(&observed, State::default())
    };
    // Stand in for an already-running service with a scratch listener.
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    nature.port = addr.port().try_into().unwrap();
    let mut template = Lend::carried("coder", "house").unwrap();
    template.terms.audience = selected.clone();
    let keep = Keep {
        unit: "coder.service".into(),
        files: "verified".into(),
    };
    nature.runs = Runs::Kept(keep.clone());
    let before = observe(nature.clone());
    let first = plan(&before).unwrap();
    assert!(matches!(first.method, Method::Reuse(_)));
    assert!(
        !dir.path().join("locks").exists(),
        "preview creates no files"
    );
    let approved = eudoxia_community::binding::Approved {
        at: addr.ip(),
        boot: Some(9),
        sockets: [23].into(),
        cgroups: [42].into(),
        processes: [].into(),
        held: false,
    };
    let granted = (approved.clone(), Some(keep.clone()));

    // Obstruct the declaration writer, after the revision can be reserved.
    let partial = lend::lends_dir(dir.path()).join(format!(".{}.json.partial", nature.name));
    std::fs::create_dir_all(&partial).unwrap();
    let execute = |token: &str, template: Lend| {
        run::confirm(token, &observe(nature.clone()), |ready| {
            run::publish(
                dir.path(),
                ready,
                template,
                granted.clone(),
                (Credentials::Keep, false),
            )
        })
    };
    let Some(result) = execute(&first.token, template.clone()) else {
        panic!("initial confirmation did not finish");
    };
    assert!(lend::read(dir.path(), &nature.name).unwrap().is_none());
    assert!(lend::all(dir.path()).unwrap().is_empty());
    let words = first.report_words(&result);
    assert!(
        words.starts_with("Running here; not shared. The share couldn’t be saved:")
            && words.contains(".json.partial"),
        "{words:?}"
    );
    println!("{words}");

    std::fs::remove_dir(&partial).unwrap();
    let reviewed = observe(nature.clone());
    let retry = plan(&reviewed).unwrap();
    assert!(matches!(retry.method, Method::Reuse(_)));
    let Some(result) = execute(&retry.token, template.clone()) else {
        panic!("retry did not finish");
    };
    let words = retry.report_words(&result);
    assert!(words.starts_with("Shared with House, Trip."), "{words:?}");
    println!("{words}");
    assert_eq!(
        lend::revision(dir.path(), &nature.name).unwrap(),
        retry.if_rev + 1
    );
    let saved = lend::read(dir.path(), &nature.name).unwrap().unwrap();
    assert_eq!(saved.port(), Some(nature.port));
    assert_eq!(saved.terms.approved, Some(approved));
    assert_eq!(saved.terms.keep, Some(keep));
    assert_eq!(saved.terms.audience, selected);
    assert_eq!(saved.terms.limit, terms.limit);
    // Reuse the current token, but hand the writer a different audience.
    let current = observe(nature.clone());
    let current = plan(&current).unwrap();
    template.terms.audience = Audience::Selected(vec!["yard-id".into(), "house-id".into()]);
    assert!(matches!(
        execute(&current.token, template),
        Some(Done::NotPublished { .. })
    ));
    assert_eq!(
        lend::revision(dir.path(), &nature.name).unwrap(),
        current.if_rev
    );
    // A completed client connect need not have queued the connection for accept yet on macOS.
    let timeout = std::time::Duration::from_secs(1);
    listener.set_nonblocking(true).unwrap();
    let client = std::net::TcpStream::connect_timeout(&addr, timeout).unwrap();
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((_, peer)) => {
                assert_eq!(peer, client.local_addr().unwrap());
                break;
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::WouldBlock
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            Err(err) => panic!("the original listener did not accept the connection: {err}"),
        }
    }
}

#[test]
fn p3_changed_revision_requests_review_before_publishing() {
    let (nature, terms) = facts();
    let reviewed = observation(nature, terms, Return::SignIn, Return::SignIn);
    let original = fold(&reviewed, State::default());
    let current = step(original.clone(), Event::Revision(14));
    let result = run::confirm(&plan(&original).unwrap().token, &current, |_| {
        panic!("a stale review called an effect owner");
    });
    assert!(
        result.is_none(),
        "a stale confirmation did not request another review"
    );
}
