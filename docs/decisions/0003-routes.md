# 3. What was worked out once is walked, not worked out again

**Status:** accepted

**Context.** Turning on the lights takes a person ten seconds. A model that thinks for two seconds before every
tap takes a minute, every evening, for something it did yesterday. Recorded coordinates are quick, and break with
the next update.

**Decision.** A finished run leaves a route: for every step what was looked for, described in several ways (its
name in the app, its text, its role, its neighbours), what was done with it, and what the screen should show then.
The next run walks the route and checks each step. When a step does not fit, the model continues from there with
the whole goal in view, and the route is mended with what it did. Steps that depend on what the screen says are
marked and always decided anew.

**Alternatives.** Asking the model each time is the most flexible and the slowest. Letting a model write a script
hides the same coordinates in a file nobody reads.

**Consequences.** The first run is slow, all others are about as quick as the app itself. Changing the instructions
forgets the route.
