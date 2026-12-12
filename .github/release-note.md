# Plenty Core 0.2.0 (beta)

The engine: everything an app needs to keep people's things in step, back them up and bring them back. Nothing changes for anyone using the apps yet; no app uses it so far.

**What's new**
- **Storage on the phone** (`plenty-store`): each app's records with the 30-day recycle bin, "on this phone only", files kept by their fingerprint, and fields from newer versions kept untouched. A change made on the phone always wins over an older copy from the server.
- **Syncing with Plenty Connect** (`plenty-sync`): joining with the QR code (checked against the server's key), home and away addresses, every request signed and encrypted, sending and fetching changes, files of any size in pieces that carry on where they stopped, taking your things back after a reinstall or on a new phone, and each app's settings kept on the server. Every refusal comes with plain words. Tested against today's Plenty Connect server.
- **Phone to phone, and through a folder**: pairing two phones with the six-digit check, syncing records and photos over Wi-Fi, and syncing through a shared folder with locked files. A phone running this and a phone running today's apps sync with each other.
- **Backups** (`plenty-backup`): the Export everything file, scheduled backups (the newest 8 kept, locked with the backup password), and the rules that keep secrets and this phone's own settings from moving, and stop a file from switching protection off.
- **A test program** (`plenty-check`) that joins a server, syncs and restores from a computer.

**Not yet:** the screens and the phone's system parts (next).
