# Playing online with friends

Notes from trying [issue 99](https://github.com/ajcarbine/dally/issues/99): Spades at a private table, with computer players in the empty seats. A rough version worked on one computer. Nothing here is built, and it won't be until it's clear how friends find each other.

## What was tried

One Cloudflare Worker served the web version and the tables. Each table was a Durable Object that ran the Rust core as `.wasm` (37 KB compressed) and held the only full copy of the game. It sent each player only what their seat could see.

Two and four people played whole games, by script. None of the 1,824 messages held a card its player couldn't know. A hand was also played between two browser windows, and the game survived a restart of the server partway through.

It was never deployed or played on real phones. Locking a screen, losing the signal, and tables deleting themselves are untested too.

## Answers so far

1. **The Rust core** runs in a Durable Object.
2. **The computer players** run there too, but may be too slow for Cloudflare's free plan. See [Cost](#cost).
3. **Dropping out.** The game waits, and shows who's away. Anyone can let the computer play for them. They get the seat back when they return.
4. **Keeping your seat.** A secret on the device does it, a new one for each table. A second tab shares the seat, another browser counts as another person, and a fifth person is told the table is full.
5. **Undo** was left out, since it could take back a card others have seen.
6. **Hints** were left out too. That's still open.
7. **Names.** The seats are Fox, Owl, Bear, and Hare. Nobody types a name, so there's nothing to moderate.
8. **Updates.** The rules run only on the server, so players with different versions can share a table. If the messages change, the older version is told to update.
9. **Abuse.** Links can't be guessed or made up. New tables are limited to about five a minute from one address, and connections and message sizes have limits too.

## Finding each other

Nothing is decided. A code looks likely, and a public lobby doesn't: it would mean strangers, moderation, and needing enough people online at once.

- **A code can also be the end of a link.** Send the link, or read the code aloud. On an iPhone, a link opens in Safari even if Dally is on the Home Screen, but a code can be typed into either.
- **Length.** Six letters from a set of 20, without lookalikes, make 64 million codes. Four make 160,000. Short codes can be guessed, so wrong tries need a limit.
- **Waiting for friends** could happen at the card table, with the code in the middle and empty seats to tap, instead of on a separate screen.

Still to decide:

- Is it mostly for people in the same room, or apart? Apart, they need another way to talk.
- Is the first friend to join your partner, or your opponent?
- Can someone get their seat back on another device with only the code? If so, anyone with the code could take the seat of someone who's away, and see their cards.
- Does the same group need a new code for each game?
- Would other games, such as Hearts, use the same codes?

## Cost

As of December 2026:

- **Free plan.** It allows 100,000 rows written a day. A game of about 10 hands writes around 570, so that's about 175 games a day. Past the limit, tables stop working until midnight UTC.
- **Computer players.** The free plan seems to allow 10 ms of computing at a time, though Cloudflare's docs aren't clear on this for Durable Objects. In a local test with three on Hard, a turn took about 10 ms for a card and 17 ms for a bid, and 33 ms at worst, including the time to send messages. Only a deploy will settle it. If it's too much, they could move one at a time, or play on Medium.
- **Paid plan.** At least $5 a month, with 30 seconds of computing at a time.

## If it's built

- Deal each hand from fresh, secure randomness. Never send a save or a seed, since either gives away every hand.
- Test on two phones on different networks before anything else.
- One Worker can serve the whole site as well as the tables, so it might replace Cloudflare Pages rather than add a second deploy.
- Say what's kept, and for how long, in Dally's privacy notes ([issue 52](https://github.com/ajcarbine/dally/issues/52)).
