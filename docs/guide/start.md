# Start: make a group, invite friends, join

This page takes you from nothing to a group with your friends in it, on
computers and phones, and to opening the first thing someone lends. It
takes a few minutes. [How it works](how-it-works.md) explains the ideas.

![Sam pastes one line, makes Lab and puts its link in the chat; Bo joins on a computer with one line and Ana on a phone with a name and Join. Sam’s and Bo’s computers keep Lab; Ana’s phone opens it.](../diagrams/guide/start.svg)

## Start a group on your computer

On a Mac or Linux computer, open Terminal
(on a Mac: Applications, then Utilities), paste this line, and press Enter:

```
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- 'https://group.svrnme.sh/'
```

The same line is on `https://group.svrnme.sh/`, with a **Copy** button.
The first script comes from `group.svrnme.sh` over HTTPS. It checks the
publisher's signature on a manifest covering the release installer and the
archive containing svrngs and Keeper. The invite does not choose either of
them. To verify the installer before running any downloaded script, see
[Signed releases](../../RELEASES.md#signed-releases).
That page also says, in red, *"Open this page from your group’s link."*:
that's for phones. On a computer, the line is all you need.

Within a few seconds it says something like this (your name, chip and
number differ):

```
Installed svrngs in /Users/sam/.local/bin.
Added /Users/sam/.local/bin to where your terminal looks for programs, in /Users/sam/.zshrc. Open a new terminal window, and svrngs runs there by name.
svrngs runs now, and whenever you log in (/Users/sam/Library/LaunchAgents/sh.svrnme.svrngs.plist).
Your home page, the same address each time svrngs starts: http://svrngs.localhost:63742/ Your home page is open in your browser.
To open it again, open svrngs from your Applications.
```

Your browser opens your **home page**. Bookmark it: the address stays the
same each time svrngs starts. With no group yet, it offers **Join a group**
and **Make a group**.

The line asks no password and changes none of your computer's settings.
Everything stays in your own folder: the program in `~/.local/bin`, its
data in `~/.svrngs`, each group's folder in `~/svrngs`.

In this guide, `svrngs` in a command means `~/.local/bin/svrngs`. In a new
terminal window the short name works; if it says *command not found*,
type the long one.

### Try svrngs on Windows x64

You can make or join a group, keep its files on your PC, and use or share
apps with the native Windows preview.

1. Sign in to GitHub and open the latest successful
   [Windows build](https://github.com/alexsbryan/svrngs/actions/workflows/windows-probe.yml).
   Under **Artifacts**, download **svrngs-windows-x64-preview** and extract
   the ZIP to a folder you keep. This is an unsigned test build. If Windows
   blocks it, leave that protection on and [build from source](../../CONTRIBUTING.md#windows-x64)
   or join in your browser.
2. Open the extracted folder in File Explorer. Type `powershell` in the
   address bar and press Enter. In PowerShell, type `.\svrngs.exe open` and
   press Enter. Your home page opens in your default browser. Choose
   **Make a group** or **Join a group**.
3. Keep the extracted folder so you can run the same command again. svrngs
   stays on when you close PowerShell, but you need to open it again after
   you sign out or restart Windows.

The preview uses your Windows account, needs no administrator access, and
keeps its data in `%USERPROFILE%\.svrngs` and your group folders in
`%USERPROFILE%\svrngs`. **Folder location** shows the actual path for each
group. To stop svrngs, run `.\svrngs.exe stop` from the same folder.

## Make a group

On your home page, choose **Make a group**. Type a name in *A name for the
group* (`Lab`) and your own in *Your name in it* (`Sam`), then press
**Make a group**. When the page says *"You made Lab"*, open **All your groups**
and choose **Lab**. Under **Shared files**, open Lab's folder in Finder (or
your file manager); **Folder location** says where it is.

Under Lab you see who is in it (press a person's box for what they share), **Shared apps** (empty for now), and
**Add an app**: press it for Money, Events and House rules, which come
with svrngs. [Apps](apps.md) says what each does.

## Invite people

Press **Invite people**. The page shows a link with **Copy the link**, a
short address with **Copy the address**, and a QR code. Paste the link in
your chat, read the address out, or have people point their phone's camera
at the code.

- The invitation works for a day, while your computer is on. Keep it on
  and awake until everyone's in.
- Several people can join by the same invitation. **Close joining** stops
  it letting anyone new in; everyone already in stays.
- To add your own phone or second computer, press **Add your phone or
  another computer** instead. That link joins as you, so send it to nobody
  else, and it ends the invitation, so while people are joining it asks
  you to press it twice. See [People](people.md).

## Join on a computer

Bo opens Sam's link in a browser on a Mac. The page says *"On this
computer, paste this line in a terminal: it gets svrngs, joins you, and
opens your home page, with the group’s folder on your disk."*, with the
line and **Copy**. Bo copies it, pastes it into Terminal, and presses
Enter. Among the lines it prints:

```
You're in Lab, as Bo.
Lab's folder is /Users/bo/svrngs/Lab: what anyone in Lab puts there reaches this computer, and what you put there reaches theirs.
```

Then Bo's home page opens, with Lab on it. svrngs names you by the name
your computer knows you by. To choose another, add `--as` and your name to
the end of the line, after the link: `... '<the link>' --as 'Bo'`.

On Windows, choose **Copy** on the invitation page. Open your native svrngs
home page and follow [Already have svrngs?](#already-have-svrngs-join-from-your-home-page).
This works for invitations from chat and for a short address someone reads
to you. Give your name on your svrngs home page.

The invitation page's own name box and **Join** join in the browser.
Use that option if you want to open the group's apps without setting up
the computer. It won't put the group's shared files on your disk.

### Already have svrngs? Join from your home page

No terminal needed. On your home page, choose **Join a group**, then
paste the link in *The link someone sent you*. The button then says
**Join Lab**. Type your name in *Your name in it*, and it says **Join Lab
as Bo**. Press it. The page says *"You’re in Lab, as Bo."* Open
**All your groups** and choose **Lab** to see what your friends share.

## Join on a phone

Ana opens Sam's link on a phone. The page asks *"What’s your name?
Everyone in Lab sees it."* Ana types `Ana` and taps **Join**. In a few
seconds it says *"You’re in Lab, as Ana"*, and lists what the group lends.
Nothing is installed on the phone.

Someone's computer in Lab has to be on for the phone to reach the group.

### On an iPhone: add it to the Home Screen first

On an iPhone, the page says *"To keep Lab on this phone, add this page to
your Home Screen first, and join from there."* Do that before you type
your name:

1. In Safari, with the link open, tap Share, then Add to Home Screen.
2. Open the new icon from your Home Screen.
3. Type your name there and tap **Join**.

Safari can forget a site, and you with it. A Home Screen app keeps its own
storage, apart from Safari's, so if you join in Safari and add it to the
Home Screen afterwards, the Home Screen one joins again, as someone new.

## Open what someone lends

**On a computer:** on your home page, under Lab, find the row **Sam’s
jellyfin** and press it. It opens in a tab of its own. The *Now* column
says *on*, or *full* when as many people are using it as Sam allows.

**On a phone:** on the group's page, tap **Sam’s jellyfin**. It opens in
the same tab.

Some apps ask each person to sign in once, with an account their lender
makes them (Jellyfin does). Others let you straight in. If nothing is
listed, nobody lends anything yet; [Lend](lend.md) shows how.

## Keep it: bookmark what you use

Everything your group lends has an address that doesn't change.

- **On a computer:** at the foot of the group's section on your home page,
  each lend shows its address, a long name ending in
  `.localhost:63742`, with *Bookmark this.* beside it. Bookmark that
  address, and it opens there next time, through your home page.
- **On a phone:** keep the group's page on your Home Screen. To open one
  thing by name, add `#open=` and its name to the group's page:
  `https://group.svrnme.sh/#open=jellyfin@Sam` opens Sam's jellyfin.

## Update svrngs

Open your home page. When a new release is ready, press **Update and
restart**. Wait for the page to come back. Your group, files and bookmarks
stay where they were. If the update doesn't finish, read the reason and
press **Try again** when you're ready. If a package manager installed
svrngs, update it through that package manager instead.

To update the Windows preview, stop svrngs, replace `svrngs.exe` with the
new preview, and run `.\svrngs.exe open` again from the same folder.

## Uninstall

To remove svrngs and keep your data in `~/.svrngs`, run:

```sh
curl -fsSL https://group.svrnme.sh/install.sh | sh -s -- --uninstall
```

On Windows, stop svrngs and remove the extracted program folder. Your
data and shared files are in the separate folders described above.

## Next

- [Lend something of yours](lend.md): Jellyfin, Navidrome, Immich, anything on a port.
- [Lend or use an AI model](models.md): llama-server, and the address for a program.
- [Play a game together](games.md): Minecraft, Factorio.
- [Use the apps that come with svrngs](apps.md): Money, Events, House rules.
- [Add your phone, have a guest, remove someone, leave](people.md).
- [When something doesn't work](troubleshooting.md).
