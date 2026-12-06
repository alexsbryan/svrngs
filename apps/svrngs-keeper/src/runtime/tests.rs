//! What the runtime tells Podman before it copies or restores anything,
//! read from a stand-in that records each call and answers as Podman does:
//! no Podman is run.

use std::ffi::OsString;
use std::sync::{Arc, mpsc};

use super::rootless;
use crate::podman::{Podman, Runs};

/// What the runtime asks first: whether Podman runs rootless.
const ROOTLESS: &str = "info --format {{.Host.ServiceIsRemote}} {{.Host.Security.Rootless}}";

/// Podman as root, here or in its machine on a Mac, is refused: it is asked
/// whether it runs rootless, and is told nothing more, and the refusal says
/// how to make it so. Planted, watched failing: `rootless` taking
/// "false false" as `unshare`.
#[test]
fn podman_as_root_is_refused() {
    #[derive(Debug)]
    struct Root(mpsc::Sender<String>, &'static str);
    impl Runs for Root {
        fn run(&self, args: &[&str], _: &[(OsString, OsString)]) -> Result<(i32, String, String), String> {
            self.0.send(args.join(" ")).map_err(|e| e.to_string())?;
            Ok((0, format!("{}\n", self.1), String::new()))
        }
    }
    for (info, words) in [
        ("false false", "Run it as your own user, not as root or with sudo."),
        ("true false", "podman machine set --rootful=false"),
    ] {
        let (calls, called) = mpsc::channel();
        let podman = Podman::by(Arc::new(Root(calls, info)));
        let refused = rootless(&podman).unwrap_err();
        assert!(refused.to_string().contains(words), "{info}: {refused}");
        assert_eq!(called.try_iter().collect::<Vec<_>>(), [ROOTLESS], "{info}");
    }
}
