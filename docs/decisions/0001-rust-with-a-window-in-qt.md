# 1. Rust, with the window in Qt and in a program of its own

**Status:** accepted

**Context.** A service has to be there day and night, start work on time, juggle a phone, a model and a film
at once, and cost nothing while it waits. A window should look at home on any Linux desktop.

**Decision.** The service and the command line are Rust. The window is Qt Quick, bound to Rust with CXX-Qt,
and is a program of its own that talks to the service over a local socket.

**Alternatives.** Python has the most libraries for models and for Android, but all we need from them is HTTP
and a socket, and it would bring a second or more of start-up, a hundred megabytes and a packaging problem.
Electron would put a browser beside everything. One program for all would tie the schedule to a window.

**Consequences.** There is a protocol to maintain; in return the command line can do what the window can,
and the service runs on a machine without a screen. Qt is used under the LGPL and linked dynamically.
