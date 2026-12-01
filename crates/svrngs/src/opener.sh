# The opener in a person's Applications on macOS, after the line that names
# `run`, `dir`, `entry` and `label` (login.rs `keep` writes both): it opens
# the home page by `svrngs open`. Where the program is gone, as after a
# package manager removed svrngs, which takes nothing from the person's
# home, it says so and offers to remove what svrngs left there: this app,
# and the entry that starts svrngs at login. The person decides; a No, or
# a dialog closed, removes nothing.
[ ! -x "$run" ] || SVRNGS_DIR="$dir" exec "$run" open
asked='display dialog "svrngs is not on this Mac any more, so there is nothing to open. Remove what it left here: svrngs in your Applications, and what starts it when you log in? Your groups and your key stay." buttons {"Leave it", "Remove"} default button "Leave it"'
case "$(osascript -e "$asked")" in *Remove) ;; *) exit 0 ;; esac
launchctl bootout "gui/$(id -u)/$label" 2>/dev/null
rm -rf "$entry" "${0%/Contents/MacOS/svrngs}"
