# 6. The code of the phone stays in the system's keyring

**Status:** accepted

**Context.** Tasks run while nobody is there, and the phone is locked. ADB cannot get round a lock, and should not.

**Decision.** Three ways, in the order in which we suggest them:

1. The phone stays unlocked where it is trusted (Android's *Extend Unlock*), and nothing has to be stored.
2. The PIN, password or pattern is kept in the keyring of the desktop (Secret Service: KWallet, GNOME Keyring),
   where it is encrypted and opened with the session. If there is no keyring, it is not stored at all.
3. The owner unlocks it, and the task waits.

The code goes from the keyring to the phone over the open connection of the helper. It is never part of a
command, since commands can be seen by other programs on both sides. It is not sent over a Wi-Fi connection without
encryption (the old `adb tcpip`). It does not appear in logs, films or pictures: filming starts after unlocking. No
model ever sees it. A wrong code is tried **once**, then the task fails and says so, because phones lock
themselves or erase their contents after too many attempts. Afterwards the phone is locked again.

"Once" holds for everybody who wants the phone unlocked, and across restarts: that a code is about to be sent is written to
the disk first, and the mark goes only if the phone took the code or did not get it at all. So a code also counts as
refused if nobody has heard the answer. It is sent again when it was set anew. If its owner unlocks the phone by hand, it
gets one more try, but only one for each code: whoever unlocks with a finger does not make the phone forget how many wrong
codes it has seen.

**Consequences.** Whoever can open the keyring can unlock the phone. The keyring has to be open, so somebody must
have logged in on the laptop.
