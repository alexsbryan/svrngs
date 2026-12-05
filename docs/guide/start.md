# Start: make a group, invite friends, join

This page takes you from nothing to a group with your friends in it, on
computers and phones, and to opening the first thing someone lends. It
takes a few minutes. [How it works](how-it-works.md) explains the ideas.

![Sam pastes one line, makes Lab and puts its link in the chat; Bo joins on a computer with one line and Ana on a phone with a name and Join. Sam’s and Bo’s computers keep Lab; Ana’s phone opens it.](../diagrams/guide/start.svg)

## Start a group on your computer

On a Mac or Linux computer, open Terminal (on a Mac: Applications, then
Utilities), paste this line, and press Enter:

```
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- 'https://group.svrnme.sh/'
```

The same line is on `https://group.svrnme.sh/`, with a **Copy** button.
That page also says, in red, *"Open this page from your group’s link."*:
that's for phones. On a computer, the line is all you need. The installer
checks the release's signature before it installs anything; to check the
installer itself first, see [Signed releases](../../RELEASES.md#signed-releases).

Within a few seconds it prints where it put svrngs and your home page's
address, and your browser opens your **home page**. Bookmark it: the
address stays the same each time svrngs starts. With no group yet, it
offers **Join a group** and **Make a group**.

The line asks no password and changes none of your computer's settings.
Everything stays in your own folder: the program in `~/.local/bin`, its
data in `~/.svrngs`, each group's folder in `~/svrngs`. svrngs starts
again whenever you log in.

In this guide, `svrngs` in a command means `~/.local/bin/svrngs`. In a new
terminal window the short name works; if it says *command not found*,
type the long one.

### Set up Windows x64

Windows support is a preview: a Windows PC lends and keeps the group's
record like a Mac or Linux computer. Open `https://group.svrnme.sh/` and choose
**Copy Windows setup command**. Open PowerShell from Start, paste the
command, and press Enter. It checks the download, installs for your
Windows account, and opens your home page. No administrator access is
needed. If Windows blocks the setup, or it isn't offered, you can still
join a friend's invitation in your browser.

svrngs starts when you sign in; find **svrngs** in Start to reopen your
home page. Groups are in `%USERPROFILE%\svrngs` and svrngs keeps its data
in `%USERPROFILE%\.svrngs`.

## Make a group

On your home page, choose **Make a group**. Type a name in *Group name
(can’t be changed later)* (`Lab`) and your own in *Your name in it (can’t
be changed later)* (`Sam`), then press
**Make a group**. When the page says *"You made Lab"*, open **All your groups**
and choose **Lab**.

Under Lab you see who is in it (press a person's box for what they share),
**Shared apps** (empty for now), **Add an app** for the example apps that
come with svrngs ([Apps](apps.md)), and **Shared files**, where
**Folder location** says where Lab's folder is on your disk.

## Invite people

Press **Invite people**. The page shows a link with **Copy the link**, a
short address with **Copy the address**, and a QR code. Paste the link in
your chat, read the address out, or have people point their phone's camera
at the code.

The invitation works for a day, for as many people as join by it, while
your computer is on, so keep it on and awake until everyone's in. For your
own phone or second computer, use **Add your phone or another computer**
instead. [People](people.md#invite-people) has the rest.

## Join on a computer

Bo opens Sam's link in a browser on a Mac. The page shows a line to paste
in a terminal, with **Copy**. Bo pastes it into Terminal and presses
Enter. Among the lines it prints:

```
You're in Lab, as Bo.
Lab's folder is /Users/bo/svrngs/Lab: what anyone in Lab puts there reaches this computer, and what you put there reaches theirs.
```

Then Bo's home page opens, with Lab on it. svrngs names you by the name
your computer knows you by. To choose another, add `--as` and your name to
the end of the line, after the link: `... '<the link>' --as 'Bo'`.

On Windows, open the link and enter your name, then choose **Copy Windows
setup command**, paste it into PowerShell, and press Enter. The command
carries the invitation.

The invitation page's own name box and **Join** join in the browser only:
you can open the group's apps, but the group's shared files don't come to
your disk.

### Already have svrngs? Join from your home page

On your home page, choose **Join a group**, then paste what was shared in
*The link someone sent you*: the full invitation, the short address, or
the browser address the short one opened. Type your name in *Your name in
it*, then press **Join Lab as Bo**. A link to add your own computer
already names you, so it asks no name.

## Join on a phone

Ana opens Sam's link on a phone. The page asks *"What’s your name?
Everyone in Lab sees it."* Ana types `Ana` and taps **Join**. In a few
seconds it says *"You’re in Lab, as Ana"*, and lists what the group lends.
Nothing is installed on the phone. Someone's computer in Lab has to be on
for the phone to reach the group.

### On an iPhone: add it to the Home Screen first

On an iPhone, the page says *"To keep Lab on this phone, add this page to
your Home Screen first, and join from there."* Do that before you type
your name:

1. In Safari, with the link open, tap Share, then Add to Home Screen.
2. Open the new icon from your Home Screen.
3. Type your name there and tap **Join**.

Safari can forget a site, and you with it; a Home Screen app keeps its own
storage. If you join in Safari first and add it to the Home Screen
afterwards, the Home Screen one joins again, as someone new.

## Open what someone lends

**On a computer:** on your home page, under Lab, press the row **Sam’s
jellyfin**. It opens in a tab of its own. The *Now* column says *on*, or
*full* when as many people are using it as Sam allows.

**On a phone:** on the group's page, tap **Sam’s jellyfin**.

Some apps, like Jellyfin, ask each person to sign in once with an account
their lender makes them. Others let you straight in. If nothing is listed,
nobody lends anything yet; [Lend](lend.md) shows how.

## Bookmark what you use

Everything your group lends has an address that doesn't change.

- **On a computer:** press **Address** beside a lend on your home page. It
  shows the lend's address, ending in `.localhost:63742`, with *Bookmark
  this.* beside it.
- **On a phone:** keep the group's page on your Home Screen. To open one
  thing by name, add `#open=` and its name to the group's page:
  `https://group.svrnme.sh/#open=jellyfin@Sam` opens Sam's jellyfin.

## Update svrngs

When a new release is ready, your home page shows **Update and restart**.
Press it and wait for the page to come back; your groups, files and
bookmarks stay. If the update doesn't finish, the page says why, with
**Try again**. If a package manager installed svrngs, update it there
instead.

On Windows, you can also run
`& "$env:LOCALAPPDATA\svrngs\svrngs.exe" update` in PowerShell.

## Uninstall

To remove svrngs and keep your data in `~/.svrngs`, run:

```sh
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- --uninstall
```

On Windows, stop and remove the **svrngs-…** task for your account in Task
Scheduler, remove the svrngs shortcut from the Start menu (`shell:programs`
in File Explorer), and remove `%LOCALAPPDATA%\svrngs`. Your data and
shared files are in the folders named above.

## Next

- [Lend something of yours](lend.md): Jellyfin, Navidrome, Immich, anything on a port.
- [Lend or use an AI model](models.md).
- [Play a game together](games.md).
- [Add your phone, have a guest, remove someone, leave](people.md).
- [When something doesn't work](troubleshooting.md).
