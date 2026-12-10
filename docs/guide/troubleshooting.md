# When something doesn't work

Find the words svrngs showed you, under where you were when it happened.
Each entry says what it means and what to do. Names in the examples (Sam,
Lab, jellyfin) stand for yours. In a terminal, svrngs puts `svrngs:` in
front of what it refuses.

## Installing, and your home page

- **`svrngs: svrngs runs on Mac and Linux computers, Intel or ARM; this one is … so nothing was installed.`**
  That line is for Mac and Linux. On Windows x64, follow
  [Set up Windows x64](start.md#set-up-windows-x64), or use your group in
  the browser: open its link, type your name, press **Join**.
- **`svrngs: paste the whole line from your group's page, its link included: it says where svrngs comes from.`**
  The line was cut short. Press **Copy** on the page again and paste the
  whole line.
- **`command not found: svrngs`**
  Open a new terminal window, or type the whole path,
  `~/.local/bin/svrngs`.
- **The home page says *"Open svrngs from your computer"*.**
  Open svrngs from your Applications (on Linux, your applications menu),
  or type `svrngs open`; after that, your bookmark works again. To use
  another browser, type `svrngs open --print` and open the address it
  shows in that browser within a minute.
- **On Windows, the home page didn't open.** Find **svrngs** in Start.
  Or run `& "$env:LOCALAPPDATA\svrngs\svrngs.exe" open --print` in
  PowerShell and open the address it prints within a minute.
- **``svrngs: svrngs is not running on this computer: start it with `svrngs`, then run this again``**, or the home page doesn't open at all.
  Type `svrngs`: it starts svrngs and opens your home page. Pasting the
  install line again does too, and keeps svrngs running whenever you log in.
- **`svrngs: The svrngs running here didn't stop when asked, as one older than this one (…) can't: …`**
  An older svrngs kept running through an update. Paste the `kill` line
  it shows, or restart your computer, then run the command again. It
  happens once.
- **`svrngs: The svrngs running here (…) is newer than this command (…)`**
  The terminal found an older `svrngs` file than the one running. Type
  `svrngs update`, then try again.
- **`svrngs: svrngs couldn't start here: …`**
  It shows what stopped svrngs and the last lines of its log. Once you've
  dealt with that, type `svrngs` again, or paste the install line again.
- **`svrngs: svrngs can't read or write its token, …`**
  Delete that file, then type `svrngs restart`, which makes a new one.

## Joining a group

- ***"Open this page from your group’s link."***, in red, on
  `group.svrnme.sh`, on a phone.
  You opened the page without a link. To join a group, open the link you
  were sent. On a computer, the same page offers the line that installs
  svrngs, so you can make a group of your own.
- ***"This link lets nobody in. Ask for a new one."*** (phone), or
  *"This link lets nobody new in: ask whoever sent it for a new one."*
  (home page or terminal).
  The link is more than a day old, or a newer link replaced it. Ask for a
  new one.
- ***"The computer that sent this link did not answer, so it may be off. Try again later."***
  (phone), *"This computer is online, but the computer that sent this link
  did not answer. It may be off: try again later."* (home page), or
  `svrngs: this computer is online, but the computer that sent this link
  did not answer; …`.
  The computer that made the link did not answer. Ask its owner to check
  it is on and awake, then try again.
- ***"This computer isn’t online yet, so it couldn’t reach the computer that sent this link. …"***
  (home page), or `svrngs: this computer isn't online yet, …`.
  Your computer waited 10 seconds and still had no connection to the
  server it finds other computers through, so the link's computer had no
  way to answer. Check your internet connection (a phone's hotspot can be
  slow to start), then try again.
- ***"Someone in Lab already goes by Bo. …"***
  Someone in the group has that name. If it's you, on your computer press
  **Add your phone or another computer** and open that link here.
  Otherwise, join under another name.
- ***"You’re no longer in Lab on this computer, and you can’t join it again from here yet."***
  You left Lab from this computer, which can't rejoin yet. Join from your
  phone or another computer, with a new link.
- ***"Pier was made by an older svrngs, so nothing in it changes now. To carry on, make it again and invite people by link."***
  The group was made by an older svrngs. It stays on your computer as it
  was, but nothing in it changes and nobody joins it. To carry on, make a
  new group and send everyone its link.
- **`svrngs: svrngs is in /Users/<you>/.local/bin, and did not join the group: it said why above.`**
  svrngs installed, but the join was refused. The line above it says why;
  find it in this section.

## Opening something lent

- ***"☾ Sam’s window is dark"***
  Sam's computer did not answer, so it may be off. It opens again once
  that computer answers; press **Try again** then. On a phone you may see
  *"The computer lending this did not answer, so it may be off. Try again
  later."* instead.
- ***"The computer lending this did not answer, so it may be off. What you
  sent may have gone through, so check before you send it again."***
  You saved or sent something and the answer never came back. The app may
  have it already, so look in the app first, and send it again only if it
  is not there.
- ***"Sam's computer did not answer, so what they lend is not listed."***
  The same, seen from your home page or the group's page. Reload when
  Sam's computer is on.
- ***"Sam’s jellyfin is not answering now: try again later"***
  Sam's computer is on, but Jellyfin isn't running there. Ask Sam to start
  it.
- ***"jellyfin is lent to 2 people at once, and 2 are using it now: try again when one stops."***
  Sam chose how many people may use it at once. Try again in a while, or
  ask Sam to let more in; [Lend](lend.md) shows how.
- ***"llama-server is lent without /slots"*** (or another path).
  The lender keeps that part back on purpose, so one person can't see or
  change another's use of it. The rest works.
- ***"This browser hasn’t joined your group yet, so it can’t open this."***
  You opened a bookmark in a browser that never joined. Open your group's
  link from the chat in this browser first, then the bookmark.
- ***"Sam’s computer runs an older svrngs, so this page cannot show what Lab lends."***
  Ask Sam to paste the install line again; it updates in place.
- ***"You are no longer in this group, so nothing of it is open to you."***
  You were removed from the group, or left it.

## On a phone

- ***"You have Lab … open in another tab"***
  One tab at a time reaches a group. Press **Open it here**, or close the
  other tab.
- ***"Sam’s computer did not answer, so it may be off."*** and
  ***"This page keeps asking."***, when the group's page opens.
  No computer in the group answered. A phone needs at least one of them
  on; the page opens by itself once one answers.
- ***"This could not be opened. Open it again from your group’s page."***
  Open the group's page, from your Home Screen or the chat link, and tap
  the thing again.
- ***"This browser could not open the page."***
  Reload the page. If it keeps saying so, check that a computer in the
  group is on.
- **The group's page has forgotten you**, on an iPhone, and asks your name
  again. Safari can forget a site. Join again from a page added to the
  Home Screen, as [Start](start.md) shows; you may need a new link.

## Lending

- **``svrngs: say which program is on port 8080: `svrngs share 8080 --program <name>`, its own name if it is one svrngs knows: …``**
  svrngs can't tell what runs there by its number. Type the line again
  with `--program` and its name, such as `--program llama-server`.
- **`svrngs: nothing answers on port 8096 on this computer: start it, then share it`**,
  or *"Nothing answers at http://localhost:8096 now: start it, then lend
  it."* on the home page. Start the program, then lend it again.
- **`svrngs: beszel.orb.local looks like a container on this Mac. svrngs lends what this computer serves on itself: …`**
  Give the container a port here when you start it, such as
  `-p 127.0.0.1:8090:8090`, then type `svrngs share 8090`.
- **`svrngs: 192.168.1.20 is another computer. Install svrngs there and lend it from that one.`**
  On that computer, type `svrngs share` with the program's port.
- **The terminal waits after `svrngs share`**, its last line asking about a
  password. Press Enter if the program takes none.
- ***"No other apps found. Start one, then look again."***
  Start the program you want to lend, then press **Lend an app** again.
- ***"You already lend something called jellyfin: give it another name."***
  Use `--name` with `svrngs share`, or stop lending the other one first.
- ***"Give it a name and say which program it is first: svrngs does not know what runs there."***
  On the home page, fill in **Its name:** and **Which program:**, one word
  each, such as `coder` and `llama-server`.
- **`svrngs: you lend nothing called films from this computer; you lend …`**
  after `svrngs unshare`. Use one of the names it lists.
- ***"films already signs people in with svrngs: make a new secret with `svrngs share <port> --sign-in-with-svrngs`."***
  The secret is shown only once. Run that command for a new one, and put
  it in the app's settings.

## Keep it running

- **"Port 8101 is in use by llama-server, the copy you started: stop it, then press Start."**
  Quit that copy yourself, then press **Start** again. svrngs hasn't stopped anything.
- **"Not shared; svrngs couldn't verify coder is answering."**
  It didn't answer on its port. Check the port, then the command, folder
  and paths you gave it: it runs without your terminal's settings. To stop it,
  choose **Stop coder** under **What you lend** on your home page.
  This leaves its setup in place.
- **"Running here; not shared."**
  svrngs runs it, but the lend couldn't be saved. Fix the reason shown and
  lend it again; don't start a second copy.
- **It runs after sign-in, but friends can't open it before then.**
  That's expected on a Mac. On Linux, keep it again and choose to start it
  when the computer starts, before you log in
  ([Keep it running](lend.md#keep-it-running)). A disk that stays locked
  until someone signs in still keeps it waiting.
- **An app is still running after uninstall.**
  Uninstalling svrngs doesn't stop your apps or remove their setup or files.
  Before uninstalling, choose **Stop** on your home page for any app you
  want to stop. If you've already uninstalled, reinstall svrngs to manage
  them again. Native apps may still start; managed Linux containers need
  svrngs installed to start and stop.

## Programs on your computer

- **A program gets a page saying *"Open svrngs from your computer"***, or
  a 401, at a friend's lend's address. Press **Address** beside the lend on
  your home page, then **Connect**: while Connect is on, a program of yours reaches it there
  with any text as its key. [Models](models.md) has examples.
- ***"Connect lets in programs of your own account on this computer, and …"***
  Connect is on, and the request came from a program another account runs,
  or from one svrngs couldn't tell. Run the program as yourself.
- **`{"error":"this page answers only itself"}`**
  The program was given your home page's address. Give it the address
  **Connect** copies instead.
- **A program says *"no such host"***, or that it can't find the address.
  It was given an address ending in `.localhost`, which is for a browser.
  Press **Connect** again and give it the one that copies, which starts
  `http://127.0.0.1:`. A program in a container also has to share this
  computer's network to reach `127.0.0.1` here.
- ***"this answers programs on this computer at http://127.0.0.1:…/ itself, never a page in a browser or a name"***
  The address was opened in a browser, or reached by another name such
  as `localhost`. Give the program the address exactly as copied; open
  the app in a browser from its name on your group's page.
- **The pantry, or another example you run with `node`, stops with an
  error from Node itself.** The examples need Node 24 or later.
  Run `node --version`, and if it's older, get Node from
  [nodejs.org](https://nodejs.org) ([Examples](examples.md#3-run-one)).

## Removing someone, and leaving

- ***"You asked Sam to remove Dee from House. Dee stays in it until Sam does."***
  Not an error: only the person who decides removes, and they've been
  asked. [People](people.md#remove-someone).
- ***"If you leave without handing it on, nobody keeps the order of removals until the others agree on who does."***
  You decide who is removed. Hand that on first if you want someone to
  decide straight away: `svrngs handover <name> --group House`.
  [People](people.md).
- ***"Nobody handed you who is removed from House, so there is nothing to accept."***
  The hand-on was taken back, or someone else accepted it first. Your home
  page shows who decides now.
- ***"svrngs cannot tell which person called sam in House you mean, so nothing changed."***
  Two people share the name. Add one of the `--joined …` choices it lists
  to the command, quotes included.
- **`svrngs: more than one group here is called Trip; say which by the start of its id: …`**
  Use the first 8 letters of the id it lists in place of the name.
- **``svrngs: svrngs is not running on this computer: start it with `svrngs`, then run this again``**,
  after `remove`, `handover` or `leave`. These ask the svrngs running on
  your computer. Open svrngs from your Applications, then run it again.

## TV and the room

- ***"Closed for now: this computer is on another WiFi than the one where you turned it on."***
  It opens again when your computer is back on that WiFi.
- ***"Closed for now: … another program on this computer holds the port it needs."***
  Stop that program and it opens again.
- **The address is open, but a TV or phone on your WiFi can't reach it.**
  This computer's firewall may be stopping it. svrngs never changes a
  firewall: allow the port after the colon, for your WiFi, in its settings.
- **`svrngs: nobody in your groups lends jellyfin to this computer now`**
  after `svrngs room`. Check the name your home page shows; its lender may
  have stopped lending it.

## Games

- ***"Closed for now: another program on this computer holds 127.0.0.1:34197. Stop that program, and it opens again."***
  After you press **Connect**, something on your own computer already uses
  that port, often your own copy of the game's server. Stop it.
- ***"This computer can’t keep apps yet."***, on Give's page.
  Keeping a game needs Podman, and **Allow your groups to run apps on this computer** switched on
  on your home page. The page links **Get Podman**. [Games](games.md).
- ***"To keep Factorio on this computer, turn on Rosetta in Podman Desktop’s settings, then start Podman again."***
  On a Mac with Apple silicon, do what it says.
- ***"The shelf can’t be read just now: bring Give to your group again."***
  Bring **give** to the group again from your home page.
- ***"This copy didn’t start. Try the copy from …?"***
  The newest copy didn't come up. Try the one before it.
- **`svrngs: a port is lent as UDP or as TCP: give one of --udp and --tcp`**
  Use one of them, not both.
