# Plenty Core 0.1.0 (beta)

The first release of Plenty Core: the foundations every Plenty app and the Plenty Connect server will be built on in Rust. Nothing changes for anyone using the apps yet; no app uses it so far.

**What's in it**
- **The shared data** (`plenty-model`): every collection, which record ids each person may make, share strings read and written back exactly as the server does, who can see what, and the limits.
- **The encrypted link and signing** (`plenty-crypto`): both halves of the box phones and the server talk through, how phones sign requests, and the sealed formats: password-locked files and backups, folder-sync files, phone-to-phone pairing, files sent to family, and Mail's settings backup.
- **Problems in plain words** (`plenty-protocol`): the same words the apps show today, with the server's own words first.
- **Test vectors** (`vectors/`): examples written by today's Node server and Kotlin shared code; 1,186 checks agree between them, and Plenty Core matches every one.

**Not yet:** syncing, backups, storage on the phone, screens and the phone's system parts. Those come in the next releases.
