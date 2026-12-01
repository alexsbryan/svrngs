# Drop — swap files and short notes

Run-of-show for the Drop example. One Mac or Linux host, one laptop browser,
and a phone. The host lends Drop only to a fresh Hackathon group and shows its
invite QR. The two guests are not given separate app accounts.

1. Join the group, open Drop, and post a photo with a note from the phone.
   The laptop's open board shows the post without a reload, under the phone
   user's name. Download the photo and compare its SHA-256 with the original.
2. On the laptop post a ZIP. Save it from Drop on the phone. Verify the file
   saved and its SHA-256 matches. Run the scene in iPhone Safari and Android
   Chrome; record device and browser versions. An emulated browser run proves
   the lend and browser behavior, not the physical file picker or Files app.
3. Interrupt one upload. There is no incomplete post; existing downloads
   still work. Restart the app with the same `--keep` and check that the
   completed posts and bytes come back. On a machine or browser outside the
   group, the board and a copied download address must not give out content.
4. Copy the app, change its title and file limit, and lend it on a different
   port to a second group with a fresh `--keep`. The new board starts empty
   and the first board and original download still work.

[Browser smoke, 2026-11-30](runs/drop/2026-11-30/README.md).
