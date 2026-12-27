package dev.tactotum.helper;

/** Something was not done, and why. The laptop knows the kinds. */
final class Refused extends Exception {
    /** Another window has come to the front since. Nothing was touched. */
    static final String SCREEN_CHANGED = "screen_changed";

    /** What was to be touched is no longer there. Nothing was touched. */
    static final String GONE = "gone";

    /** An app that we keep our hands off can be seen. Nothing was touched. */
    static final String OUT_OF_BOUNDS = "out_of_bounds";

    /** Somebody has touched the glass. Nothing was touched. */
    static final String TAKEN_OVER = "taken_over";

    /** There is no such app, or it cannot be opened. */
    static final String NO_SUCH_APP = "no_such_app";

    /** Anything else. */
    static final String OTHER = "other";

    final String kind;

    Refused(String kind, String why) {
        super(why, null, false, false);
        this.kind = kind;
    }

    static Refused changed() {
        return new Refused(SCREEN_CHANGED, "another window is in front");
    }

    static Refused gone() {
        return new Refused(GONE, "it is no longer there");
    }
}
