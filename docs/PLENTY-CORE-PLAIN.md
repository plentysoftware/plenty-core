20261212 · Plenty Core in plain words · 1.3.0

# Plenty Core in plain words

10 December 2026 · Plenty Software

## Contents

1. What it is
2. Why we're doing it
3. What changes for people who use the apps
4. What changes for a household running Plenty Connect
5. How the move happens
6. Our own code
7. What stays the same, whatever happens
8. Questions people ask

---

## 1. What it is

Plenty apps, and the Plenty Connect server, are being rewritten in a programming language called Rust. At the centre is **Plenty Core**: one shared library that holds everything the apps have in common. It keeps your phones in step, locks your backups, talks to your Plenty Connect server, and draws the Plenty look.

Until now those parts were written more than once: once for the Android apps, once for the server, and again for Restock. With Plenty Core they are written once and used everywhere: in every app, on Android and iPhone, and inside the server.

## 2. Why we're doing it

- **Fewer things can go wrong.** When the phone and the server run the same code, they can't misunderstand each other.
- **It's safer.** Rust is built to prevent whole kinds of crashes and security holes before the software ever runs.
- **iPhone gets the same engine.** Restock on iPhone, and Plenty Flow, get proper Plenty Connect sync and backups.
- **The server gets smaller and lighter** on your NAS.
- **One code base.** The same app code can run on Android and iPhone. Android comes first: an app gets its iPhone version once the Android app is working well and at 1.0.0 or later.
- **New apps arrive sooner,** because the hard parts are already done.

## 3. What changes for people who use the apps

As little as we can manage. Apps are rewritten one at a time, slowly. When your app's turn comes, it arrives as an ordinary update: the same app, the same look, with all your things still there. You don't reinstall anything or set anything up again.

## 4. What changes for a household running Plenty Connect

One day an update to Plenty Connect will swap the server's engine for the new one. You update the way you always do. Nobody has to join again, nothing is converted, and your data folder isn't touched in any way the old server couldn't read. If anything looks wrong, you can go back to the previous version.

## 5. How the move happens

1. Plenty Core is built and tested against saved examples from today's software, so we know it behaves identically.
2. The new server runs quietly beside the old one, on a copy of real data, until the two give the same answers every time.
3. Apps are rewritten one at a time, simplest first. Rewritten apps and apps still waiting their turn keep working together.
4. The old engine is removed only when nothing uses it any more.

At every step, every released app works with every released server.

## 6. Our own code

Every app is written again from scratch, in our own code. The old app shows what it must do and how it looks, and the design stays the same. We don't copy other apps' code. We do use well-known building blocks other people have published for Rust (for things like encryption, reading email, turning speech into text or reading text in a photo), credited in each app's About page. The one big piece kept is the map engine inside Plenty Maps.

## 7. What stays the same, whatever happens

- No accounts, no ads, no tracking.
- Your things stay on your phone, and on your own server if you run one.
- Your phone's secret key never leaves your phone.
- Everything is open source under the GPL-3.0.
- The Plenty Software Standard still decides how everything looks, reads and behaves.

## 8. Questions people ask

**Will the apps look different?** They're rewritten to look and work the way they do now. The Plenty Software Standard decides the look, and it hasn't changed. If something on a screen can't be done well in Rust, we'd rather make that screen a little simpler than leave Rust.

**Do I need to do anything?** No. Update as usual.

**Will my old backups still open?** Yes. The backup format doesn't change during the move.

**Will my phone still sync with someone whose app hasn't updated?** Yes.

**What if Rust can't draw something well enough?** We change the design to suit it first: a simpler layout, or a different kind of control. Another language is only ever the last resort, and only if Declan agrees.

**Why Rust?** It's fast, it runs on Android, iPhone and servers alike, and it catches many mistakes before the software is ever released.
