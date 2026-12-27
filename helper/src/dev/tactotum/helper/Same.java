package dev.tactotum.helper;

import android.graphics.Point;
import android.graphics.Rect;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import java.util.List;

/** Finds things in a look: the same one as before, a free spot on it, the list that a person would move. */
final class Same {
    private Same() {}

    /**
     * Finds a thing of a former look in a newer one, or returns -1.
     *
     * <p>Android's name for a node is not enough: a list uses the same boxes for other content when it moves, and a
     * finger that was meant for one row would land on another. So the texts have to agree as well, except for
     * figures, which may count on. A list that is only to be moved stays the same whatever is in it.
     */
    static int find(Eyes.Look before, int index, Eyes.Look after, boolean asList) {
        Eyes.Thing wanted = before.things.get(index);
        String words = asList ? "" : words(before, index);
        int moved = -1;
        for (int i = 0; i < after.things.size(); i++) {
            Eyes.Thing thing = after.things.get(i);
            boolean alike =
                    thing.window == wanted.window
                            && String.valueOf(thing.node.getClassName())
                                    .equals(String.valueOf(wanted.node.getClassName()))
                            && (asList || words(after, i).equals(words));
            if (alike && thing.node.equals(wanted.node)) {
                return i;
            }
            if (alike && !words.trim().isEmpty()) {
                moved = moved == -1 ? i : -2; // Two that look the same: nobody can say which one was meant.
            }
        }
        return Math.max(moved, -1);
    }

    /** What can be read on a thing and in it, without figures. */
    private static String words(Eyes.Look look, int index) {
        StringBuilder words = new StringBuilder();
        for (int i = index; i < look.things.size() && look.isWithin(i, index); i++) {
            Eyes.Thing thing = look.things.get(i);
            if (!thing.node.isEditable()) { // What is in a field may have been written by us.
                words.append(thing.text);
            }
            words.append(' ').append(thing.description).append(' ');
        }
        return words.toString().replaceAll("[0-9]+", "0");
    }

    /**
     * A place on a thing where a finger touches it and not something else that lies on it, the middle if possible.
     * {@code null} if there is none.
     */
    static Point free(Eyes.Look look, int index) {
        Rect bounds = look.things.get(index).bounds;
        int[][] eighths = {{4, 4}, {2, 4}, {6, 4}, {4, 2}, {4, 6}, {1, 4}, {7, 4}, {2, 2}, {6, 6}, {2, 6}, {6, 2}};
        for (int[] at : eighths) {
            int x = bounds.left + bounds.width() * at[0] / 8;
            int y = bounds.top + bounds.height() * at[1] / 8;
            int touched = look.at(x, y);
            // Either the thing itself, or what it lies in: a text on a button.
            if (touched >= 0 && (touched == index || look.isWithin(index, touched) || isPassive(look, touched, index))) {
                return new Point(x, y);
            }
        }
        return null;
    }

    /** Something without a will of its own that lies in the thing. */
    private static boolean isPassive(Eyes.Look look, int touched, int index) {
        return look.isWithin(touched, index) && !Eyes.isTappable(look.things.get(touched).node);
    }

    /** The thing itself if it can be moved, or the innermost list that it lies in, or {@code null}. */
    static Eyes.Thing listAround(Eyes.Look look, Eyes.Thing thing) {
        for (Eyes.Thing at = thing; at != null; at = at.parent < 0 ? null : look.things.get(at.parent)) {
            if (at.node.isScrollable()) {
                return at;
            }
        }
        return null;
    }

    /** The largest thing that can be moved in a direction, among those at a place if there is one. */
    static Eyes.Thing largestList(Eyes.Look look, Point place, String direction) {
        Eyes.Thing largest = null;
        long most = 0;
        for (Eyes.Thing thing : look.things) {
            if (!thing.node.isScrollable() || (place != null && !thing.bounds.contains(place.x, place.y))) {
                continue;
            }
            long area = (long) thing.bounds.width() * thing.bounds.height();
            if (movesAlong(thing, direction)) {
                area *= 100; // A gallery within a page is small but the right one for "left".
            }
            if (area > most) {
                most = area;
                largest = thing;
            }
        }
        return largest;
    }

    private static boolean movesAlong(Eyes.Thing thing, String direction) {
        AccessibilityNodeInfo node = thing.node;
        List<AccessibilityAction> can = node.getActionList();
        return direction.equals("up") || direction.equals("down")
                ? can.contains(AccessibilityAction.ACTION_SCROLL_UP)
                        || can.contains(AccessibilityAction.ACTION_SCROLL_DOWN)
                : can.contains(AccessibilityAction.ACTION_SCROLL_LEFT)
                        || can.contains(AccessibilityAction.ACTION_SCROLL_RIGHT);
    }
}
