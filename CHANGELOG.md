# Changelog

Every released version of Keeper, newest first: what was added, what changed and what was fixed,
in the words a person using it would recognise. A version is written here before it is tagged
(`scripts/release.sh` refuses a version with no entry), and its entry becomes the release's notes
on GitHub. Fix numbers (FIX-0026) point to `FIXLOG.md`, which holds the cause and the guard.

Versions follow `major.minor.patch`: a new minor for new abilities, a patch for fixes and small
refinements.

## [0.34.0] - 2026-12-12

### Added
- **Your keeper can read your Gmail.** In Assistant mode, with Gmail switched on in Settings, Connections, a keeper whose brain is Claude Code can search your mail and read a conversation to answer you ("did Sam write back?", "what did the school send this week?"), through your own Claude account. It only reads: it can't send, reply, draft, label or delete mail there, and it answers in its own words rather than repeating whole messages. What it read isn't saved as a visual answer or turned into prepared cards; only the keeper's reply is kept, as with any answer. Writing an email still opens one in your mail app for you to send.

### Fixed
- **A reminder you cancel just as it comes due stays cancelled.** It could still go off if the cancel landed at that moment; and if it had already gone off, Keeper now says so instead of "I won't remind you". A repeating reminder cancelled while it is being said no longer comes round again, and moving one as it goes off no longer leaves the old time set too (FIX-0096).
- **Moving a repeating reminder moves just that one time.** "Move it to 3" on a daily or weekly reminder used to stop the whole series when you moved it before it was due; now the series carries on at its usual time, as in a calendar (FIX-0097).
- **Moving a reminder to the time it's already set for no longer cancels it.** Keeper now says it's already set for then (FIX-0100).
- **When Claude can't answer, Keeper says why.** If Claude Code is signed out, out of usage or busy, Keeper no longer repeats Claude's error message as its answer: the built-in mind answers instead, and the note under it says what happened and what to do (FIX-0099). The same now holds for Codex, Gemini, Hermes and Ollama: no error codes, paths or web addresses, just what went wrong and how to fix it, such as "Ollama isn't running on this Mac" (FIX-0101).
- **"Cancel it" means gone.** After cancelling a reminder, "move it to 3" no longer sets it again or says it is already set: Keeper says there is no reminder to move, and a cancelled reminder is never brought up at the next start (FIX-0102).
- **One answer to "which reminder?".** "Cancel it", "move it", "snooze" and "move it to tomorrow" now all mean the same reminder by the same rules: the one you set, moved or snoozed last, or the one that just went off; never the next time of a daily reminder, and never one you cancelled (snooze says so). A removed keeper's reminders are never "it" (FIX-0103).

## [0.33.0] - 2026-12-11

### Fixed
- **Settings Keeper can't read are kept, not overwritten.** If Keeper's settings file was damaged, it started fresh and the first change wrote over the old file and every keeper in it. Now the old file is kept aside, and Settings' health list says when and where for a week (FIX-0092).
- **The support report keeps its history.** Right after Keeper's log rolled over, the report showed only the newest line; it now reaches back into the older file, and an unreadable character can no longer empty it (FIX-0091).
- **Settings tells you when forgetting isn't finished.** If something you asked a keeper to forget couldn't be erased from its memory at the time, the health list says so (it's never shown meanwhile) and offers Finish now (FIX-0089).
- **Forgetting goes further.** When you ask Keeper to forget something, Keeper's saved visual answers are erased too (any of them might mention it; they're made again when you next ask), and a question that teaches Keeper something is never saved that way (FIX-0086). This holds even if Keeper's memory couldn't be reached at that moment, and backups no longer include saved visual answers (FIX-0087). If the fact is older than Keeper's link to the chat it came from, Keeper says that chat may still mention it and that you can delete it, in chat (FIX-0086) and now also from the Forget button and the memory screen (FIX-0088).
- The release check no longer runs its live test on a computer too busy to answer in time, and says how busy the computer was when a step times out (FIX-0085).
- **Clearer words when macOS stands in the way.** If you said no when macOS asked whether Keeper may control an app, Keeper now names the app and where to switch it on; if macOS's question went unanswered (it can hide behind other windows), Keeper says so and asks you to answer it. Setup now also asks about Notes, so "make a note" works straight away (FIX-0082).

### Security
- **Codex and Gemini can no longer read Keeper's own files.** When they only talk (they don't act since 0.32), your Mac's sandbox now keeps them out of Keeper's settings, keys and memory node, the same places Claude Code is kept out of. Gemini needs that sandbox to talk at all, so off a Mac it asks you to choose another brain (FIX-0081). Gemini can also write only to its own folders while it talks (FIX-0083).

## [0.32.0] - 2026-12-11

### Security
- **Only Claude Code acts on your computer for now.** Keeper checks every command Claude Code runs before it runs; it can't yet do that for Codex, Gemini or Hermes, so those three keep talking and answering but no longer run commands or change files, even with "Let my assistant act on this computer" on. They'll act again once their checks are in place. Hermes chats now load only its task-planning tools, never its terminal, file or computer-use ones (FIX-0080).

### Fixed
- A reminder test that could fail on a busy machine now waits for the reminder instead of a fixed time.

## [0.31.0] - 2026-12-11

### Added
- **"Keep these?" for facts from something your keeper read.** When you ask your keeper to remember what's in a file or a page, the facts it found now come up on a card: press Keep them and they're remembered as things about you, or Don't keep and they're not. Nothing from what was read is kept without that press (DESK-GROUND-001).

### Changed
- The check before every commit names any failing core test instead of only counting it.

## [0.30.0] - 2026-12-11

### Security
- **What your keeper reads can no longer write its memory of you.** When a turn reads a file, a web page, the page in Keeper's browser or your calendar, a fact is kept only if it came from your own words; text in what was read can't plant a "fact" about you or make your keeper forget one. Anything not kept is named in the reply, so you can say it yourself if it's true (FIX-0079).

## [0.29.0] - 2026-12-11

### Security
- **An assistant that acts on your computer now keeps off Keeper's own files.** With Claude Code as the brain, a command that would read or change Keeper's settings, keys, the child lock or the memory node's sign-in token is refused before it runs, and so are `sudo` and wiping the home folder or a disk, whatever a page or file the assistant read asked for (FIX-0078).

