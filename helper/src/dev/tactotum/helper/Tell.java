package dev.tactotum.helper;

import android.graphics.Point;
import android.graphics.Rect;
import android.util.JsonWriter;
import android.view.accessibility.AccessibilityNodeInfo;
import java.io.IOException;
import java.io.StringWriter;
import java.util.Map;

/** Writes down what was seen, in the form that {@code core::screen::Screen} and {@code core::phone::App} have. */
final class Tell {
    /** Longer texts are cut. A page of a book is about half as long. */
    private static final int LONGEST_TEXT = 4000;

    /** All texts of a screen together. */
    private static final int MOST_TEXT = 200_000;

    private final StringWriter out = new StringWriter(16 * 1024);
    private final JsonWriter json = new JsonWriter(out);
    private int room = MOST_TEXT;

    private Tell() {}

    static String screen(Eyes.Look look) throws IOException {
        Tell tell = new Tell();
        tell.writeScreen(look);
        return tell.out.toString();
    }

    static String apps(Map<String, Apps.App> apps) throws IOException {
        Tell tell = new Tell();
        JsonWriter json = tell.json;
        json.beginArray();
        for (Apps.App app : apps.values()) {
            json.beginObject();
            json.name("package").value(app.owner);
            json.name("label").value(cut(app.label, 200));
            json.name("version").value(cut(app.version, 100));
            json.name("money").beginObject();
            json.name("pays_by_nfc").value(app.paysByNfc);
            json.name("opens_payment_links").value(app.opensPaymentLinks);
            json.endObject();
            json.endObject();
        }
        json.endArray();
        return tell.out.toString();
    }

    private void writeScreen(Eyes.Look look) throws IOException {
        Windows.Scene scene = look.scene;
        json.beginObject();
        json.name("generation").value(scene.generation);
        json.name("look").value(look.number);
        json.name("package").value(scene.app());
        // While one app takes the place of another, the page is the new one already and the window still the old one. The
        // pilot tells that from a page that belongs to another app by this being empty.
        boolean named = scene.top != null && scene.top.getPackageName().equals(scene.app());
        json.name("task").value(scene.task);
        json.name("activity").value(named ? scene.top.getClassName() : "");
        json.name("windows").beginArray();
        for (String owner : scene.owners()) {
            json.value(owner);
        }
        json.endArray();
        json.name("size").beginObject();
        json.name("width").value(scene.screen.width());
        json.name("height").value(scene.screen.height());
        json.endObject();
        json.name("keyboard").value(scene.keyboard());
        json.name("secret").value(look.secret);
        json.name("blank").value(look.blank);
        json.name("nodes").beginArray();
        for (Eyes.Thing thing : look.things) {
            writeThing(thing);
        }
        json.endArray();
        json.endObject();
    }

    private void writeThing(Eyes.Thing thing) throws IOException {
        AccessibilityNodeInfo node = thing.node;
        json.beginObject();
        if (thing.parent >= 0) {
            json.name("parent").value(thing.parent);
        }
        String type = String.valueOf(node.getClassName());
        json.name("class").value(cut(type.substring(type.lastIndexOf('.') + 1), 100));
        text("name", node.getViewIdResourceName());
        text("text", thing.text);
        text("description", thing.description);
        text("hint", node.getHintText());
        json.name("bounds");
        write(json, thing.bounds);
        flag("clickable", node.isClickable());
        flag("long_clickable", node.isLongClickable());
        flag("scrollable", node.isScrollable());
        flag("editable", node.isEditable());
        flag("checkable", node.isCheckable());
        flag("checked", node.isChecked());
        flag("selected", node.isSelected());
        flag("focused", node.isFocused());
        flag("enabled", node.isEnabled());
        flag("password", thing.secret);
        json.endObject();
    }

    private static void write(JsonWriter json, Rect rect) throws IOException {
        json.beginObject();
        json.name("left").value(rect.left);
        json.name("top").value(rect.top);
        json.name("right").value(rect.right);
        json.name("bottom").value(rect.bottom);
        json.endObject();
    }

    static String point(Point point) {
        return "{\"x\":" + point.x + ",\"y\":" + point.y + "}";
    }

    private void text(String name, CharSequence text) throws IOException {
        if (text != null && text.length() > 0 && room > 0) {
            String cut = cut(text, Math.min(LONGEST_TEXT, room));
            room -= cut.length();
            json.name(name).value(cut);
        }
    }

    /** What is false is left out, which halves the message. */
    private void flag(String name, boolean value) throws IOException {
        if (value) {
            json.name(name).value(true);
        }
    }

    private static String cut(CharSequence text, int longest) {
        if (text.length() <= longest) {
            return text.toString();
        }
        int end = Character.isHighSurrogate(text.charAt(longest - 1)) ? longest - 1 : longest;
        return text.subSequence(0, end) + "…";
    }
}
