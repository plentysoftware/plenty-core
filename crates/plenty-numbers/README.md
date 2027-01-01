# plenty-numbers

Where's this number from? (Plenty Core 0.35.4, T12): a phone number's kind ("Mobile", "Landline", "Free call") and where it's from ("Australia", "Brisbane"), worked out on the phone from the number alone. Nothing is looked up anywhere.

**Licence:** the crate is GPL-3.0-or-later, as the rest of Plenty Core. Its data (`data/numbering.z`, `data/places.z`) is made from Google's [libphonenumber](https://github.com/google/libphonenumber) 9.0.46 and is under the Apache License 2.0: [`data/LICENSE-libphonenumber`](data/LICENSE-libphonenumber), with what was changed in [`data/NOTICE`](data/NOTICE). Every app that uses this crate shows "libphonenumber data (Google), Apache License 2.0" in Settings › About by itself (`plenty_numbers::CREDIT`; call `plenty_numbers::register_credit()` at start so it shows before the first number is looked up).

The data is about 1.2 MB, packed, and goes only into apps that depend on this crate. `tools/numbers_data.py` makes it again from a libphonenumber release. What it can't do, and why, is in Plenty Core's [README](../../README.md#wheres-this-number-from-what-it-cant-do).