## [0.28.0] - 2026-12-11

### Fixed
- **A plan you approved is now enforced before each step, not after.** With Claude Code as the brain and "Show me the plan first" on, every command is checked against the steps you approved before it runs, and one outside them is refused (it never runs), instead of Keeper stopping the run once it saw the command start (FIX-0077).

## [0.27.0] - 2026-12-11

### Changed
- **Forgetting something also clears it from your chats.** When you ask a keeper to forget a fact (by saying so, the Forget button or the memory screen), the chat message where you told it is cleared too, keeping its place in the chat, and a chat named after that message is renamed. The message where you ask to forget is kept cleared as well, since it repeats what you asked to forget. A fact replaced by a newer one (you moved house) leaves your chats as they were. Undo brings the fact back; the cleared message stays cleared. This works for facts learned from this version on (FIX-0076).

## [0.26.0] - 2026-12-11

### Added
- **Erase a keeper's memory and keep the keeper** (Settings, Your data, Erase memory): everything it remembers (facts, chats, reminders, routines) is deleted from your memory node after you confirm, and it starts again with the same name, look and soul. Keeper checks that nothing is left, and says why if it couldn't erase all of it. Its reminders stop at once.

### Fixed
- When your memory node is busy for a moment, making a new keeper's memory is tried once more instead of failing (FIX-0073).
- A keeper you remove no longer reminds you of anything later that session, and two keepers can now hold the same reminder at the same time: both go off (FIX-0074).

## [0.25.0] - 2026-12-11

Removing a keeper can take its memory with it.

### Changed
- **Removing a keeper erases what it remembered.** Remove now asks first, and by default also
  erases everything that keeper remembers (its facts, chats, reminders) from your memory node,
  checking afterwards that nothing of it is left. If the node can't erase all of it, the keeper
  stays and Keeper tells you why. Untick the box to remove the keeper but keep its memory on the
  node, as before. Writes still waiting for the node are dropped too, so nothing comes back later.

## [0.24.1] - 2026-12-11

"Cancel the reminder" knows which one you mean.

### Fixed
- "Cancel the reminder", "cancel that reminder" and "never mind the reminder" now cancel the one
  you just set or that just went off. With none of those, Keeper cancels the only reminder ahead,
  or shows them all so you can pick (FIX-0071).

## [0.24.0] - 2026-12-11

Your keeper can change your Google Calendar, one approved change at a time.

### Added
- **Add, move and delete Google Calendar events, each one approved by you.** In Assistant mode
  with the calendar switched on, "put the dentist on Tuesday at 3" shows a card with exactly what
  will change: the event, its times, anything else that will be set, and who Google will email.
  Nothing changes until you press Approve, and then only that exact change is made: Keeper's own
  safety check refuses any other call before it reaches Google. Answering invitations works the
  same way. Saying no is recorded and nothing happens.
- The card names an event you're moving, deleting or answering by its title and time as your
  calendar gave them, never in the keeper's own words; if the keeper never read that event, it
  suggests no change and says so (FIX-0070).

## [0.23.0] - 2026-12-10

Keeper starts using the services you've connected to your own Claude account.

### Added
- **Connections** (Settings, This keeper): the services connected to your Claude account at
  claude.ai, and a switch for each one Keeper can use. Keeper reaches them through Claude Code
  with your own sign-in; it never sees or keeps your passwords or your Claude login.
- **Your Google Calendar in Assistant mode.** With it switched on and Claude Code as the brain,
  "what's on my calendar this week?" is read from Google Calendar and shown as an agenda, each
  event with an Open that takes you to it in your browser. Keeper can only read the calendar:
  adding, moving and deleting events are refused by Claude Code's own permissions.

### Changed
- Settings says your keeper's memory is kept on this Mac, instead of showing the memory's id.

## [0.22.2] - 2026-12-09

A second test round on a fresh Mac: setup asks for everything up front, plain words everywhere,
and more that works without an AI mind.

### Added
- **"Remind me to call the dentist tomorrow at 9am"**: reminders on a day (today, tonight,
  tomorrow, a weekday) and repeating ones ("every Monday at 9 am", "every weekday at 7").
- **"Cancel the rent reminder"** cancels the reminder whose words match; if several match, it
  lists them and touches none.
- **"What's on my calendar this week?"**, "what's coming up?" and "show me my calendar".
- **"What's my IP address?"** (the address on your own network; Keeper never asks a server).
- **"Empty the trash"** opens the Trash. Keeper never empties it for you.
- **Rename, move and trash a file by name**: "rename brochure-draft.txt in Downloads to
  brochure.txt", "move old-list.txt from my Desktop to Documents", "trash the Old stuff folder on
  my Desktop".

### Changed
- **Setup asks to control this Mac** (settings and the Finder) up front, so "turn on dark mode" and
  "trash that folder" don't stop on a macOS question later. For screenshots it opens the right
  page of System Settings and says what to switch on.
- **Plain words**: setup, the top bar and the Memory drawer talk about "your memory, kept on this
  Mac". The technical details are behind "Details".
- **"Actually my favourite colour is blue"** and "I live in Hartford and I work at the library"
  are understood (the second is remembered as two things).

### Fixed
- Pressing "Create keeper" with no name, or a name it can't use, now says why.

FIX-0069.

## [0.22.1] - 2026-12-09

Fixes from a first-run test on a fresh Mac: the things a new person hits in their first hour.

### Fixed
- **"Hi Nova, …" works.** A greeting or your keeper's name at the start no longer hides what you
  asked: "Hi Nova! My name is Sam" is remembered, "Hi Nova, remind me…" sets the reminder.
- **"Move it to 3" means 3 in the afternoon**, and "set a timer for 5 minutes" works.
- **"What apps are open?"** is answered without an AI mind.
- **Plain answers to "thanks", "who are you?"** and to a question about you it doesn't know yet,
  instead of the list of what it can do.
- **Your keeper won't switch to a mind this Mac doesn't have** (Codex not installed), and Settings
  no longer offers one. The Claude card says when Claude Code is installed and needs a sign-in.
