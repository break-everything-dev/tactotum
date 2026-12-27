# 2. The list before the picture, from a helper of our own

**Status:** accepted

**Context.** A phone can be seen as pixels or as the list of things that Android gives to assistive
technology. Pictures need a vision model, take thousands of tokens, and the model has to guess where to tap.
Reading the list with `uiautomator dump` takes seconds and fails while something on the screen moves.

**Decision.** The list comes first and a picture only when the list says little or the model asks. Both come
from a small helper of our own that runs through `app_process` as the user `shell`, like scrcpy's server,
and stays connected. It also sends gestures, and tells when the screen changes and when a finger touches the glass.

**Alternatives.** An app with an accessibility service would work too, but has to be installed, needs a permission
that Android warns about in strong words, and gets in the way of apps that refuse to run beside one.
Appium and `uiautomator2` install two packages and a server for much more than we need.

**Consequences.** We maintain some Java against interfaces that Android does not promise to keep; CI runs it on
real versions of Android. Small text-only models are enough for most tasks.
