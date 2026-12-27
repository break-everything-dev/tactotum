package dev.tactotum.helper;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.os.PersistableBundle;

/** Borrows the clipboard and gives it back as it was. */
final class Clipboard {
    private final ClipboardManager manager = Shell.get().manager(ClipboardManager.class);

    interface Use {
        boolean run();
    }

    /** Puts a text into the clipboard for as long as it is used. */
    synchronized boolean with(String text, Use use) {
        ClipData before = manager.getPrimaryClip();
        ClipData clip = ClipData.newPlainText("", text);
        PersistableBundle extras = new PersistableBundle();
        // Newer versions show what is copied in a corner. It would lie over the app, and in the film.
        extras.putBoolean("com.android.systemui.SUPPRESS_CLIPBOARD_OVERLAY", true);
        extras.putBoolean("android.content.extra.IS_SENSITIVE", true);
        ClipDescription description = clip.getDescription();
        description.setExtras(extras);
        manager.setPrimaryClip(clip);
        try {
            return use.run();
        } finally {
            if (before == null) {
                manager.clearPrimaryClip();
            } else {
                manager.setPrimaryClip(before);
            }
        }
    }
}