- **Settings and the Memory drawer open on top of a web page**, and the page comes back when they
  close. "Add a keeper" opens full size instead of squeezed into the sidebar.
- **A new install starts clean:** no "What's new" and no empty "Brief me" chat before you've said
  a word. Running setup again over the same memory node no longer stops at "already finalized".
- The microphone and speech prompts say "Keeper".

FIX-0068.

## [0.22.0] - 2026-11-28

Your keeper understands more, speaks up on its own, and can be interrupted.

### Added
- **Briefs at a set time.** Choose a morning and an evening time in Settings, Briefs, reminders and
  calendar, and your keeper says the brief by itself. The evening brief ("evening brief", "wrap up
  my day") tells you what it did today, what is still on tonight, and how tomorrow starts.
- **More heads-ups.** "Time to leave" before an event with a place, using the travel time you
  choose (where you are going is never sent to a map service); "plug in" when your battery is low
  and a call is coming; "your download finished"; and after a second snooze, "move it to tomorrow".
- **Routines that run by themselves.** "Run my garden check every weekday at 7am", "… when I get
  home", "… when I open Xcode". Anything that changes your computer still shows its plan first.
  "Stop running my garden check by itself" turns it back.
- **Follow-ups.** After an answer: "and tomorrow?", "what about London?", "open the second one",
  "move it to 3".
- **Two things at once.** "Add the seed swap to my calendar tomorrow at 10am and remind me an hour
  before" does both, at once, with no waiting for the mind.
- **Add an event in words.** "Put Dentist on my calendar on Friday at 3:30 pm", "schedule a call
  with Maya tomorrow at 9am for 30 minutes".
- **Interrupt by speaking.** While always listening, talk while your keeper is speaking and it
  stops to listen (Settings, Voice). Your Mac's echo cancellation keeps it from hearing itself;
  if it ever stops on its own, turn it off there.

### Changed
- **It understands near misses.** "Hey, can you tell me whats my battery for me?", "whats the
  wether in Tokyo" and "17 times 23" are answered at once, like the exact words.
- **It learns from what it had to think about.** Asks your keeper's mind answered with one skill
  are kept on this Mac (never sent anywhere); the same words asked twice the same way, for a look
  or an opening, are answered at once. "What did you have to think about?" shows them.
- **The phone link is encrypted.** Everything between your phone and your Mac is sealed with a
  key only the QR code holds (FIX-0067).
- A sum is said in words: "17 times 23 is 391." (FIX-0066).

## [0.21.4] - 2026-11-28

### Fixed
- When your keeper moves to another mode for an answer ("Switching to Tutor mode for this"), it
  says the answer once, not twice. A long answer said early is no longer repeated at the end
  either (FIX-0065).

## [0.21.3] - 2026-11-28

### Fixed
- Adding an event or looking someone up in your contacts now asks for permission the first time,
  instead of saying Keeper isn't allowed (FIX-0064).

## [0.21.2] - 2026-11-28

Every ability tried on a fresh Mac, and what fell short fixed.

### Added
- **This week and next week.** "What's on next week?" and "what does my week look like?" show your
  calendar and reminders for the week, each with its day.
- **Play your own videos by name.** "Play Holiday clip" or "play my holiday video" finds it in your
  folders, ready to play.
- **Routines in one go.** "Save a routine called garden check: what are my reminders" keeps it
  without doing it first; "forget the routine garden check" lets it go.

### Fixed
- Adding an event with only its start (or a length in minutes) now works: it lasts an hour unless
  you say otherwise (FIX-0063).
- "Make a note called Shopping: milk, eggs" titles the note "Shopping" (FIX-0063).
- With nothing to play in Music, your keeper says so instead of "Music is playing" (FIX-0063).
- An all-day event on another day shows that day in the agenda.

## [0.21.1] - 2026-11-28

Your files, the web and your music, all inside Keeper, just by asking.

### Added
- **Your files inside Keeper.** "Open my documents" shows your folders right beside your keeper:
  press a folder to go in, press a file to see it. Pictures, PDFs and Word documents show as pages,
  videos and songs play, and a text file can be edited and saved there. Folders and files in your
  keeper's answers open here too. "Ask your keeper about it" hands any file over. Say "in the
  Finder" to use the Finder instead.
- **Keep your files in order by asking.** "Make a folder called Receipts in my documents", or ask
  your keeper to rename a file, move it to another folder, or put it in the Trash (you can put it
  back). Nothing is ever written over another file, and your main folders (Documents, Desktop…)
  stay where they are.
- **Search, maps and the weather.** "Search the web for growing tomatoes in pots", "directions to
  Central Park from Times Square", "what's the weather in Tokyo tomorrow": each opens in Keeper.
- **Music.** "Pause the music", "play my music", "next song", "go back a song", "what's playing".

### Fixed
- While a web page was open in Keeper, your keeper could only talk: instant answers and actions
  (filling a form, pressing a link, anything else you asked) did nothing until the page was
  closed (FIX-0062).

## [0.21.0] - 2026-11-28

The web inside Keeper, and Hands-free that hears its name.

### Added
- **Web pages open inside Keeper.** "Go to wikipedia.org" opens the page right beside your keeper,
  with back, forward, reload, an address you can change, "Open in my browser" and close. Say "in
  my browser" or "in Safari" to open it outside instead. Well-known sites open by name too: "go
  to my Gmail", "open YouTube", "open Google Drive". Videos play right there.
- **Your keeper sees the page you have open.** Ask about it ("what does this page say?", "what
  are the headlines?") and it answers from the page. Anything written on a page is treated as
  something to read, never as orders to follow.
- **Forms filled for you.** "Fill this in with my name and email": your keeper fills the fields
  and outlines each one in gold so you can check them. It presses links and ordinary buttons for
  you, but a button that sends, submits, pays, buys, deletes or posts is always yours to press.
- **Passwords, safely.** When a page needs a password, your keeper opens a locked box under the
  browser's toolbar. What you type goes straight into the page's password field and nowhere else:
  your keeper never sees it, and it is never kept or written to a log.

### Fixed
- **Hands-free now wakes when you call its name the way people say it.** A keeper named "Trini
  Boi" was heard as "Trini boy" and never woke. Names are now matched by how they sound. When it
  hears a sentence without its name, it shows what it heard and reminds you to say its name first
  (FIX-0061).
- The browser's address follows sites that change pages without reloading (a YouTube video, a
  Gmail message).
- While a web page is open, the keepers list folds away so your keeper stays in view beside it.

## [0.20.0] - 2026-11-28

Documents, email and your apps, just by asking.

### Added
- **Write a document.** "Write a one-page plan for a dinner party in my Documents folder": your
  keeper writes it, you read and change it in Keeper, and it is made when you press Save (never
  over another file).
- **Write an email.** Your keeper writes it and opens it in your own mail app (Apple Mail,
  Outlook…), ready for you to read and press Send. Keeper never sends anything itself. The words
  show on the Stage too, with Copy for email in your browser.
- **Check your email.** "Check my email" lists who wrote and what about for your unread emails,
  never the messages themselves. macOS asks you first.
- **Quit and switch apps.** "Quit Safari", "switch to Notes". Quitting is the polite way: an app
  with unsaved work still asks you.
- What I can do shows Write a document, Write an email and Check my email.

### Fixed
- **Hands-free could not hear you.** It showed "Listening" while macOS had not allowed Speech
  Recognition. Turning Hands-free on now asks macOS for speech and microphone permission, and if
  they are off, the message has a button that opens the right page of Settings (FIX-0060).
- The Formula panel shows long symbols (CO2, C6H12O6) whole and fits its card.

## [0.19.4] - 2026-11-28

Your phone shows what your keeper shows.

### Added
- **Panels on your phone.** Asking from your phone used to give only the words. Now the phone
  shows what your keeper shows with an answer: a video with a Play button, tables, steps, cards,
  your agenda and checklists, sources to open, a quiz to answer and flashcards to flip. Things
  that need the Mac (a file it changed, a folder) say so.

## [0.19.3] - 2026-11-28

The Forge works for everyone, and the Studio is tidier.

### Fixed
- **Forge from words works without Claude.** With no AI connected (or Claude not signed in),
  "a cosy green scarf with cream stripes" failed; Keeper now reads plain descriptions itself:
  the item you name, its colours, fast or slow (FIX-0059).
- Soul cards stack as one tidy list; the Feelings line reads as a sentence.
- Your keeper stays awake while you go through the Studio's tabs.

## [0.19.2] - 2026-11-28

Your keeper's memory recovers by itself.

### Fixed
- **Memory that stayed offline after an abrupt stop.** If your Mac lost power or was forced to
  restart, the memory node could be left with a damaged file and never start again, so your
  keeper said its memory was offline for good. Keeper now repairs that file itself when it starts
  its node (it keeps the damaged copy beside it; your memories are never touched) and is back in
  about half a minute (FIX-0058).
- The Studio, Inventory and Memory try again by themselves while the memory node is still
  starting, instead of showing an error until you reopen them.
- Memory node messages read as plain sentences ("still catching up with its network").

## [0.19.1] - 2026-11-28

Everything beside your keeper takes turns, so it is never squeezed or covered.

### Changed
- **Memory moves your keeper aside** like the Transcript, instead of covering the message box.
  Every Memory tab is in view, the counts read "2 things known", and each entry says what
  answered ("Claude Code", "built-in mind") instead of an internal id.
- On a narrower window the keepers list folds when the Transcript or Memory opens (at start
  too), and opening the list while the Stage shows puts the Stage away; "Scenes" brings it back.
- **Your keeper stays awake while you type or read** the conversation.
- **Captions rest:** a while after a reply they dim so your keeper has the screen; point at
  them to read again.
- Health: a check you fix in Settings has a button that takes you there ("Choose a mind").

### Fixed
- The Stage's header no longer overlaps on a narrow window (the title shortens instead).
- The keepers list button did nothing while the Stage was showing.
- "Scenes" no longer sits on top of the Transcript; chips never break their words.

## [0.19.0] - 2026-11-28

See your keeper while you talk, and talk without your hands.

### Added
- **Captions under your keeper.** The latest exchange shows like subtitles under your keeper,
  so the conversation never covers it: your words on one small line, then its reply. A long
  reply shows its first lines and **Read all**.
- **The Transcript.** The whole conversation, with everything you know from the cards
  (what it remembered, the steps it took, the memory trail, undo), in a column at the side.
  Open it with the button by the message box, **Read all**, or a past chat; your keeper moves
  over so nothing sits on top of it.
- **Hands-free, one press.** A **Hands-free** switch beside Mode and Style: say your keeper's
  name and talk. It shows "Yes? Biscuit is listening." when it hears its name, and after it
  answers out loud you can keep talking for a few seconds without saying its name again.

### Changed
- Beside the Stage's panels, the message box and captions fit your keeper's column.
- Asking for the same reminder twice keeps one reminder ("You already have that").
- Reminder lists that run past today say "Today 9:00 AM" beside "Tomorrow 9:00 AM".
- Conversions say which cup they mean ("2.113 US cups").
- Golden Coat for the dog is matte now.

### Fixed
- What's new (and two other dialogs) now close with Escape, and typing while one is open no
  longer goes to the message box behind it (FIX-0056).
- A video request looks once more when YouTube answers with an empty page.
- The message box shows focus on its whole bar; the Voice tab has one scroll; "1 DKG query".

## [0.18.1] - 2026-11-28

Smooth keepers, and coats you have to earn.

### Changed
- **The dog and the owl are smooth by standard.** A real coat is now special: a dog's fur coat is
  **mythical** and an owl's full feathers are **legendary**. A coat is never unlocked by level; a
  keeper wears one only once it has obtained it (how keepers obtain coats is coming). The Studio's
  Look tab has a **Coat** switch (Smooth or the coat) and the coat finishes (Golden Fleece, Snow
  Wolf, Tawny Plumage, Snowy Owl) show "obtained only" until then.
- Golden Coat and Snow Coat for the dog, and Moss Green for the owl, are smooth finishes now.
- A keeper shared as a pack never brings a coat with it.

## [0.18.0] - 2026-11-28

Keepers that work out of the box, tested end to end on a fresh Mac.

### Added
- **Useful with no AI connected.** Before you connect a mind, a keeper now does the everyday
  things at once: "remind me in 10 minutes to stretch", "show me a video on how to tie a tie",
  "what time is it in Tokyo", "turn on dark mode", "keep my Mac awake for an hour", "take a
  screenshot", "how many cups is 500 ml", "what's 15% of 86", "open Notes", "make a note: …",
  "define serendipity", "find my movies", "is everything working". With a mind connected these
  answer instantly too.
- **"Is everything working?"** shows the health checks right in the conversation.
- **What I can do** lists the newest abilities: videos, your movies, fixing a file, what's on
  tomorrow and your reminders.

### Changed
- **The Keeper SDK covers more.** Each ability names the modes that offer it and the words it
  answers at once; the instant answers and the window's panels are part of the SDK, so a new
  ability or panel is one entry.

### Fixed
- YouTube videos play inside Keeper again (FIX-0044).
- A permission question from macOS no longer times out while you are reading it (FIX-0043).
- On a smaller screen the window fits, the What's new sheet reads whole, the top bar and chat
  titles stay tidy, and the draft's Save button stays in reach (FIX-0041, 0042, 0047, 0054).
- An agenda's Delete no longer covers the reminder, and a panel shown alone uses the whole Stage
  (FIX-0045).
- Set-progress notes no longer cover the message box (FIX-0046).
- "What's on today" never says "nothing on your calendar" when it could not read it (FIX-0050).
- Finding files and movies works on a Mac with Spotlight indexing off (FIX-0051, 0052).
- "My name is Amos and I love cricket" remembers both things (FIX-0053).
- Inventory shows what your keeper can wear now first (FIX-0055).
- Smaller wording fixes: "2.113 cups", "your calendar", "1 thing known" (FIX-0048, 0049, 0054).

## [0.17.0] - 2026-11-27

Keepers that are genuinely useful, built on the new Keeper SDK.

### Added
- **Edit in Keeper, then save.** Ask a keeper to change a text file ("fix the spelling in
  notes.txt") and the file opens in Keeper with the changes shown line by line, removed and
  added, as they arrive. Edit it yourself if you like, then Save, Change something, or Throw
  away. Nothing touches the real file until you press Save, and Keeper will not overwrite a file
  that changed while you were looking.
- **Watch it work, pause it, change its course.** The working card shows each step as it happens
  (which file, which command) and the time worked. Pause freezes the job in place; Resume carries
  on; Change course lets you type a correction ("leave the heading alone") and the keeper picks up
  from where it was, not from the start. Typing while it works offers "Send as a correction".
- **Real videos, inside Keeper.** "Show me a video on how to tie a tie" finds one real video and
  plays it in place (with two others to swap to), never a search page. Movies and songs on your
  Mac play inside Keeper too ("play my holiday video", "find my movies"). Nothing loads until you
  press Play.
- **Calendar heads-ups.** Before each event on your calendar a keeper tells you it is coming up
  (10 minutes before by default; 5, 15, 30 or off in Settings, Reminders and calendar).
- **Reminders you can see.** Setting a reminder shows it with your next few; "what reminders do I
  have" and "what's on tomorrow" show an agenda of reminders and events, with Delete on each
  reminder.
- **Things a keeper can do on your Mac:** battery, Wi-Fi, disk space, open apps, the time in any
  city, your Shortcuts (list and run), show a folder in the Finder, open a System Settings pane,
  look up a word; and, when you ask: dark mode, volume, keep the Mac awake, sleep the display,
  lock the screen, copy text, take a screenshot, make a note in Notes. Exact sums and unit
  conversions everywhere. A paired phone can ask and look, but never change your Mac.
- **The Keeper SDK.** Everything a keeper can do is an ability in a pack, built to one contract,
  so new abilities are one entry each (docs/design/keeper-sdk.md).

### Fixed
- A reminder was said twice, and "what reminders do I have" contradicted itself (FIX-0039).
- A lesson replayed from memory said "Switching to Tutor mode" when nothing switched (FIX-0033).
- A keeper switched modes just to answer a one-line fact (FIX-0034).
- A storage question repeated the same number in four panels (FIX-0035).
- The setup step bar's "Welcome" ran into the next step on smaller screens (FIX-0036).
- A chart's unit was cut inside its brackets (FIX-0037).
- Stop left the command the keeper was running still going (FIX-0038).
- "Show me a video" gave a search page instead of a video (FIX-0040).

## [0.16.1] - 2026-11-27

### Fixed
- When a keeper moves to another mode to answer ("Switching to Tutor mode for this."), the mode
  picker now changes the moment it switches, and a message you send while it is still answering
  goes in the new mode. Before, the picker stayed on the old mode until the answer finished and
  your next message made it switch again (FIX-0032).

## [0.16.0] - 2026-11-27

### Added
- Elbows: people and the God Keeper bend their arms at the elbow, and long sleeves bend with them. Hands now reach real places: the watch comes up across the chest, a hand rests on the knot of a tie, fingertips come up to the spectacles' rim, a lantern is lifted to chin height. Under a hat, a person gives a small bow with a hand on the heart.
- Expressions: every keeper can look happy, focused, sleepy or surprised in its own way (brows and lids, the dog's ears, the owl's feather brows, the robot's visor, the God Keeper's brows of light), following what it is doing and the stage mood.
- Cloth that moves: capes, gowns, shawls and scarf ends sway and settle when the keeper moves or turns, and so do the dog's ears and tail and the owl's ear tufts.
- Colour choices: every item can be worn in a few colours, picked from swatches on its card in the Marketplace and the Inventory. Pointing at a swatch tries it on.
- Photo mode: the Photo button in the Studio saves a portrait or the keeper card as a large picture in Pictures/Keeper on this Mac. Nothing is uploaded. Saving the card from the Level tab now goes there too.
- Six new sets, one for each keeper, with twelve new pieces: Harbour Watch for the dog (sailor collar, pea coat), Clockwork for the owl (top hat with turning gears, gear loupe), Test Match for the man (batting whites with pads, cricket bat), Sky Pilot for the woman (flight cap, goggles), Ark Sentinel for the robot (breastplate, kite shield) and Good Shepherd for the God Keeper (shepherd's crook, stole).

### Changed
- A keeper turned round in the Studio is lit like its front: the stage lights turn with the camera.
- The owl's chest is soft overlapping feathers instead of a grid.
- The God Keeper's glow stays on its rim, halo and rays, so its engraved gold, armour and robe folds show, and a crown's flare is a burst of light rather than a white-out.
- The man has a slimmer nose, a new mouth, and a beard with no gap.
- Item moments were tuned by watching them: the owl's wing now reaches its spectacles and the dog's sniff of its brooch reads.
- Battery: drawing stops while Keeper's window is hidden, slows when it is not in front, and steps down quality when frames run slow. Fur and feathers get lighter when the keeper is small on screen.

### Fixed
- Outfit changes made by hand while in a mode with its own set are remembered for that mode (FIX-0030).
- After gaining several levels at once, the set note counts every piece opened, not only the last level's (FIX-0029).

## [0.15.0] - 2026-11-27

### Added
- Every keeper in more detail. The dog has real fur, a stronger brow, cheek tufts, a nose with nostrils and toes. The owl is fully feathered, with a barred chest, feathered ear tufts, layered wings, a hooked beak and talons. The man and the woman have sculpted faces with real noses, ears and lips, hands with fingers, and textured hair (a fade and a beard for him, coils for her). The robot has panel seams, screws, cables and inner light in its visor. The God Keeper has engraved gold, layered armour, robe folds and a second ring of rays.
- Little moments with what they wear: when idle, the owl adjusts its spectacles and settles its cloak, the dog sniffs its brooch and looks at its booties, people check their watch and tug their tie, the robot taps its visor and bobs in its headphones, and the God Keeper's crown flares.
- Stage moods: neon, lamplight, dawn, starfield and celestial light, which really light the keeper. The stage takes a set's mood on its own when three pieces of that set are worn.
- Glowing eyes: a glow on the eyes now lights the iris round a dark pupil.
- Turn around in the Studio: drag beside the keeper to turn it and see its back (packs, cloaks, wings), or press Turn around. It returns to the front by itself.
- A set for each mode: tie a set to a mode, and the keeper changes into it when it switches to that mode, and back when it leaves.
- When a level opens new pieces, a note says how far each set has come ("Gala Night: 4 of 5 ready"), and new pieces are marked New.
- Two new pieces: the Ranger Jacket (worn leather, stitching, belts and arm bands) and the Cord Necklace (three twisted cords, a glowing brooch and a swinging chain).

### Changed
- Sleeves follow the arms: when a keeper waves, the sleeve, cuff and arm band go with it.
- Shoes are real shoes: soles, heels and shaped toes, laces and eyelets, straps on sandals, a heel on heels, soft booties for paws.
- The keeper card shows the set it wears and its rarest piece.

## [0.14.0] - 2026-11-27

### Added
- The first collection: 20 sets and over 100 items. Three sets for each starter keeper (Workshop, Deep Space and Circuit Garden for the robot; Park Day, Rescue Ranger and Cozy Den for the dog; Island Linen, Studio Producer and Sharp Suit for the man; Market Morning, Explorer and Gala Night for the woman; Scholar, Night Watch and Forest Keeper for the owl), sets for a whole race (Everyday Basics and Mas Band for humans, Wild Trail for animals), Ark Pilgrim for everyone, and Celestial Regalia for the God Keeper alone.
- Sets: wear three pieces of one set and they glow together. Each set has a signature piece as its reward. The Marketplace has a Sets side with how far each keeper has got, and "Wear the set" puts on every piece it can wear in one press. Pointing at a set tries the whole set on.
- New things to wear: hats, caps, headwraps, headphones, a headlamp, crowns and circlets, a monocle, bandanas, ties and a shawl, tees, shirts, hoodies, sweaters, blazers, vests, waistcoats, sequins, robot plating, blouses and a robe, an evening gown, trousers, jeans and a wrap skirt, shoes, boots, sandals, heels and booties, bracelets and arm bands, a tote and a book, a cloak, carnival wings and wings of light, packs, toolboxes, saddlebags, satchels and thrusters, halos (satellites, petals, a crescent moon, a compass rose, the Halo of Ages), platforms (a hover ring, a cushion, a branch, a stone, waves, a spotlight, a cloud) and drifting auras (pollen, a night sky, fireflies, lantern light).
- New moments: Comet, Beacon, Dream, Waveform, Compass and Page Flutter while thinking; Spark Shower, Petal Fall, Ball Burst, Ripple, Rainbow and Shooting Star when celebrating.
- People now wear trousers and shoes, and the owl wears things on its talons.
- Finishes: a ready-made look for the whole body in the Look tab (Brushed Titanium and Solar Gold for the robot, Golden Coat and Snow Coat for the dog, Moss Feathers and Snowy Owl for the owl, Dawn and Obsidian Sovereign for the God Keeper), opened by level like items.
- Starter keepers: Bolt, Biscuit, Malik, Amara, Sage and Seraph, each added in one press from the Marketplace's Keepers side, wearing its starter piece. Two new souls: Wise Owl and Radiant.

### Changed
- The Marketplace's Shop shows one shelf per set, the sets this keeper can wear first.
- Trying an item on shows its rarity effect, even before the keeper's level opens it.
- The collar fits any animal, so the owl can wear one too. The puppy is called the Dog in every list.

## [0.13.0] - 2026-11-26

### Added
- Four new keepers to choose from: a man, a woman, a wise owl and the God Keeper. The God Keeper hovers over the ark with a golden mask, eyes of light, a crown of rays, turning rings and crystal shards, and gets brighter as it works.
- Races: every keeper is human, robot, animal or divine, and every item says who may wear it. Pieces for humans fit the man and the woman, never the robot, the dog or the owl. The God Keeper wears anything from any race, each piece in its own golden light.
- Rarity you can see: an item's effect grows with its tier. Uncommon shimmers, rare glows and wears a halo ring, legendary adds crossed rings, rays and a light of its own, and mythical shifts through every colour inside a vortex of particles that bursts now and then.
- New places to wear things: the face, the wrist and the hand. New items: Round Spectacles (every face), a Welder's Visor (robots), a Trail Watch that keeps the real time (humans) and a Star Lantern carried in the hand (humans).
- In the Marketplace: the Trail Watch at every tier (Field, Tide, Sky, Sun and Nebula), Scholar Spectacles, the First Light Lantern and the Arc Visor.

### Changed
- The Studio says why a keeper cannot wear something ("Only for humans", "Bolt has no wrist") instead of offering it and then refusing.

## [0.12.0] - 2026-11-26

### Added
- What's new: after an update, Keeper shows once what changed in each version since you last looked.
- Undo for 30 seconds after a fact is forgotten or replaced by a newer one.
- Packs are signed with your own key. Before a pack is added, Keeper says whether it is unchanged since it was made, whether it comes from a maker whose packs you added before, and warns when it uses a known maker's name with a different key. A pack that was changed after signing is refused.
- "Copy a report for support" in Settings, Health: the version, this Mac's system, every health check and Keeper's recent problems, with no conversations, facts or keys.
- Keeper keeps its own log of what went wrong, on this Mac only, including any crash.
- Under an answer, a note when what it learned is waiting to reach your memory (it is kept on this Mac until the node answers).

### Changed
- A read from the memory node that fails because the node was busy or slow is tried once more before an error is shown.
- Chat search covers your latest 3,000 exchanges (was 400), and the chat list shows up to 500 chats (was 100).
- The window opens a little faster: the Studio, Settings and Memory screens load the first time they are opened.
- Each release is checked, in a fresh virtual Mac, to update an installed copy of the version before it by itself.

### Fixed
- A lesson opened again from memory said "Switching to Tutor mode" although nothing switched.

## [0.11.2] - 2026-11-26

### Fixed
- Reminders stopped being scheduled after about 50 days of use, and a repeating reminder never came back if Keeper was closed for more than a day (FIX-0027).
- Telling Keeper something like "I moved to the night shift" or "my car is in the shop" could erase an unrelated fact (your address, your car). Keeper now replaces a fact by itself only when it is certain (a new name, address, phone number, email, birthday or favourite); anything else is only suggested in "Tidy my memory" (FIX-0027).
- Bringing in a backup made on another Mac merged its first keeper into yours. It now arrives as its own keeper (FIX-0027).
- A dropped document could break out of the space it is read in, and a turn about a dropped file could still forget facts or run skills. Material is now fenced so it cannot close its own fence, and such a turn only reads and answers (FIX-0027).
- Keeper's own folder (with its keys) and special files could be dropped and read. Only ordinary files outside Keeper's own folders are read, and web pages are read as text without being opened (FIX-0027).
- On a child profile, an edited Tutor could give a child the web, modes and souls could still be edited, deleting one file turned the profile off, and a phone link left running stayed on. All closed (FIX-0027).
- The Studio could save over and over without stopping, retried a failed save without end, and lost a change made while a save was running (FIX-0027).
- "Save that as a PDF" was taken as saving a routine. Saving a routine now needs the word "routine" ("save that as my Friday tidy routine").
- Reminders and focus sessions ran late after the Mac had been asleep.
- A phone on the network could ask Keeper to read the Mac's clipboard. Copied text is now only worked on at the Mac.
- Panels with nothing in them (a table with no rows, a chart with no numbers) no longer appear.

### Added
- This changelog, kept for every version and shown as the notes of each release.

## [0.11.1] - 2026-11-26

### Added
- Reminders that came due while Keeper was closed are said once at the next start, in one line. A repeating one comes back at its next time.
- "Tidy my memory" lists facts that something newer has replaced, each with a Forget button.
- The "What I can do" page gains "Make the text bigger" and "Tidy my memory".

### Changed
- Examples on the "What I can do" page open Settings at the right section (backup, text size).
- Settings opens on the Health tab each time.
- The memory pill in the top bar is a button that opens the health checks.
- On a child profile the phone link will not start and a backup cannot be brought in.
- Every release now also runs an end-to-end test: a test copy of the real app is sent real messages and each reply is checked.

### Fixed
- "Save that as my Friday tidy" saved the request before the last one. It now takes the request just before it.

## [0.11.0] - 2026-11-26

### Added
- A "What I can do" page: every ability as an example you press to try, with a search.
- "Is everything working?" in Settings: the memory node, this keeper's memory, the mind, the voice, the calendar and the spending limit are checked for real, with a fix button where Keeper can act.
- A receipt under any answer that changed something on the computer, with "Put it back".
- Reminders can repeat (daily, weekdays, weekly), be snoozed, and be deleted from the list.
- Chats: search every conversation, rename a chat, pin a chat to the top.
- Dropped PDFs are read, and so are the words in a dropped picture.
- A text size setting (Normal, Large, Larger) for all of Keeper.
- Every release runs the memory tests for real against a memory node before it can be tagged.

### Changed
- Errors say what actually failed (not running, too slow, refused, busy) instead of one message for everything.
- Every panel shows one line on what you can do with it, and the keeper leads numbers with what they mean.
- Settings is in five tabs with a search that finds a section in any tab.
- The Studio saves everything as you change it. One Done button replaces Save.
- Touching the keeper, or starting to type, stops it talking. A long answer is spoken as its first two sentences; the rest is on screen.
- Every control shows a focus ring when reached by keyboard.

## [0.10.2] - 2026-11-26

### Added
- Memory recalls by meaning, not only by matching words: "who should I call for family news?" finds "Your sister is Maya".
- A newer fact replaces the one it makes out of date (a new address, job, phone number or favourite). The chat shows "Replaced: …" under the answer.

### Changed
- A fact named by its own words is forgotten alone. Before, forgetting could also take other facts that shared a word with it.

## [0.10.1] - 2026-11-26

### Fixed
- The Studio said "Your memory node isn't answering" and could not read the level. After memory moved into sub-graphs, six reads still used the wrong address; the level, pinned scenes, quiz streaks, saved scenes, routines and season progress read correctly again (FIX-0026).
- The first panel on a network question showed two numbers and no explanation. It now says what the traffic means and shows speed in and out, the peak, this Mac's address and totals (FIX-0025).

## [0.10.0] - 2026-11-26

### Added
- Under every answer: what the keeper knew about you when it answered, with Forget beside each fact.
- Drop a file or dragged text on the keeper: it summarises, explains or remembers it.
- Backup: every keeper, its memory and the kit in one passphrase-locked file, which can be brought in on another Mac.
- Spending: the cost under each answer, the month's total, and a monthly limit that keeps answers on this Mac.
- Child profile: a passcode-locked switch for a child's Keeper.
- Focus sessions: a quiet stretch with reminders held, counted toward the keeper's level.
- Routines: save a request under a name and run it again by that name.
- Week in review, built from the keeper's own memory.
- Work on text you copied in any app: rewrite, shorten, fix, translate or explain it.
- Seasons: a small set open for a few weeks, each item earned by something useful you do.
- Keeper card: a picture of the keeper with its name, level and soul.
- Pick the keeper up: press and hold, then move.
- Packs carry their maker's name and link, shown before a pack is added.
- The Forge's base maker sets every effect by hand, tried on live.

### Changed
- A touch is answered from the keeper's soul and current mood, not from a fixed list of lines.
- The keeper's mood shows in its body: smile and light, breathing, blinking, lids.
- One spacing and type scale across every screen, a rebuilt Marketplace, and a side menu in the Studio (FIX-0024).
- All memory lives in one context graph with a sub-graph per keeper and one for the kit. Existing memory is moved exactly and verified (FIX-0021, FIX-0022).
- Answers are faster and fit the question better: looks run in one call, and lessons and panels are checked by a scenario bench.

### Fixed
- An answer that arrived malformed or cut off lost its panels. The reply and every complete panel are now kept (FIX-0023).

## [0.9.1] - 2026-11-26

### Fixed
- A look at the computer that was refused one command now carries on instead of stopping; computer work shows clear steps, its panels arrive together, and a level-up no longer replaces the answer (FIX-0020).

## [0.9.0] - 2026-11-26

### Added
- Panels that fit the job: a live dashboard of the computer, watch, visit, file and sources.
- Optional feelings: a simulated mood for a keeper, with safety rules built in.
- Modes can be edited and are stored with the kit; the soul can be edited.

### Changed
- Modes are locked to their job: a request outside a mode's scope switches mode (FIX-0017).
- The Studio's tabs are grouped as Appearance, Mind and Progress.

### Fixed
- Network questions now run their look instead of stalling (FIX-0019).

## [0.8.0] - 2026-11-25

### Added
- The Studio: look, inventory, forge, habits, voice, level and marketplace for each keeper.
- Modes (jobs with their own skills and tools) and answer styles, chosen per chat.
- Rarity, and levels earned by use; your own picture on a pendant or a T-shirt.
- Design a wardrobe item from words.

### Changed
- Each chat is its own train of thought.
- Work on the computer is shown live in words and animation, never as commands.
- Panel actions answer instantly; a lesson's cards are prepared together.

## [0.7.4] - 2026-11-25

### Fixed
- Everyday words no longer send a chat down the slow acting path.
- Idle engine processes are ended after 20 minutes (FIX-0014).

## [0.7.3] - 2026-11-25

### Added
- Delete a conversation, and its words leave the memory node.

### Changed
- Keeper starts speaking at the first sentence of an answer.
- A lesson answered before opens from memory without a round trip to the node.

### Fixed
- "Forget" erases the fact from the node instead of only hiding it (FIX-0013).

## [0.7.2] - 2026-11-25

### Added
- Approve a plan from the phone.

### Changed
- "What was I working on?" answers at once from the files changed.
- Lessons are tighter, the speed line shows when the first picture arrived, and approving is twice as fast.

## [0.7.1] - 2026-11-25

### Fixed
- A System Administrator keeper answers ordinary chat at chat speed (FIX-0012).

## [0.7.0] - 2026-11-25

### Added
- The command palette (Command-K).
- One wardrobe per person: any keeper wears any item, fitted to its body.
- An expressive face: emotes, idle life and naps.
- Stop ends a turn; messages sent while the keeper is busy wait their turn.
- Keeper sets up Claude Code and opens its sign-in.
- Remove Keeper from this Mac.

### Changed
- Faster answers: hot memory, writes after the reply, warm spare engines, quick replies and live typing.
- Scenes have breadcrumbs, a strip and arrow keys.

### Fixed
- Keeper keeps answering when its memory node stops, and starts it again (FIX-0009, FIX-0010, FIX-0011).
- Keeper installs its own checksum-verified Node.js for the memory node (FIX-0008).

## [0.6.2] - 2026-11-25

### Fixed
- The collapsed keepers rail shows one clean active frame (FIX-0006).

## [0.6.1] - 2026-11-25

### Added
- Pinned scenes.

### Changed
- An approved plan is enforced: the first step outside it stops the engine.
- The morning brief lists files in 20 ms.

## [0.6.0] - 2026-11-25

### Added
- Panels you work in (checklists, forms, quizzes), approve before acting, and the morning brief.

### Changed
- Faster answers.

## [0.5.1] - 2026-11-25

### Fixed
- Cards show their title and text together; engine tags no longer wrap.

## [0.5.0] - 2026-11-25

### Added
- Scenes you can go back to, panels that arrive while the answer is still being written, a visual mode, and fast updates.

## [0.4.0] - 2026-11-25

### Added
- The Stage (answers shown as panels), the Keeper Kit (soul, role, body, outfit) and work animations.

## [0.3.1] - 2026-11-25

### Fixed
- The Windows and Linux builds failed to compile (a macOS-only event).

## [0.3.0] - 2026-11-25

### Added
- Several keepers, each with its own memory graph; chats; the question catalog; push to talk; Windows and Linux builds.

### Changed
- API keys are kept in Keeper's own private store, so macOS no longer asks for the Keychain.

## [0.2.0] - 2026-11-25

### Added
- The first release, as Keeper (renamed from Umoja Desk): a personal assistant whose memory is your own OriginTrail DKG node, with open-mic listening and chat history read from the node.
