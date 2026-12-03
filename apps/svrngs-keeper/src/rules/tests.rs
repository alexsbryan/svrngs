//! A program's rules, as text: what is read, what is refused, and what
//! the file holds. No file and no program here.

use super::*;

const WEB: &str = "services:
  web:
    image: docker.io/library/nginx:1@sha256:d12aed7e35981dfe259b60fbfee77d23a19b5898a7a31dca298d18b47b7b5776
    ports: [80:80/tcp]
    mem_limit: 1g
x-svrngs:
  title: Recipes
  about: A page of recipes
  door: { port: 80, protocol: http }
  state: []
";

fn change(first: Option<&str>, cores: Option<&str>, memory: Option<&str>) -> Change {
    Change::parse(first, cores, memory).unwrap()
}

/// Cores are a number above zero in tenths, said back as it was given;
/// zero, a hundredth, a sign or a word is refused with what is taken.
#[test]
fn cores_are_tenths_above_zero() {
    for (text, percent, said) in [
        ("2", 200, "2"),
        ("0.5", 50, "0.5"),
        ("1.5", 150, "1.5"),
        ("2.0", 200, "2"),
        ("16", 1600, "16"),
    ] {
        let cores = Cores::parse(text).unwrap();
        assert_eq!((cores.percent(), cores.to_string().as_str()), (percent, said), "{text}");
        assert_eq!(Cores::parse(said), Ok(cores), "its own words read back");
    }
    for text in [
        "0",
        "0.0",
        "0.25",
        "-1",
        "+1",
        ".5",
        "1.",
        "two",
        "",
        "1e3",
        "99999999999",
        "429496729.5",
    ] {
        let refused = Cores::parse(text).unwrap_err();
        assert_eq!(refused, Refusal::Cores(text.into()));
        assert_eq!(
            refused.to_string(),
            format!("--cores takes a number above 0, such as 2 or 0.5 (tenths at most), or none; not {text}")
        );
    }
}

/// Memory is a size as a card's `mem_limit` is, by the card's own reader,
/// never zero, and said back in the largest unit that divides it.
#[test]
fn memory_is_a_size_as_a_card_writes_one() {
    for (text, bytes, said) in [
        ("2g", 2 << 30, "2g"),
        ("512m", 512 << 20, "512m"),
        ("1024k", 1 << 20, "1m"),
        ("2GB", 2 << 30, "2g"),
        ("1073741824", 1 << 30, "1g"),
        ("1000", 1000, "1000"),
    ] {
        let memory = Memory::parse(text).unwrap();
        assert_eq!((memory.bytes(), memory.to_string().as_str()), (bytes, said), "{text}");
        assert_eq!(Memory::parse(said), Ok(memory), "its own words read back");
    }
    for text in ["0", "0g", "-1g", "half", "", "1.5g", "2t", "18446744073709551615g"] {
        assert_eq!(Memory::parse(text), Err(Refusal::Memory(text.into())), "{text}");
    }
}

/// Each rule set is said in the word `rules` takes for it, which reads
/// back as the same rules; with nothing set, nothing is said.
#[test]
fn rules_typed_are_the_words_the_command_reads_back() {
    assert_eq!(serde_json::to_string(&Rules::default().typed()).unwrap(), "{}");
    let all = Rules::default()
        .changed(&change(Some("off"), Some("0.5"), Some("2g")), "coder", Under::Unit)
        .unwrap();
    let typed = all.typed();
    assert_eq!(
        serde_json::to_value(&typed).unwrap(),
        serde_json::json!({"first": "off", "cores": "0.5", "memory": "2g"})
    );
    let back = Change::parse(typed.first, typed.cores.as_deref(), typed.memory.as_deref()).unwrap();
    assert_eq!(Rules::default().changed(&back, "coder", Under::Unit), Ok(all));
}

/// The file holds only what was set, a word it does not know is refused,
/// and so is a value no rule can hold: none is read as the defaults.
#[test]
fn the_file_holds_only_what_was_set_and_refuses_what_it_does_not_know() {
    assert_eq!(Rules::default().text(), "{}\n");
    assert_eq!(Rules::read("{}"), Ok(Rules::default()));
    let all = Rules::default()
        .changed(&change(Some("off"), Some("0.5"), Some("2g")), "coder", Under::Unit)
        .unwrap();
    assert_eq!(all.text(), "{\"first\":\"off\",\"cores\":0.5,\"memory\":2147483648}\n");
    assert_eq!(Rules::read(&all.text()), Ok(all));
    let whole = Rules {
        cores: Some(Cores::parse("2").unwrap()),
        ..Rules::default()
    };
    assert_eq!(whole.text(), "{\"cores\":2}\n");
    assert_eq!(Rules::read("{\"cores\":2.0}"), Ok(whole));
    for (text, why) in [
        ("{\"gpu\":1}", "unknown field `gpu`"),
        ("{\"cores\":0}", "--cores takes a number above 0"),
        ("{\"cores\":0.25}", "--cores takes a number above 0"),
        ("{\"cores\":\"2\"}", "invalid type"),
        ("{\"memory\":0}", "expected a nonzero u64"),
        ("{\"first\":\"sometimes\"}", "unknown variant `sometimes`"),
        ("", "EOF"),
        ("[]", "it holds [], not rules by name"),
        ("[\"off\",2]", "not rules by name"),
        ("null", "it holds null, not rules by name"),
    ] {
        let refused = Rules::read(text).unwrap_err();
        assert!(refused.contains(why), "{text}: {refused}");
    }
}

