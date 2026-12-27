# scrcpy's server

`scrcpy-server` is the unchanged file `scrcpy-server-v5.2` from
[the release of scrcpy 5.2](https://github.com/Genymobile/scrcpy/releases/tag/v5.2), which encodes the phone's
screen and sound. We start it on the phone and speak its protocol; it is a program of its own.

Copyright (C) 2018 Genymobile, copyright (C) 2018-2026 Romain Vimont. Licensed under the Apache License,
version 2.0: see [LICENSE](LICENSE). Whoever passes Tactotum on passes on these three files as well.

A part of our own program on the phone, `helper/src/dev/tactotum/helper/Shell.java`, follows `Workarounds.java` and
`FakeContext.java` of scrcpy 5.2, with changes that are named there. The same copyright and licence apply to that
part. It is in `tactotum-helper.jar`, and so in Tactotum itself.

`scripts/fetch-scrcpy.sh` fetches the file again and checks that it is the right one.
