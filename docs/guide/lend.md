# Lend something you run

Anything running on your computer at an address like `http://localhost:8096` can be lent to your group. Your friends open it in their browser, as themselves, through your computer. Anyone outside your groups gets nothing, and you open no port on your router.

![Sam lends Jellyfin once; Bo and Ana open Sam’s jellyfin as themselves, Sam’s computer checks each ask and keeps the app’s password, someone not in the group gets nothing, and no port is opened on Sam’s router.](../diagrams/guide/lend.svg)

In the commands below, `svrngs` means `~/.local/bin/svrngs` if your terminal doesn't find it.

## Lend it from your home page

1. Start the program as you always do. Say Sam starts Jellyfin.
2. Choose **Share** on your home page, or **Share an app** on **This computer**. Paste `http://localhost:8096` to select Jellyfin. Sharing opens the whole app, even if you paste a link to a particular movie.
3. Without an address, press **Find apps here**. Search by program, folder, process ID or a port like `:8096`. If you see several copies of Node, open **node** and pick the port beside your project folder. You can also start the app and press **Look again**. **New** marks ports absent from the previous list.
4. Check what the app needs, such as accounts for each person. Choose the groups who can open it and press **Review → House**. Starting in a group can put you straight into review.

Review shows who can use it and when. **Details** lists the parts svrngs keeps private. Press **Yes, lend it**. The row says *"Lent to House."*, and the lend appears under **What you lend**.

If svrngs doesn't know the program, fill in **Its name:** and **Which program:** (for example `actual` and `actual`) before you press **Review → House**. For a program svrngs knows by name, such as llama-server, both are filled in for you.

When svrngs ships no terms for the program, the review also asks *"Friends can reach every part of ollama. Keep any paths back? e.g. /api/delete"*. The box starts with the paths your group's file or your last lend of it kept back. Change them, or empty the box to keep nothing back, then press **Yes, lend it**. Tick **Save these as your group's terms for ollama** to save them as your group's file ([Keep part of it back](#keep-part-of-it-back)).

