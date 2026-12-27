package dev.tactotum.helper;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Intent;
import android.graphics.drawable.Icon;
import android.os.SystemClock;
import android.service.notification.StatusBarNotification;
import android.view.accessibility.AccessibilityEvent;
import java.security.SecureRandom;
import java.util.Set;
import java.util.function.Consumer;

/**
 * Shows a notice with buttons.
 *
 * <p>Usually an app is told when one of its buttons is tapped, and we are none. But we hear of every tap on the phone,
 * as a screen reader does. So that a button of ours can be told from one of somebody else with the same word on it,
 * there are a few letters without width behind the word, others for each notice.
 */
final class Notices {
    private static final String CHANNEL = "tactotum";
    private static final String TAG = "tactotum";
    private static final int ID = 1;
    private static final long PATIENCE_MILLIS = 3000;

    /**
     * Whose clicks may be ours. The shade draws a notice in the name of the package that has posted it. Android checks
     * the name in an event, so that no app can use one of these.
     */
    private static final Set<String> OWNERS = Set.of(Shell.PACKAGE, "com.android.systemui");

    /** Nobody can see these, and no program has a reason to put a row of them behind a word. */
    private static final char[] INVISIBLE = {'\u2060', '\u2061', '\u2062', '\u2063'};

    private static final int MARK_LENGTH = 16;

    private final NotificationManager manager = Shell.get().manager(NotificationManager.class);
    private final Consumer<String> answered;

    /** What the buttons are called to us, and in the same order what is written on them. */
    private String[] answers = {};

    private String[] labels = {};

    Notices(Consumer<String> answered) {
        this.answered = answered;
    }

    /**
     * Shows a notice, in place of the one before.
     *
     * @param answers what the buttons are called to us, and in the same order what they are called to people
     */
    void show(String title, String text, String[] answers, String[] names) {
        NotificationChannel channel =
                new NotificationChannel(CHANNEL, "Tactotum", NotificationManager.IMPORTANCE_HIGH);
        channel.setDescription("Tells you before a task begins");
        channel.setSound(null, null);
        manager.createNotificationChannel(channel);
        Icon icon = Icon.createWithResource("android", android.R.drawable.ic_popup_reminder);
        Notification.Builder notice =
                new Notification.Builder(Shell.get(), CHANNEL)
                        .setSmallIcon(icon)
                        .setContentTitle(title)
                        .setContentText(text)
                        .setCategory(Notification.CATEGORY_REMINDER)
                        .setOnlyAlertOnce(true)
                        .setShowWhen(false);
        String[] labels = new String[names.length];
        for (int i = 0; i < names.length; i++) {
            labels[i] = names[i] + mark();
            notice.addAction(new Notification.Action.Builder(icon, labels[i], nothing(i)).build());
        }
        synchronized (this) {
            this.answers = answers;
            this.labels = labels;
        }
        manager.notify(TAG, ID, notice.build());
    }

    private static String mark() {
        SecureRandom random = new SecureRandom();
        StringBuilder mark = new StringBuilder();
        for (int i = 0; i < MARK_LENGTH; i++) {
            mark.append(INVISIBLE[random.nextInt(INVISIBLE.length)]);
        }
        return mark.toString();
    }

    /** A button has to do something, or Android does not show it. This reaches nobody. */
    private static PendingIntent nothing(int number) {
        Intent intent = new Intent("dev.tactotum.TAPPED").setPackage(Shell.PACKAGE);
        return PendingIntent.getBroadcast(Shell.get(), number, intent, PendingIntent.FLAG_IMMUTABLE);
    }

    /** Android says that something has happened. */
    void hear(AccessibilityEvent event) {
        if (event.getEventType() != AccessibilityEvent.TYPE_VIEW_CLICKED
                || !OWNERS.contains(String.valueOf(event.getPackageName()))) {
            return;
        }
        String answer = null;
        synchronized (this) {
            for (CharSequence text : event.getText()) {
                for (int i = 0; i < labels.length; i++) {
                    // Some phones write everything in capitals. The mark stays as it is.
                    if (labels[i].equalsIgnoreCase(String.valueOf(text))) {
                        answer = answers[i];
                    }
                }
            }
        }
        if (answer != null) {
            answered.accept(answer);
        }
    }

    /** Takes the notice away. */
    void remove() {
        synchronized (this) {
            answers = new String[0];
            labels = new String[0];
        }
        manager.cancel(TAG, ID);
    }

    /** Leaves nothing behind in the settings of the phone either. Not right after a notice: that confuses the shade. */
    void forget() {
        remove();
        manager.deleteNotificationChannel(CHANNEL);
    }

    /**
     * Whether the notice is there. Android puts it up a moment after it has said yes, or never, if the owner has
     * switched off all notices of the shell.
     */
    boolean isShown() {
        long end = SystemClock.uptimeMillis() + PATIENCE_MILLIS;
        do {
            for (StatusBarNotification notice : manager.getActiveNotifications()) {
                if (TAG.equals(notice.getTag())) {
                    return true;
                }
            }
            SystemClock.sleep(20);
        } while (SystemClock.uptimeMillis() < end);
        return false;
    }
}