/// A change sets what it names and leaves the rest; `none` and `on` put a
/// rule back to its default, so nothing of it stays in the file.
#[test]
fn a_change_sets_what_it_names_and_none_puts_it_back() {
    let set = Rules::default()
        .changed(&change(Some("off"), Some("2"), Some("512m")), "coder", Under::Pod)
        .unwrap();
    let cores_back = set
        .changed(&change(None, Some("none"), None), "coder", Under::Pod)
        .unwrap();
    assert_eq!(cores_back.text(), "{\"first\":\"off\",\"memory\":536870912}\n");
    let back = cores_back
        .changed(&change(Some("on"), None, Some("none")), "coder", Under::Pod)
        .unwrap();
    assert_eq!(back, Rules::default());
    assert!(change(None, None, None).is_empty() && !change(Some("on"), None, None).is_empty());
    assert_eq!(
        Change::parse(Some("maybe"), None, None).unwrap_err().to_string(),
        "--first takes on or off, not maybe"
    );
    assert_eq!(
        Change::parse(None, None, Some("lots")).unwrap_err().to_string(),
        "--memory takes a size above 0, such as 512m or 2g, or none; not lots"
    );
}

/// What a program can be held to follows how it runs: everything under
/// systemd and in a pod on Linux; nothing run directly on a Mac, said with
/// what its person can do; cores and memory, not who is first, in a pod
/// inside Podman's machine. What `can` says of each way is what a change
/// is taken or refused by: for every way and every rule, a change of that
/// rule alone is taken exactly when `can` holds it.
#[test]
fn what_can_be_set_follows_how_the_program_runs() {
    use Rule::*;
    for (runs, can) in [
        (Under::Unit, &[First, Cores, Memory][..]),
        (Under::Pod, &[First, Cores, Memory]),
        (Under::Agent, &[]),
        (Under::MachinePod, &[Cores, Memory]),
    ] {
        assert_eq!(runs.can(), can, "{runs:?}");
        for (rule, one) in [
            (First, change(Some("off"), None, None)),
            (Cores, change(None, Some("2"), None)),
            (Memory, change(None, None, Some("1g"))),
        ] {
            let taken = Rules::default().changed(&one, "coder", runs).is_ok();
            assert_eq!(taken, can.contains(&rule), "{runs:?} {rule:?}");
        }
    }
    assert_eq!(
        serde_json::to_string(Under::MachinePod.can()).unwrap(),
        "[\"cores\",\"memory\"]"
    );
    let every = change(Some("off"), Some("2"), Some("1g"));
    for runs in [Under::Unit, Under::Pod] {
        assert!(Rules::default().changed(&every, "coder", runs).is_ok(), "{runs:?}");
    }
    for one in [
        change(Some("off"), None, None),
        change(Some("on"), None, None),
        change(None, Some("2"), None),
        change(None, None, Some("none")),
    ] {
        let refused = Rules::default().changed(&one, "coder", Under::Agent).unwrap_err();
        assert_eq!(refused, Refusal::MacNative { name: "coder".into() });
    }
    let said = Refusal::MacNative { name: "coder".into() }.to_string();
    assert!(
        said.starts_with("coder is run directly on this Mac, and its rules are not available there")
            && said.contains("Nothing was changed.")
            && said.ends_with("svrngs-keeper stop coder, and svrngs-keeper start coder after."),
        "{said}"
    );
    assert_eq!(
        Rules::default().changed(&change(None, None, None), "coder", Under::Agent),
        Ok(Rules::default()),
        "reading is no change"
    );
    let bounds = change(None, Some("2"), Some("1g"));
    let bounded = Rules::default().changed(&bounds, "recipes", Under::MachinePod).unwrap();
    assert_eq!(bounded.text(), "{\"cores\":2,\"memory\":1073741824}\n");
    for first in ["on", "off"] {
        let refused = bounded
            .changed(&change(Some(first), None, None), "recipes", Under::MachinePod)
            .unwrap_err();
        assert_eq!(refused, Refusal::MacFirst { name: "recipes".into() });
        let said = refused.to_string();
        assert!(
            said.contains("--first is not available") && said.ends_with("--cores and --memory can be set."),
            "{said}"
        );
    }
}

/// A service that asks for more memory than the whole program is given
/// could never have it: refused, with both sizes and the command.
#[test]
fn a_service_that_asks_for_more_than_the_program_may_hold_is_refused() {
    let card = Card::parse(WEB).unwrap();
    let most = |size| Rules {
        memory: Some(Memory::parse(size).unwrap()),
        ..Rules::default()
    };
    assert_eq!(Rules::default().fits("recipes", &card), Ok(()));
    assert_eq!(most("1g").fits("recipes", &card), Ok(()));
    assert_eq!(most("2g").fits("recipes", &card), Ok(()));
    let refused = most("512m").fits("recipes", &card).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "web asks for 1g of memory in its card (mem_limit), and the most memory set for all of recipes is 512m. \
         Nothing was changed or started. Set at least 1g: svrngs-keeper rules recipes --memory 1g"
    );
}