For a program apps may also send to, such as llama-server, the review adds *"Apps your friends open can also send it requests, each after that friend says yes."* ([models.md](models.md#lend-your-llama-server)).

If apps read the program, as Movie Night reads Jellyfin, its line under **What you lend** says **Needs you**. Press **Configure** on it: its page says *"Apps can’t read your jellyfin yet. To let them, make one account for your group."* Unfold **How to make the account**, make it that way, type its name and password, and press **Save the account**. svrngs signs in once and keeps only what the program gives back, not the password. The page then says *"Apps your friends open can read your jellyfin with the account you made. They can’t change anything."*

## Lend it from a terminal

```
svrngs share 8096 --group <group>
```

That's the port from the program's address. `--group` says who can open it: give it once for each group, by its name or the start of its id. With none, a new lend opens to nobody yet; it never lends to all your groups. Run it again without `--group` on something you already lend, and it keeps the groups it has.

svrngs knows a few programs by their port, such as Jellyfin (8096), Navidrome (4533), Calibre-Web (8083), Immich (2283) and Audiobookshelf (13378). For anything else, say which program it is:

```
svrngs share 5006 --program actual --group <group>
```

Without `--program` on a port it doesn't know, svrngs asks for one and lists the names it knows. If nothing is running there, it says *"nothing answers on port 5006 on this computer: start it, then share it"*.

For a program apps may also send to, such as llama-server, `share` first asks whether to let them ([models.md](models.md#lend-your-llama-server)).

If svrngs isn't running yet, `share` starts it and says *"Leave this running; Ctrl-C stops it."*

## Keep it running

A program you started yourself is lent only while it runs. Its page (press **Configure** on its line under **What you lend**) says so: *"House can open it only while it’s running. If it starts again on its own, like an app you open, skip this. Otherwise svrngs can keep it running, even after a restart."*

svrngs doesn't read how you started it: you give it the command. The easiest way is from the terminal you started it in.

1. Stop your copy there (Ctrl+C).
2. Press Up to bring its command back, and Ctrl+A to go to its start.
3. Paste the line the page shows, such as `svrngs keep 8102 -- `, so it reads `svrngs keep 8102 -- llama-server --model ~/smol.gguf --port 8102`, and press Enter.

svrngs shows what it will run and in which folder, and keeps it once you press Enter. On Linux it then asks whether to start it when the computer starts, before you log in; that lets your account run programs while nobody is logged in, so it's your call. Without a yes, it comes back when you log in. On a Mac, it starts after you sign in.

Didn't start it in a terminal? Press **Keep it running**, type the command and the folder you started it from, and press **Start**. A command that needs a shell, such as `FOO=1 prog` or one with `$HOME` or a `|`, is refused there: use the terminal, or put it in a script and give that.

svrngs keeps it only if it answers on its port within 30 seconds. If it doesn't, svrngs stops it and shows what it last printed, so you can fix the command and try again. It also refuses a program or folder inside a folder your group syncs, or one another account on this computer could change, and says how to fix it.

Once kept, its page says *"svrngs runs coder now. It comes back when you log in."* It starts again after a crash, up to a limit. Nothing runs while the computer is asleep or off. If something other than svrngs's copy answers on its port, its page says so and the lend stays closed: check what answers, then press **Keep sharing it**.

To stop it, open your home page (`svrngs open`), press **Configure** on its line under **What you lend**, then **Stop**. It stays stopped, even after a restart, and its setup and files stay in place. **Stop lending** does the opposite: it takes away your friends' access and leaves the program running.

On Linux you can also run one web container from a card that uses named volumes only: `svrngs run <name> --port <port> --card <compose.yaml>`, with the port in the card. A Mac can't do this; there, start the container yourself and lend it. [Models](models.md#run-coder-with-svrngs) has a terminal example with a native program.

## Lend Jellyfin

```
svrngs share 8096 --group <group>
```

Jellyfin keeps its own accounts, so svrngs asks for no password and tells you how to make each friend one:

```
You lend jellyfin (port 8096) to House, as many at once as want it. …
jellyfin asks each person to sign in once, with an account you make them. In jellyfin: your picture at the top right, then Dashboard, Users and +; give it a name and a password, tick the libraries they may watch, and Save. Then tell each person theirs.
`svrngs unshare jellyfin` stops lending it.
```

To skip the accounts, see [Sign people in with svrngs](#sign-people-in-with-svrngs).

## Lend Navidrome, with nobody signing in

Navidrome can take each person's name from svrngs, so nobody types a password. Start Navidrome with these two settings in its environment:

```
ND_EXTAUTH_USERHEADER=X-Svrngs-User
ND_EXTAUTH_TRUSTEDSOURCES=127.0.0.1/32
```

then `svrngs share 4533 --group <group>`. Each friend who opens it is in as themselves.

## Lend Calibre-Web

`svrngs share 8083 --group <group>`. Like Navidrome, it can take each person from svrngs. In Calibre-Web: Admin, Edit Basic Configuration, Feature Configuration; tick Allow Reverse Proxy Authentication, set Reverse Proxy Header Name to `X-Svrngs-User`, and Save. Whether Calibre-Web lets in a friend it has no account for hasn't been checked yet.

## Lend Immich, Actual, or anything else

Every lend has a program name, such as `jellyfin`, `immich` or `actual`. Apps find your program by that name, so give its real name, or the name of the program it works like:

```
svrngs share 5006 --program actual --group <group>
```

If svrngs doesn't recognize the name, it lends it anyway and says *"svrngs doesn't know wiki, so your friends can reach every part of it that its own sign-in allows."* Take that literally: everyone you lend it to can do whatever the program lets anyone do, its admin pages and settings included. A program with no sign-in of its own lets them do everything. Lend Ollama this way, and anyone in the group can delete your models or download new ones. Close those parts with [`--refuse`](#keep-part-of-it-back) for one lend, and [share the list with your group](#share-what-you-keep-back-with-your-group) so others who lend it keep the same parts back. A slip like `Jellyfin` gets *"Did you mean jellyfin?"*, since a misspelled name loses what svrngs keeps back of that program.

Immich keeps its own accounts, so svrngs asks for no password and tells you how to make each friend one. Actual asks everyone for the one server password you set.

## Lend something that takes a password on each request

For a program it doesn't know, `share` asks:

```
If actual takes a password on each request, paste what it takes in its Authorization header, then press Enter (Enter alone for none):
```

Most programs with a sign-in page don't need this: press Enter. Paste something only if the program wants a header on every request, such as llama-server started with `--api-key abc123`: paste `Bearer abc123`. What you type isn't shown. svrngs says *"Its password stays on this computer; nobody you lend it to receives it."* The trade: to the program, all your friends arrive as that one password, so it can't tell them apart.

**From your home page:** under **What you lend**, press **Configure** on its line, then **More settings**. **Sent as (most use Authorization):** already says `Authorization`; type `Bearer abc123` in **The key:** and press **Save the key**. The page then says *"svrngs gives coder its key (authorization) with each request your friends make. They never see it."* It takes effect on the next request. A program that wants its key sent another way, such as `X-API-Key`, gets it the same way, and you can add more than one. **Stop sending authorization** takes it off.

svrngs replaces any header of that name a friend sends, so nobody can swap in theirs. It won't add `Host`, `Cookie`, `Content-Length`, its own `X-Svrngs-` headers or the ones that frame a request. It doesn't try the header first, so if your friends are told it was refused, check it and add it again. A program that signs each person in itself, such as Jellyfin or Immich, takes none.

## Give it a name

```
svrngs share 8096 --name films --group <group>
```

Your friends see **Sam’s films (jellyfin)**. Without `--name`, it's **Sam’s jellyfin**. A name is letters, digits, `-` and `_`.

## Let in only so many at once

```
svrngs share 8096 --limit 3 --group <group>
```

Or press **Configure** on its line under **What you lend**, then **More settings**, type a number in **How many people at once:** and press **Let in this many**; **Let everyone in** takes the limit off. Someone counts as using it while a request of theirs runs and for 30 seconds after. The fourth person sees *"jellyfin is lent to 3 people at once, and 3 are using it now: try again when one stops. That number is the choice of the person who lends it, and they can change it."*

## Give each person an amount, and an end

```
svrngs share 8096 --limit 2 --each 10GB --for 7d --group <group>
```

`--each` is how much each person may use, counted across all their computers; `--for` is how long it is lent, from now. Before anything is lent, `share` reads it back in one sentence: who can use it, how many at a time, how much each and until when, ending *"You can change any of this, or stop, whenever you like."* Your yes holds only what it read. The home page asks the same before your first press, **How many at a time**, an amount **per person** and **Until:**, which starts a week from now; **I stop it** lends it with no end.

Your computer counts what each person is sent and stops when the amount is used, so the program you lend needs no change. A friend's line says *"You have 6.2 of 10 GB left."* When it's gone it says *"You’ve used the 10 GB Sam gives each person."*, with **Copy a message to Sam** for your group's chat; svrngs sends nothing itself.

On its page under **What you lend** you see who used how much. **Set what each may use** changes the amount and keeps what each has used, **Start everyone again** gives everyone a new balance, and **Remove limit** takes the amount off. **Add an end** or **Change the end** sets when it closes. From its end nobody can open it, you included; it keeps its settings, and **Lend again, and start everyone again** lends it again.

A service that counts something itself, such as a model's tokens, says so, and you give an amount in its unit: `--each 5000tokens`. One that takes readings can keep people out while a reading doesn't hold, `--at-least <reading>=<n>` or `--more-than <reading>=<n>`. See [Say what it counts and takes](build.md#say-what-it-counts-and-takes).

## Keep part of it back

```
svrngs share 8000 --program wiki --refuse /admin --refuse /settings --group <group>
```

Each path, and everything under it, stays closed to your friends: `/admin` closes `/admin/users` too, but not `/administer`. They see *"wiki is lent without /admin"*.

When svrngs doesn't know the program, `share` asks you the same question in the terminal: *"Friends can reach every part of ollama. Keep any paths back? e.g. /api/delete"*. Type the paths with a space between, or press Enter for none. Your answer is that lend's own terms, and its door holds friends to them.

svrngs then offers to save your answer as your group's `programs/ollama.txt`, so whoever lends it next starts from the same paths. A group's file is only a suggestion: the question shows its paths, and Enter keeps them. Changing the file never changes a lend you've made.

If someone in your group takes a path out of that file, and your last lend of the program kept it back, svrngs says so, names who wrote the file, and keeps the path back. Type `-` to keep nothing back, or type the paths you want instead.

With no terminal, or with `--plan`, `share` asks nothing. It keeps back the paths you gave with `--refuse`, the group's, and the ones your last lend kept, then prints one line saying how to keep others back.

For some programs svrngs keeps parts back on its own, the ones that would show one person's use to the others or change it for everyone, and `share` lists them. Today that's llama-server; [models.md](models.md#what-svrngs-keeps-back-and-why) says what each part is.

## Share what you keep back with your group

Sam lends Ollama, at port 11434, and keeps back its paths for deleting, downloading, making, copying and uploading models, so those stay Sam's:

```
svrngs share 11434 --program ollama --refuse /api/delete --refuse /api/pull --refuse /api/create --refuse /api/copy --refuse /api/push --refuse /api/blobs --group House
```

A friend who asks for one of those parts is refused; chatting with the model still works.

Bo lends Ollama to House too. So Bo, and anyone else in House who lends it, doesn't have to work out the same list, Sam writes it in a file in House's folder, `~/svrngs/House/programs/ollama.txt`:

```
# What House keeps back of every Ollama lent to it.
- ollama keeps: /api/delete /api/pull /api/create /api/copy /api/push /api/blobs
```

The file is named for the program, the word after `--program`. A line starts with `-`, then that word, then `keeps:` and the paths. Each path closes everything under it, as with `--refuse`. A `#` starts a note.

Now when anyone lends a program by that name to House, from a terminal or the home page, the lend keeps back what the file says, with no `--refuse` typed:

```
svrngs share 11434 --program ollama --group House
```

`share` says who can open it, then everything the file keeps back, in one line:

```
You lend ollama (port 11434) to House, as many at once as want it. …
They cannot open /api/delete, /api/pull, /api/create, /api/copy, /api/push, /api/blobs: your groups' programs/ollama.txt keeps them back.
```

Good to know:

- **A lend copies the file when it's made.** Editing the file later changes nothing for a lend already made. To take up an edit, lend it again with the same `share` line.
- **svrngs reads the file from your group, not from your disk.** It has to be running, and the file has to have reached this computer. If it hasn't yet, `share` says it is still being fetched: wait a moment and run it again. If svrngs wasn't running, `share` keeps only what svrngs ships and says to share it again once it runs.
- **Two groups must agree.** Lend it to two groups that each have a `programs/ollama.txt`, and the two must say the same, or `share` refuses: *"House and Lab say different things in programs/ollama.txt, so svrngs can't tell which to keep: make them the same, or lend it to one of them at a time."*
- **A file svrngs can't use stops the lend.** Two copies in conflict, a file last written by someone who has left the group, or a line svrngs can't hold anyone to: `share` names the problem and lends nothing until it's fixed.
- **For a program svrngs already has terms for,** such as llama-server, your group's file can only add to them.

## Containers and other computers

svrngs lends a port on the computer it runs on, which it reaches at `127.0.0.1`. It can't lend another computer's address, or a name like `beszel.orb.local`.

**A container,** from Podman, Docker, OrbStack or any other tool: publish its port to `127.0.0.1` on this computer, then lend that port.

```
podman run -d -p 127.0.0.1:8090:8090 henrygd/beszel
svrngs share 8090 --program beszel --refuse /_/ --group House
```

`docker run` takes the same `-p`. The `127.0.0.1:` keeps the port off your WiFi, so your group reaches it only through svrngs. On a Mac, svrngs lends only programs that run as you: if `share` says the program there doesn't run as you, run the container tool as yourself.

**A service on another computer,** such as a Mac mini in a closet: install svrngs on that computer too, add it to your group with **Add your phone or another computer** ([People](people.md#add-your-phone-or-another-computer)), and lend from there.

**A Mac with no screen:** on a Mac, svrngs and the programs it keeps running start when you sign in. After a restart, the Mac waits at the sign-in screen and lends nothing. To have it come back on its own, turn on automatic login: System Settings, Users & Groups, **Automatically log in as**. macOS offers it only with FileVault off. That's the trade: whoever can restart the Mac is signed in as you.

### SSH on a Mac

`svrngs share 22 --tcp` refuses macOS's own Remote Login: it runs as root, and on a Mac svrngs can see, and so lend, only programs that run as you. It says *"svrngs can't share port 22: the program there doesn't run as you, …"*.

Run an SSH server as yourself instead, on another port, letting in only keys:

```
mkdir -p ~/.ssh/sshd
ssh-keygen -t ed25519 -N '' -f ~/.ssh/sshd/host_key
cat > ~/.ssh/sshd/config <<EOF
Port 2222
ListenAddress 127.0.0.1
HostKey $HOME/.ssh/sshd/host_key
PasswordAuthentication no
KbdInteractiveAuthentication no
UsePAM no
PidFile none
EOF
/usr/sbin/sshd -D -e -f ~/.ssh/sshd/config
```

Leave that running, and in another terminal:

```
svrngs share 2222 --tcp --program ssh --group House
```

It lets in only the keys in your `~/.ssh/authorized_keys`, and only as you. Anyone whose key is there gets a shell as you, so add a friend's key only if you'd hand them your keyboard. They press **Connect** beside it on their home page and run `ssh -p <port> <your account name>@127.0.0.1` with the port it copied ([games.md](games.md#join-a-friends-game) shows **Connect**).

## Sign people in with svrngs

For an app that speaks OpenID Connect, such as Jellyfin with its SSO plugin, svrngs can sign each friend in as themselves, with nothing typed:

```
svrngs share 8096 --sign-in-with-svrngs --group <group>
```

Or press **Configure** on its line under **What you lend**, then **More settings** and **Sign people in with svrngs**. Either way you get an issuer address, a client id and a client secret to copy into the app's settings. Copy the secret then: it isn't shown again.

For Jellyfin: install its SSO plugin and add an OpenID provider with those three values. In the plugin's settings, allow plain http (`DisableHttps`) and turn off its endpoint check (`DoNotValidateEndpoints`). In Jellyfin's networking settings, set the known proxies (`KnownProxies`) to `127.0.0.1`. Each friend then signs in with one press, on a computer or a phone.

## Lend a dev server to your team

Each engineer on your team lends their own dev server, and each signs in through your app's OAuth provider, such as Auth0. svrngs keeps every home page at port 7876 unless you choose another, so your server opens at the same kind of address on each computer: `http://<label>.localhost:7876/`. Share it so the server is told that address, and sends each person back to it after they sign in:

```
svrngs share 3000 --name web --tells-origin --group <group>
```

In your provider, add one callback for each engineer's lend: `http://<label>.localhost:7876/callback`, the label from **Address** beside it on their home page. Auth0 takes no wildcard for a `localhost` address, so it's one entry per engineer, added once.

A computer that ran svrngs before 7876 keeps its own port: run `svrngs port 7876` there once. When another program holds the port as svrngs starts, svrngs runs at a free one until it starts again, and the callbacks won't match until then: the page names the program, and `svrngs restart` takes svrngs back once it lets go.

## More options

- `--upload 40`: your upload speed in Mbit/s, as a speed test shows it. Each person's browser, and the app, are told their share of it.
- `--ask "your notes"`: an app can use this lend only after the person it acts for says yes. They're asked *"Let Ana’s planner use Sam’s notes?"* on their own home page, with your words, and can stop it later.
- `--reads jellyfin`: for an app you lend that reads other lends. Its pages may open the Jellyfins your groups lend, as whoever opens the app. Your friends see *"Reads Sam’s and Bo’s jellyfin. They can see it’s you, and what it asks for."* beside it, and can untick each one.
- `--readers`: the terminal's **Save the account**. Make one account in the program for your groups, ticking only what they may see; `share` asks for its name and password. For a program that takes a key instead, such as Immich or Audiobookshelf, paste a key you made in its settings (**Save the key** on your home page). Apps that read it see what that account sees, and only look. Without it, an app sees what anyone not signed in sees. Sharing again without `--readers`, or `unshare`, forgets the account.

Game servers and other programs that speak UDP or TCP rather than web pages are lent with `--udp` or `--tcp`: see [games.md](games.md). To lend to a group you're not in, see [borrow.md](borrow.md).

## Use it yourself for a while

This is what makes lending from the computer you sit at work: the
computer stays yours. When you want your model or your films to yourself, press **I'm using it** on its line under **What you lend**, and pick **For an hour**, **Until** a time, or **Until I'm done**. Or:

```
svrngs mine films --for 1h
```

With no limit on how many at once, sharing pauses: your friends are told you're using it and when it's back, and what they had open gets 30 seconds to finish. With a limit of more than one, you keep one place and they share the rest. When the time is up it's shared again on its own; **I'm done**, or `svrngs mine films --done`, does it sooner. Your friends don't press anything: what they open answers again, lent to the same groups as before.

## Stop lending something

```
svrngs unshare films
```

It says *"You no longer lend films."* Or press **Configure** on its line under **What you lend**, then **Stop lending**: the page goes back to **This computer** and says *"You stopped lending films."* If you opened films to your WiFi ([tv.md](tv.md)), that closes too. If svrngs runs films for you, it keeps running.

## How your friends open it

- **On a computer:** on their home page, under your group's **Shared apps**, they click **Sam’s films (jellyfin)**. It opens in a tab of its own.
- **On a phone:** on the group's page (the link they joined from, or its icon on their Home Screen), they tap **Sam’s films (jellyfin)**.
- **From a program:** a lend you've marked *"For programs, such as a chat app"* shows **Connect** beside its name, which copies an address for a program on their computer ([models.md](models.md#use-a-friends-model-from-a-program)).
- **Bookmark it:** every lend has an address that doesn't change. Press **Address** beside it on the home page to see it.
- **Link it in the chat:** `https://group.svrnme.sh/#open=films@Sam` opens Sam's films. After a group link, add `&open=films@Sam`: the link joins, then opens it. If two people are called Sam, the name says when each joined: `films@Sam (joined 24 Oct)`.

## Good to know

- **Your computer has to be on**, with svrngs and the program running. When it isn't, friends see *"Sam’s window is dark"*. When the program isn't running, they're told *"Sam’s jellyfin is not answering now: try again later"*. When it runs but its own page answered someone `503`, as a program still missing a key does, its line says *"Wasn’t ready when opened at 9:00 PM: open it to see why"*.
- **A lent program learns the name of whoever opens it**, as every app does ([Apps](apps.md#bring-an-app-to-your-group)).
- **Settings**, on your home page, lists everything that can act in your name: apps exposed to your WiFi or, with **Connect**, to programs on your computer, under **On your network**; apps using your access to friends' things, and your devices, under **Security**; each app with a button to stop it.
